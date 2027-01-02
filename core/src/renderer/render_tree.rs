//! Everything a running UI owns, and its frame loop.

use std::{error::Error, sync::Arc, time::Instant};

use winit::window::Window;

#[cfg(feature = "tray")]
use crate::renderer::tasks::TaskId;
use crate::{
    app::Waker,
    dnd::DragEnd,
    gpu::{Gpu, Shared},
    gpu_config::WgpuConfig,
    raw_elements::{Element, NodeId},
    renderer::{
        animation::Animations,
        arena::Arena,
        colors::Colors,
        colors::global_version,
        draw,
        hooks::Hooks,
        input::{Globals, Input},
        nodes::Nodes,
        scene::Scene,
        tasks::Scheduler,
        timed,
        window_state::WindowState,
    },
    shared::Shareds,
    states::{SharedState, State, StateId, StateTree},
    ui::{TreeCell, Ui},
    utils::{Font, Vec2, WindowColor},
    window::{Request, WindowId},
};
use winit::data_transfer::DataTransferId;

/// The time for animations, tasks and clicks. Only with the feature `headless` can it be held,
/// otherwise this is nothing and `now` is `Instant::now`.
#[derive(Default)]
pub struct Clock {
    /// Set by `Headless`, whose time only passes when told to.
    #[cfg(feature = "headless")]
    pub held: Option<Instant>,
}

impl Clock {
    #[inline]
    pub fn now(&self) -> Instant {
        #[cfg(feature = "headless")]
        if let Some(now) = self.held {
            return now;
        }
        Instant::now()
    }

    /// Whether this is a tree of `Headless`, which has no window and never gets one.
    #[inline]
    pub fn is_held(&self) -> bool {
        #[cfg(feature = "headless")]
        return self.held.is_some();
        #[cfg(not(feature = "headless"))]
        false
    }
}

#[derive(Default)]
pub struct RenderTree {
    pub id: WindowId,
    /// Waiting for the app.
    pub requests: Vec<Request>,
    /// The drag out to other apps that is going on, and who hears how it ends.
    pub outgoing: Option<(DataTransferId, DragEnd)>,
    pub nodes: Nodes,
    pub scene: Scene,
    pub input: Input,
    pub window: WindowState,
    pub tasks: Scheduler,
    pub animations: Animations,
    pub globals: Globals,
    pub hooks: Hooks,
    /// How a thread wakes this window, set by the app.
    pub waker: Waker,
    /// Runs what is done with the tray icon, see `Ui::set_tray`.
    #[cfg(feature = "tray")]
    pub tray: Option<TaskId>,
    /// Set by `Ui::close`, the event loop exits when it sees it.
    pub quit: bool,
    pub gpu: Option<Gpu>,
    /// Font files and the default font waiting for the GPU, which owns the fonts.
    pub new_fonts: Vec<Vec<u8>>,
    pub new_default_font: Option<Font>,
    states: StateTree,
    pub(crate) shared: Shareds,
    /// The version of the global colors this was last painted with.
    global_colors: u32,
    pub clock: Clock,
}

// Setting it up.
impl RenderTree {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn for_window(id: WindowId) -> Self {
        let mut tree = Self::new();
        tree.id = id;
        tree.nodes.arena = Arena::starting_at(id.generations());
        tree.states = StateTree::starting_at(id.generations());
        tree.shared = Shareds::starting_at(id.generations());
        // colors have fewer generations, 256 apart from one window to the next
        tree.scene.colors = Colors::starting_at(id.generations() >> 16);
        tree
    }

