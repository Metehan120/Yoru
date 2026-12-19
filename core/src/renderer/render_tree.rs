//! Everything a running UI owns, and its frame loop.

use std::{cell::RefCell, error::Error, rc::Rc, sync::Arc, time::Instant};

use winit::{
    dpi::{LogicalPosition, LogicalSize},
    window::{
        ImeCapabilities, ImeEnableRequest, ImeHint, ImePurpose, ImeRequest, ImeRequestData, Window,
    },
};

use crate::{
    app::Waker,
    gpu::{Gpu, Shared},
    gpu_config::WgpuConfig,
    raw_elements::{Element, NodeId},
    renderer::{
        animation::Animations,
        arena::Arena,
        draw,
        input::{Globals, Input},
        next_id,
        nodes::Nodes,
        paint::Scene,
        tasks::Scheduler,
        timed,
    },
    states::{SharedState, State, StateId},
    ui::Ui,
    utils::{Cursor, Font, Vec2},
    window::{Request, WindowId, WindowOptions},
};
use crate::{states::StateTree, ui::TreeCell};

/// Names a draw or layout hook, to remove it.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct HookId(u64);

type FrameHook = Rc<RefCell<dyn FnMut(&mut Ui)>>;

#[derive(Default)]
pub struct Hooks {
    pub draw: HookList,
    pub layout: HookList,
    /// Nodes with an `on_update` handler.
    pub updates: Vec<NodeId>,
    /// The hooks being run, kept between frames so that running them allocates nothing.
    running: Vec<FrameHook>,
}

#[derive(Default)]
pub struct HookList(Vec<(HookId, FrameHook)>);

impl HookList {
    pub fn add(&mut self, hook: FrameHook) -> HookId {
        let id = HookId(next_id());
        self.0.push((id, hook));
        id
    }

    pub fn remove(&mut self, id: HookId) {
        self.0.retain(|(hook, _)| *hook != id);
    }
}

pub struct WindowState {
    /// Kept for the input method and the mouse cursor.
    pub handle: Option<Arc<dyn Window>>,
    /// In physical pixels. Everything else is in logical ones, see `size`.
    pub physical: [u32; 2],
    /// The logical size asked for, which `size` is until the window exists, and then the last
    /// size it had, for while it is minimized.
    pub asked: Vec2,
    /// Physical pixels per logical pixel: `user_scale` if there is one, else `display_scale`.
    pub scale: f32,
    /// What the display asks for, followed when the window moves to another display.
    pub display_scale: f32,
    /// Set with `Ui::set_scale_factor`, and kept over changes of the display.
    pub user_scale: Option<f32>,
    /// Asked for with `Ui::set_cursor`, shown where nothing under the mouse has its own.
    pub cursor: Cursor,
    /// The cursor of what is under the mouse, which wins over `cursor`.
    pub hover_cursor: Option<Cursor>,
    shown_cursor: Cursor,
    ime: Ime,
}

/// What the input method was told, kept so it can be enabled with the latest of it.
struct Ime {
    enabled: bool,
    purpose: ImePurpose,
    area: (Vec2, Vec2),
}

impl Default for WindowState {
    fn default() -> Self {
        Self {
            handle: None,
            physical: [0, 0],
            asked: WindowOptions::DEFAULT_SIZE,
            scale: 1.0,
            display_scale: 1.0,
            user_scale: None,
            cursor: Cursor::Normal,
            hover_cursor: None,
            shown_cursor: Cursor::Normal,
            ime: Ime {
                enabled: false,
                purpose: ImePurpose::Normal,
                area: (Vec2::ZERO, Vec2::new(1.0, 1.0)),
            },
        }
    }
}

impl WindowState {
    pub fn size(&self) -> Vec2 {
        if self.physical.contains(&0) {
            return self.asked;
        }
        Vec2::new(self.physical[0] as f32, self.physical[1] as f32) / self.scale
    }

    fn ime_data(&self) -> ImeRequestData {
        let (pos, size) = self.ime.area;
        ImeRequestData::default()
            .with_hint_and_purpose(ImeHint::NONE, self.ime.purpose)
            .with_cursor_area(
                LogicalPosition::new(pos.x() as f64, pos.y() as f64).into(),
                LogicalSize::new(size.x().max(1.0) as f64, size.y().max(1.0) as f64).into(),
            )
    }

