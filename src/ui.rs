use std::{
    cell::RefCell,
    rc::Rc,
    sync::Arc,
    time::{Duration, Instant},
};

#[cfg(feature = "profile")]
pub use crate::renderer::profile::Recording;
pub use crate::renderer::{input::EventId, render_tree::HookId, tasks::TaskId};

use crate::{
    raw_elements::{
        Element, FileDrop, MouseEvent, NodeId,
        events::Interest,
        frame::Frame,
        layout::{GridLayout, StackLayout},
        text::Text,
    },
    renderer::render_tree::RenderTree,
    utils::{Area, Cursor, Ease, Font, TextAlign, TextLayout, Vec2},
    window::{Request, WindowId, WindowOptions},
};

/// The tree of one window, and everything that can be done with it. `App::setup` and every handler
/// get one.
///
/// Elements are added under the current parent: the window itself at first, or the node whose
/// children are being built. They are named by `NodeId`, and stay until removed. Changing one through
/// `frame_mut` and the like marks it, and the next frame shows it. Methods given the id of a removed
/// node do nothing, and say so where they return something.
pub struct Ui<'a> {
    pub(crate) tree: &'a mut RenderTree,
    pub(crate) parent: Option<NodeId>,
}

impl Ui<'_> {
    /// Adds a frame under the current parent, drawn above it.
    pub fn frame(&mut self, frame: Frame) -> NodeId {
        self.add(Element::Frame(frame))
    }

    /// Adds a text under the current parent.
    pub fn text(&mut self, text: Text) -> NodeId {
        self.add(Element::Text(text))
    }

    fn add(&mut self, mut element: Element) -> NodeId {
        // children draw above frames, and at least as high as any parent
        if let Some(parent) = self.parent {
            let parent = &self.tree.nodes.node(parent).element;
            let above = matches!(parent, Element::Frame(_)) as u16;
            let base = parent.geometry().layer.saturating_add(above);
            let g = element.geometry_mut();
            g.layer = g.layer.saturating_add(base);
        }
        self.tree.nodes.insert(element, self.parent)
    }

    /// Runs `f` with `id` as the parent, so what it adds becomes children of `id`.
    pub fn child_of(&mut self, id: NodeId, f: impl FnOnce(&mut Ui)) {
        f(&mut Ui {
            tree: &mut *self.tree,
            parent: Some(id),
        });
        self.tree.nodes.relayout(id);
    }

    /// Where the last layout put the current parent. `None` at the top level.
    pub fn parent_area(&self) -> Option<Area> {
        Some(self.tree.nodes.node(self.parent?).element.geometry().area())
    }

    /// Adds the faces of a font file, for all windows. Returns the family of the first one, or `None`
    /// if the data is not a font.
    pub fn load_font(&mut self, data: Vec<u8>) -> Option<Font> {
        let mut found = cosmic_text::fontdb::Database::new();
        found.load_font_data(data.clone());
        let font = Font::named(&found.faces().next()?.families.first()?.0);
        self.tree.requests.push(Request::Font(data.clone()));
        self.tree.new_fonts.push(data);
        self.tree.apply_fonts();
        Some(font)
    }

    /// What `Font::Default` stands for, in all windows.
    pub fn set_default_font(&mut self, font: Font) {
        self.tree.requests.push(Request::DefaultFont(font));
        self.tree.new_default_font = Some(font);
        self.tree.apply_fonts();
    }

    /// The width of a text on one line. `None` until there is a window, whose fonts measure it.
    pub fn text_width(&mut self, text: &str, font_size: f32, font: Font) -> Option<f32> {
        Some(self.tree.gpu.as_mut()?.measure_text(text, font_size, font))
    }

    /// Where the lines and carets of a text wrapped at `width` would be. `None` until there is a
    /// window.
    pub fn text_layout(
        &mut self,
        text: &str,
        font_size: f32,
        width: f32,
        align: TextAlign,
        font: Font,
    ) -> Option<TextLayout> {
        Some(
            self.tree
                .gpu
                .as_mut()?
                .text_layout(text, font_size, width, align, font.into()),
        )
    }

    /// Where the last layout put a node, in window coordinates.
    pub fn position_of(&self, id: NodeId) -> Option<Vec2> {
        Some(self.tree.nodes.get(id)?.element.geometry().pos)
    }

    /// Where the input method shows its candidates, usually at the caret.
    pub fn set_ime_area(&self, pos: Vec2, size: Vec2) {
        if let Some(w) = &self.tree.window.handle {
            w.set_ime_cursor_area(
                winit::dpi::LogicalPosition::new(pos.x(), pos.y()),
                winit::dpi::LogicalSize::new(size.x().max(1.0), size.y().max(1.0)),
            );
        }
    }

    /// The mouse cursor where nothing under the mouse has its own, see `change_cursor`.
    pub fn set_cursor(&mut self, cursor: Cursor) {
        self.tree.window.cursor = cursor;
        self.tree.window.apply_cursor();
    }

    /// Gives a node the focus, which key events go to. False if it does not exist or has no key
    /// handler.
    pub fn focus(&mut self, id: NodeId) -> bool {
        if self.tree.input.focused == Some(id) {
            return self.tree.nodes.contains(id);
        }
        let node = self.tree.nodes.get(id);
        if !node.is_some_and(|n| n.element.listens(Interest::Focus)) {
            return false;
        }
        self.tree.set_focus(Some(id));
        true
    }

    /// Takes the focus away from whatever has it.
    pub fn blur(&mut self) -> bool {
        self.tree.set_focus(None)
    }

    /// The node with the focus.
    pub fn focused(&self) -> Option<NodeId> {
        self.tree
            .input
            .focused
            .filter(|&id| self.tree.nodes.contains(id))
    }

    /// The mouse cursor over a frame or text and its children.
    pub fn change_cursor(&mut self, id: NodeId, cursor: Cursor) -> bool {
        match self.tree.element_mut(id) {
            Some(Element::Frame(f)) => f.cursor = Some(cursor),
            Some(Element::Text(l)) => l.cursor = Some(cursor),
            _ => return false,
        }
        true
    }

    pub(crate) fn set_ime_password(&self, password: bool) {
        use winit::window::ImePurpose;
        if let Some(w) = &self.tree.window.handle {
            w.set_ime_purpose(if password {
                ImePurpose::Password
            } else {
                ImePurpose::Normal
            });
        }
    }

    /// Whether Ctrl is held.
    pub fn ctrl(&self) -> bool {
        self.tree.input.modifiers.control_key()
    }

    /// How many clicks in a row the last press was: 1, 2 or 3, then 1 again.
    pub fn clicks(&self) -> u8 {
        self.tree.input.clicks
    }

    /// Whether the modifier for shortcuts is held: Command on macOS, Ctrl elsewhere.
    pub fn shortcut(&self) -> bool {
        self.tree.input.shortcut()
    }

    /// What is selected in a `Text`.
    pub fn selected_text(&self) -> Option<String> {
        self.tree.selected_text()
    }

    /// The modifier for jumping by word: Option on macOS, Ctrl elsewhere.
    pub fn word_jump(&self) -> bool {
        if cfg!(target_os = "macos") {
            self.tree.input.modifiers.alt_key()
        } else {
            self.tree.input.modifiers.control_key()
        }
    }

    /// Whether Shift is held.
    pub fn shift(&self) -> bool {
        self.tree.input.modifiers.shift_key()
    }

    /// Adds a row or column, with the children `f` adds.
    pub fn stack(&mut self, layout: StackLayout, f: impl FnOnce(&mut Ui)) -> NodeId {
        let id = self.add(Element::Stack(layout));
        self.child_of(id, f);
        id
    }

    /// Adds a grid, with the children `f` adds.
    pub fn grid(&mut self, layout: GridLayout, f: impl FnOnce(&mut Ui)) -> NodeId {
        let id = self.add(Element::Grid(layout));
        self.child_of(id, f);
        id
    }

    /// A frame to change, which marks it to be laid out and drawn again. `None` if `id` is not a
    /// frame.
    pub fn frame_mut(&mut self, id: NodeId) -> Option<&mut Frame> {
        match self.tree.element_mut(id)? {
            Element::Frame(f) => Some(f),
            _ => None,
        }
    }

    /// `frame_mut` for a text.
    pub fn text_mut(&mut self, id: NodeId) -> Option<&mut Text> {
        match self.tree.element_mut(id)? {
            Element::Text(t) => Some(t),
            _ => None,
        }
    }

    /// `frame_mut` for a row or column.
    pub fn stack_mut(&mut self, id: NodeId) -> Option<&mut StackLayout> {
        match self.tree.element_mut(id)? {
            Element::Stack(s) => Some(s),
            _ => None,
        }
    }

    /// `frame_mut` for a grid.
    pub fn grid_mut(&mut self, id: NodeId) -> Option<&mut GridLayout> {
        match self.tree.element_mut(id)? {
            Element::Grid(g) => Some(g),
            _ => None,
        }
    }

    /// Removes a frame's image. False if there was none.
    pub fn unload_texture(&mut self, id: NodeId) -> bool {
        self.frame_mut(id).is_some_and(|f| f.unload_texture())
    }

    /// Gives a frame an image of RGBA pixels, replacing any it had. False if the length does not match
    /// the size.
    pub fn load_texture(&mut self, id: NodeId, rgba: Vec<u8>, width: u32, height: u32) -> bool {
        self.frame_mut(id)
            .is_some_and(|f| f.load_texture(Arc::new(rgba), width, height))
    }

    /// Runs `f` before every frame that is drawn. It does not cause frames: for continuous motion,
    /// ask for the next one with a `Waker`, or use `animate`.
    pub fn add_on_draw<F: FnMut(&mut Ui) + 'static>(&mut self, f: F) -> HookId {
        self.tree.hooks.add(Rc::new(RefCell::new(f)))
    }

    pub fn remove_on_draw(&mut self, id: HookId) {
        self.tree.hooks.remove(id);
    }

    /// Removes a node and everything under it.
    pub fn remove_element(&mut self, id: NodeId) -> bool {
        self.tree.remove_element(id)
    }

    /// Runs `f` before every drawn frame for as long as the frame exists. False if `id` is not a
    /// frame.
    pub fn on_update<F: FnMut(&mut Ui, NodeId) + 'static>(&mut self, id: NodeId, f: F) -> bool {
        let Some(frame) = self.frame_mut(id) else {
            return false;
        };
        frame.handlers_mut().input.update = Some(Box::new(f));
        if !self.tree.hooks.updates.contains(&id) {
            self.tree.hooks.updates.push(id);
        }
        true
    }

    /// Runs `f` once, after `delay`, on the UI thread. The task belongs to the node `id` and is dropped
    /// with it.
    pub fn after<F: FnOnce(&mut Ui, NodeId) + 'static>(
        &mut self,
        id: NodeId,
        delay: Duration,
        f: F,
    ) -> TaskId {
        let mut f = Some(f);
        let once = move |ui: &mut Ui, id| {
            if let Some(f) = f.take() {
                f(ui, id);
            }
        };
        self.tree
            .tasks
            .schedule(&self.tree.nodes, id, delay, None, Box::new(once))
    }

    /// Runs `f` every `period`, at least a millisecond, until cancelled or the node `id` is removed.
    /// The next run is timed from the last one, so after a stall it runs once instead of catching up.
    pub fn every<F: FnMut(&mut Ui, NodeId) + 'static>(
        &mut self,
        id: NodeId,
        period: Duration,
        f: F,
    ) -> TaskId {
        self.tree
            .tasks
            .schedule(&self.tree.nodes, id, period, Some(period), Box::new(f))
    }

    /// Calls `f` once per frame for `duration`, with the progress from 0 to 1 shaped by `ease`. The
    /// last call gets the end. Frames are drawn as long as it runs. It belongs to the node `id` and is
    /// dropped with it.
    pub fn animate<F: FnMut(&mut Ui, NodeId, f32) + 'static>(
        &mut self,
        id: NodeId,
        duration: Duration,
        ease: Ease,
        f: F,
    ) -> TaskId {
        let start = self.tree.window.handle.is_some().then(Instant::now);
        self.tree
            .animations
            .add(&self.tree.nodes, id, duration, ease, start, Box::new(f))
    }

    /// Stops a task or an animation. False if it already finished.
    pub fn cancel(&mut self, task: TaskId) -> bool {
        self.tree.tasks.cancel(task) || self.tree.animations.cancel(task)
    }

    /// Every key event of the window, whatever has the focus.
    pub fn on_keyboard_event<F>(&mut self, f: F) -> EventId
    where
        F: FnMut(&mut Ui, &crate::input::KeyEvent) + 'static,
    {
        self.tree.globals.add_key(Rc::new(RefCell::new(f)))
    }

    /// Every mouse event of the window, whatever is under the cursor.
    pub fn on_mouse_event<F>(&mut self, f: F) -> EventId
    where
        F: FnMut(&mut Ui, &MouseEvent) + 'static,
    {
        self.tree.globals.add_mouse(Rc::new(RefCell::new(f)))
    }

    /// Files dragged onto the window. winit does not report them on Wayland.
    pub fn on_file_drop<F: FnMut(&mut Ui, &FileDrop) + 'static>(&mut self, f: F) -> EventId {
        self.tree.globals.add_file(Rc::new(RefCell::new(f)))
    }

    /// Called with whether the window has the focus, when that changes.
    pub fn on_window_focus<F: FnMut(&mut Ui, bool) + 'static>(&mut self, mut f: F) -> EventId {
        let f = move |ui: &mut Ui, &focused: &bool| f(ui, focused);
        self.tree.globals.add_focus(Rc::new(RefCell::new(f)))
    }

    /// Asked when the window is about to be closed by the desktop. Returning false keeps it open.
    /// All close handlers are asked.
    pub fn on_close<F: FnMut(&mut Ui) -> bool + 'static>(&mut self, f: F) -> EventId {
        self.tree.globals.add_close(Rc::new(RefCell::new(f)))
    }

    /// The window this tree belongs to.
    pub fn window_id(&self) -> WindowId {
        self.tree.id
    }

    /// Opens another window. `f` builds it right away, and it appears after the current handler. Each
    /// window has its own tree, so ids from one mean nothing in another.
    pub fn open_window(&mut self, options: WindowOptions, f: impl FnOnce(&mut Ui)) -> WindowId {
        let id = WindowId::next();
        let mut tree = RenderTree::for_window(id);
        f(&mut tree.ui());
        self.tree
            .requests
            .push(Request::Open(Box::new(tree), options));
        id
    }

    /// Runs `f` with another window's tree, after the current handler. Nothing happens if that window
    /// is gone.
    pub fn in_window(&mut self, id: WindowId, f: impl FnOnce(&mut Ui) + 'static) {
        self.tree.requests.push(Request::Run(id, Box::new(f)));
    }

    /// Closes a window without asking its close handlers.
    pub fn close_window(&mut self, id: WindowId) {
        self.tree.requests.push(Request::Close(id));
    }

    /// Closes this window without asking its close handlers. Closing the main one quits.
    pub fn close(&mut self) {
        self.tree.quit = true;
    }

    /// CPU times of the parts of a frame so far. Goes through every recorded frame, so not for
    /// every frame.
    #[cfg(feature = "profile")]
    pub fn get_recordings(&self) -> Vec<Recording> {
        crate::renderer::profile::recordings()
    }

    /// Removes a window-wide handler. False if it was gone already.
    pub fn remove_event(&mut self, id: EventId) -> bool {
        self.tree.globals.remove(id)
    }

    /// In logical pixels.
    pub fn window_size(&self) -> Vec2 {
        self.tree.window.size()
    }

    /// Physical pixels per logical pixel.
    pub fn scale_factor(&self) -> f32 {
        self.tree.window.scale
    }

    /// Calls `f` with the window size before the first frame and after each change. It is a draw hook,
    /// removed with `remove_on_draw`.
    pub fn on_resize<F: FnMut(&mut Ui, Vec2) + 'static>(&mut self, mut f: F) -> HookId {
        let mut last = None;
        self.add_on_draw(move |ui| {
            let window = ui.window_size();
            if last != Some(window.get()) {
                last = Some(window.get());
                f(ui, window);
            }
        })
    }

    /// How far a node's content is scrolled.
    pub fn scroll_of(&self, id: NodeId) -> Option<Vec2> {
        Some(self.tree.nodes.get(id)?.element.geometry().scroll)
    }

    /// The size a node would take if nothing constrained it, as `Size::Auto` uses.
    pub fn wanted_size(&self, id: NodeId) -> Option<Vec2> {
        let node = self.tree.nodes.get(id)?;
        Some(self.tree.nodes.wanted_of(node))
    }

    /// Scrolls a node without measuring it again. The next frame keeps the position inside the
    /// content.
    pub fn set_scroll(&mut self, id: NodeId, scroll: Vec2) {
        let Some(node) = self.tree.nodes.get_mut(id) else {
            return;
        };
        node.element.geometry_mut().scroll = scroll.max(Vec2::ZERO);
        self.tree.nodes.repaint(id);
    }

    /// Gives back memory kept for removed nodes and returns how many bytes. A live node keeps the room
    /// before its slot.
    pub fn shrink_memory(&mut self) -> usize {
        self.tree.nodes.arena.shrink()
    }

    /// Removes everything under a node.
    pub fn clear_children(&mut self, id: NodeId) -> bool {
        self.tree.clear_children(id)
    }
}