    pub fn ui(&mut self) -> Ui<'_> {
        Ui {
            tree: TreeCell::new(self),
            parent: None,
        }
    }

    /// Creates the GPU state for the window. Until this is called `draw` does nothing.
    pub fn run(
        &mut self,
        window: Arc<dyn Window>,
        config: &WgpuConfig,
        shared: Option<&Shared>,
    ) -> Result<(), Box<dyn Error>> {
        match &mut self.gpu {
            // it was hidden, and this is its new window
            Some(gpu) => {
                gpu.attach(window.clone())?;
                self.scene.fresh = true;
                self.nodes.dirty = true;
            }
            None => {
                let mut gpu = Gpu::new(window.clone(), config, shared, self.window.transparent)?;
                gpu.set_waker(self.waker.clone());
                self.gpu = Some(gpu);
            }
        }

        let size = window.surface_size();
        self.window.physical = [size.width, size.height];
        self.window.display_scale = window.scale_factor() as f32;
        self.window.theme = window.theme();
        self.window.handle = Some(window);
        self.window.apply_wanted();

        // a scale asked for during setup, before there was a GPU to tell
        self.apply_scale();
        self.apply_fonts();
        self.window.apply_cursor();

        if std::mem::replace(&mut self.window.opened, true) {
            // the focus was kept and its handlers told, only this window was not
            let takes_text = self.takes_text(self.input.focused);
            self.window.ime_enabled(takes_text);
        } else if let Some(id) = self.input.focused.take() {
            // focus asked for during setup happens now that there is a window
            self.set_focus(Some(id));
        }
        Ok(())
    }
}

// Hiding.
impl RenderTree {
    /// The desktop asked to close the window: asks the handlers, then quits or hides.
    pub fn close_asked(&mut self) {
        if !self.close_requested() {
            return;
        }
        let hides = self.window.run_in_background;
        #[cfg(feature = "tray")]
        let hides = hides || self.window.tray_background;
        if hides {
            self.ui().set_window_visible(false);
            return;
        }
        self.quit = true;
    }

    /// Lets go of the window. The UI stays as it is, and `run` gives it another one.
    pub fn close_window_surface(&mut self) {
        // what would have come from the window, which will not now
        self.drop_mouse();
        self.window_focus(false);
        self.hover(Vec2::splat(-1.0));
        self.input.touchpad.stop();
        self.input.modifiers = Default::default();
        self.input.frame_due = false;
        self.window.occluded = false;
        if let Some(gpu) = &mut self.gpu {
            gpu.detach();
        }
        self.window.close();
    }
}

// The frame.
impl RenderTree {
    /// Returns false if the frame was skipped and should be retried. With `DEBUG`, `overlay`
    /// is the pointer the debug overlay is drawn for. Without it that code is not compiled in.
    pub fn draw<const DEBUG: bool>(&mut self, overlay: Option<Vec2>) -> bool {
        if !self.prepare() {
            return false;
        }

        // the pointer moves the overlay, so what it adds is uploaded every frame
        let overlay = if DEBUG {
            overlay.map(|pointer| self.debug_layer(pointer))
        } else {
            None
        };

        let window = self.window.handle.clone();
        // on Wayland this paces redraws, so a hidden window gets none and cannot block the others
        let notify = || {
            if let Some(window) = window {
                window.pre_present_notify();
            }
        };

        let Some(gpu) = &mut self.gpu else {
            return false;
        };
        let scene = &mut self.scene;
        let background = scene.colors.set_to(WindowColor::Background as u32);
        gpu.set_clear(background);
        let base = scene.layers.len();
        let changed = scene.fresh || overlay.is_some();
        // the overlay is only there for this draw
        scene.layers.extend(overlay);
        let drawn = gpu.draw(
            &scene.layers,
            &scene.transforms,
            &scene.stops,
            changed,
            notify,
        );

        scene.layers.truncate(base);
        scene.fresh &= !drawn;
        drawn
    }

    /// Everything before drawing: hooks, animations, `on_update` and the layout. False without a
    /// GPU.
    pub fn prepare(&mut self) -> bool {
        if self.gpu.is_none() {
            return false;
        }
        timed!(Frame);

        // before layout, so what they change is part of this frame
        {
            timed!(Hooks);
            self.run_hooks(|hooks| &hooks.draw);
        }
        // after the hooks, so what they start moves in this frame
        {
            timed!(Animations);
            self.run_animations(self.clock.now());
        }
        {
            timed!(Updates);
            self.run_updates();
        }

        let Some(gpu) = &mut self.gpu else {
            return false;
        };
        if self.nodes.is_dirty() {
            {
                timed!(Layout);
                draw::layout(&mut self.nodes, &mut self.scene, gpu, self.window.size());
            }
            if !self.hooks.layout.is_empty() {
                timed!(LayoutHooks);
                self.run_hooks(|hooks: &Hooks| &hooks.layout);
            }
        }
        true
    }
}