    /// Turns the input method on or off, which is on while a text field has the focus.
    pub fn ime_enabled(&mut self, on: bool) {
        let Some(window) = &self.handle else { return };
        if on == self.ime.enabled {
            return;
        }
        let request = if on {
            let caps = ImeCapabilities::new()
                .with_hint_and_purpose()
                .with_cursor_area();
            match ImeEnableRequest::new(caps, self.ime_data()) {
                Some(enable) => ImeRequest::Enable(enable),
                None => return,
            }
        } else {
            ImeRequest::Disable
        };
        if window.request_ime_update(request).is_ok() {
            self.ime.enabled = on;
        }
    }

    /// Where the input method shows its candidates, in logical pixels.
    pub fn ime_area(&mut self, pos: Vec2, size: Vec2) {
        if self.ime.area == (pos, size) {
            return;
        }
        self.ime.area = (pos, size);
        self.ime_update();
    }

    pub fn ime_purpose(&mut self, purpose: ImePurpose) {
        if self.ime.purpose == purpose {
            return;
        }
        self.ime.purpose = purpose;
        self.ime_update();
    }

    fn ime_update(&self) {
        if let (Some(window), true) = (&self.handle, self.ime.enabled) {
            window
                .request_ime_update(ImeRequest::Update(self.ime_data()))
                .ok();
        }
    }

    pub fn apply_cursor(&mut self) {
        let wanted = self.hover_cursor.unwrap_or(self.cursor);
        if wanted == self.shown_cursor {
            return;
        }
        if let Some(window) = &self.handle {
            match wanted.icon() {
                Some(icon) => {
                    if self.shown_cursor == Cursor::Hidden {
                        window.set_cursor_visible(true);
                    }
                    window.set_cursor(winit::cursor::Cursor::Icon(icon));
                }
                None => window.set_cursor_visible(false),
            }
            self.shown_cursor = wanted;
        }
    }
}

#[derive(Default)]
pub struct RenderTree {
    pub id: WindowId,
    /// Waiting for the app.
    pub requests: Vec<Request>,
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
    /// Set by `Ui::close`, the event loop exits when it sees it.
    pub quit: bool,
    pub gpu: Option<Gpu>,
    /// Font files and the default font waiting for the GPU, which owns the fonts.
    pub new_fonts: Vec<Vec<u8>>,
    pub new_default_font: Option<Font>,
    states: StateTree,
}

impl RenderTree {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn for_window(id: WindowId) -> Self {
        let mut tree = Self::new();
        tree.id = id;
        tree.nodes.arena = Arena::starting_at(id.generations());
        tree.states = StateTree::starting_at(id.generations());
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
        let mut gpu = Gpu::new(window.clone(), config, shared)?;
        gpu.set_waker(self.waker.clone());
        self.gpu = Some(gpu);
        let size = window.surface_size();
        self.window.physical = [size.width, size.height];
        self.window.display_scale = window.scale_factor() as f32;
        self.window.handle = Some(window);
        // a scale asked for during setup, before there was a GPU to tell
        self.apply_scale();
        self.apply_fonts();
        self.window.apply_cursor();
        // focus asked for during setup happens now that there is a window
        if let Some(id) = self.input.focused.take() {
            self.set_focus(Some(id));
        }
        Ok(())
    }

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
        let base = scene.layers.len();
        let changed = scene.fresh || overlay.is_some();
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
            self.run_animations(Instant::now());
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
            if !self.hooks.layout.0.is_empty() {
                timed!(LayoutHooks);
                self.run_hooks(|hooks: &Hooks| &hooks.layout);
            }
        }
        true
    }

    fn run_hooks(&mut self, select: impl FnOnce(&Hooks) -> &HookList) {
        // a copy, since hooks can add and remove hooks
        let mut running = std::mem::take(&mut self.hooks.running);
        running.extend(select(&self.hooks).0.iter().map(|(_, hook)| hook.clone()));
        for hook in &running {
            (hook.borrow_mut())(&mut self.ui());
        }
        // the hooks go, so one that was removed is freed now
        running.clear();
        self.hooks.running = running;
    }

    pub fn run_updates(&mut self) {
        self.hooks.updates.retain(|&id| self.nodes.contains(id));
        // handlers only ever add to the list
        for i in 0..self.hooks.updates.len() {
            let id = self.hooks.updates[i];
            self.invoke(id, |h| &mut h.update, |ui, f| f(ui, id));
        }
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
        self.input.selection.retain(|id| !gone(id));
        if self.input.captured.as_ref().is_some_and(gone) {
            self.input.captured = None;
        }
        // through `set_focus`, so the input method is turned off with a text field that is gone
        if self.input.focused.as_ref().is_some_and(gone) {
            self.set_focus(None);
        }
        self.tasks.drop_orphans(&self.nodes);
        self.animations.drop_orphans(&self.nodes);
    }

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