// Elements.
impl RenderTree {
    /// Whether the global colors changed since this was last asked, which dirties the tree.
    pub(crate) fn follow_global_colors(&mut self) -> bool {
        let version = global_version();
        let changed = std::mem::replace(&mut self.global_colors, version) != version;
        if changed {
            self.nodes.repaint_mutator();
        }
        changed
    }

    /// Mutable access for the `Ui` accessors. Marking the tree is left to the caller.
    pub fn element_mut(&mut self, id: NodeId) -> Option<&mut Element> {
        if self.input.firing == Some(id) {
            self.input.touched = true;
        }
        self.nodes.get_mut(id).map(|node| &mut node.element)
    }

    pub fn remove_element(&mut self, id: NodeId) -> bool {
        let removed = self.nodes.remove(id);
        self.forget_removed();
        removed
    }

    pub fn clear_children(&mut self, id: NodeId) -> bool {
        let cleared = self.nodes.clear_children(id);
        self.forget_removed();
        cleared
    }

    fn forget_removed(&mut self) {
        let nodes = &self.nodes;
        let gone = |id: &NodeId| !nodes.contains(*id);
        if self.input.hovered.as_ref().is_some_and(gone) {
            self.input.hovered = None;
        }
        if self.input.captured.as_ref().is_some_and(gone) {
            self.input.captured = None;
        }
        self.input.selection.retain(|id| !gone(id));
        // through `set_focus`, so the input method is turned off with a text field that is gone
        if self.input.focused.as_ref().is_some_and(gone) {
            self.set_focus(None);
        }
        self.tasks.drop_orphans(&self.nodes);
        self.animations.drop_orphans(&self.nodes);
    }
}

// Size, scale and fonts.
impl RenderTree {
    pub fn resize(&mut self, width: u32, height: u32) {
        let Some(gpu) = &mut self.gpu else {
            return;
        };
        self.window.physical = [width, height];
        if width > 0 && height > 0 {
            self.window.asked = self.window.size();
        }
        gpu.resize(width, height);
        self.nodes.dirty = true;
    }

    /// The window moved to a display with another scale, or the user changed it.
    pub fn rescale(&mut self, scale: f32) {
        self.window.display_scale = scale;
        self.apply_scale();
    }

    /// Overrides the display's scale, or goes back to it with `None`.
    pub fn set_user_scale(&mut self, scale: Option<f32>) {
        self.window.user_scale = scale;
        self.apply_scale();
    }

    fn apply_scale(&mut self) {
        let scale = self.window.user_scale.unwrap_or(self.window.display_scale);
        self.window.scale = scale;
        if let Some(gpu) = &mut self.gpu {
            gpu.set_scale(scale);
        }
        self.nodes.dirty = true;
    }

    /// Hands waiting fonts to the GPU. Before `run` there is none, and `run` calls this again.
    pub fn apply_fonts(&mut self) {
        let Some(gpu) = &mut self.gpu else {
            return;
        };
        for data in self.new_fonts.drain(..) {
            gpu.load_font(data);
        }
        if let Some(font) = self.new_default_font.take() {
            gpu.set_default_font(font);
        }
        // text measured without a GPU or with other fonts
        self.nodes.forget_sizes();
        self.nodes.dirty = true;
    }
}

// The user's states.
impl RenderTree {
    pub fn add_state<T: 'static>(&mut self, state: T) -> SharedState<T> {
        self.states.insert(state)
    }

    pub fn state_mut<T: 'static>(&mut self, id: StateId) -> Option<State<'_, T>> {
        self.states.get_mut_arena(id)
    }

    pub fn shared_state<T: 'static>(&mut self, id: StateId) -> Option<SharedState<T>> {
        self.states.get_mut(id)
    }

    pub fn remove_state(&mut self, id: StateId) -> bool {
        self.states.remove(id)
    }
}
