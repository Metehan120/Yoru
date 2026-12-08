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

pub struct Ui<'a> {
    pub(crate) tree: &'a mut RenderTree,
    pub(crate) parent: Option<NodeId>,
}

impl Ui<'_> {
    pub fn frame(&mut self, frame: Frame) -> NodeId {
        self.add(Element::Frame(frame))
    }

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

    pub fn child_of(&mut self, id: NodeId, f: impl FnOnce(&mut Ui)) {
        f(&mut Ui {
            tree: &mut *self.tree,
            parent: Some(id),
        });
        self.tree.nodes.relayout(id);
    }

    pub fn parent_area(&self) -> Option<Area> {
        Some(self.tree.nodes.node(self.parent?).element.geometry().area())
    }

    pub fn load_font(&mut self, data: Vec<u8>) -> Option<Font> {
        let mut found = cosmic_text::fontdb::Database::new();
        found.load_font_data(data.clone());
        let font = Font::named(&found.faces().next()?.families.first()?.0);
        self.tree.requests.push(Request::Font(data.clone()));
        self.tree.new_fonts.push(data);
        self.tree.apply_fonts();
        Some(font)
    }

    pub fn set_default_font(&mut self, font: Font) {
        self.tree.requests.push(Request::DefaultFont(font));
        self.tree.new_default_font = Some(font);
        self.tree.apply_fonts();
    }

    pub fn text_width(&mut self, text: &str, font_size: f32, font: Font) -> Option<f32> {
        Some(self.tree.gpu.as_mut()?.measure_text(text, font_size, font))
    }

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

    pub fn position_of(&self, id: NodeId) -> Option<Vec2> {
        Some(self.tree.nodes.get(id)?.element.geometry().pos)
    }

    pub fn set_ime_area(&self, pos: Vec2, size: Vec2) {
        if let Some(w) = &self.tree.window.handle {
            w.set_ime_cursor_area(
                winit::dpi::LogicalPosition::new(pos.x(), pos.y()),
                winit::dpi::LogicalSize::new(size.x().max(1.0), size.y().max(1.0)),
            );
        }
    }

    pub fn set_cursor(&mut self, cursor: Cursor) {
        self.tree.window.cursor = cursor;
        self.tree.window.apply_cursor();
    }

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

    pub fn blur(&mut self) -> bool {
        self.tree.set_focus(None)
    }

    pub fn focused(&self) -> Option<NodeId> {
        self.tree
            .input
            .focused
            .filter(|&id| self.tree.nodes.contains(id))
    }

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

    pub fn ctrl(&self) -> bool {
        self.tree.input.modifiers.control_key()
    }

    pub fn clicks(&self) -> u8 {
        self.tree.input.clicks
    }

    pub fn shortcut(&self) -> bool {
        self.tree.input.shortcut()
    }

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

    pub fn shift(&self) -> bool {
        self.tree.input.modifiers.shift_key()
    }

    pub fn stack(&mut self, layout: StackLayout, f: impl FnOnce(&mut Ui)) -> NodeId {
        let id = self.add(Element::Stack(layout));
        self.child_of(id, f);
        id
    }

    pub fn grid(&mut self, layout: GridLayout, f: impl FnOnce(&mut Ui)) -> NodeId {
        let id = self.add(Element::Grid(layout));
        self.child_of(id, f);
        id
    }

    pub fn frame_mut(&mut self, id: NodeId) -> Option<&mut Frame> {
        match self.tree.element_mut(id)? {
            Element::Frame(f) => Some(f),
            _ => None,
        }
    }

    pub fn text_mut(&mut self, id: NodeId) -> Option<&mut Text> {
        match self.tree.element_mut(id)? {
            Element::Text(t) => Some(t),
            _ => None,
        }
    }

    pub fn stack_mut(&mut self, id: NodeId) -> Option<&mut StackLayout> {
        match self.tree.element_mut(id)? {
            Element::Stack(s) => Some(s),
            _ => None,
        }
    }

    pub fn grid_mut(&mut self, id: NodeId) -> Option<&mut GridLayout> {
        match self.tree.element_mut(id)? {
            Element::Grid(g) => Some(g),
            _ => None,
        }
    }

    pub fn unload_texture(&mut self, id: NodeId) -> bool {
        self.frame_mut(id).is_some_and(|f| f.unload_texture())
    }

    pub fn load_texture(&mut self, id: NodeId, rgba: Vec<u8>, width: u32, height: u32) -> bool {
        self.frame_mut(id)
            .is_some_and(|f| f.load_texture(Arc::new(rgba), width, height))
    }

    pub fn add_on_draw<F: FnMut(&mut Ui) + 'static>(&mut self, f: F) -> HookId {
        self.tree.hooks.add(Rc::new(RefCell::new(f)))
    }

    pub fn remove_on_draw(&mut self, id: HookId) {
        self.tree.hooks.remove(id);
    }

    pub fn remove_element(&mut self, id: NodeId) -> bool {
        self.tree.remove_element(id)
    }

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

    pub fn cancel(&mut self, task: TaskId) -> bool {
        self.tree.tasks.cancel(task) || self.tree.animations.cancel(task)
    }

    pub fn on_keyboard_event<F>(&mut self, f: F) -> EventId
    where
        F: FnMut(&mut Ui, &crate::input::KeyEvent) + 'static,
    {
        self.tree.globals.add_key(Rc::new(RefCell::new(f)))
    }

    pub fn on_mouse_event<F>(&mut self, f: F) -> EventId
    where
        F: FnMut(&mut Ui, &MouseEvent) + 'static,
    {
        self.tree.globals.add_mouse(Rc::new(RefCell::new(f)))
    }

    pub fn on_file_drop<F: FnMut(&mut Ui, &FileDrop) + 'static>(&mut self, f: F) -> EventId {
        self.tree.globals.add_file(Rc::new(RefCell::new(f)))
    }

    pub fn on_window_focus<F: FnMut(&mut Ui, bool) + 'static>(&mut self, mut f: F) -> EventId {
        let f = move |ui: &mut Ui, &focused: &bool| f(ui, focused);
        self.tree.globals.add_focus(Rc::new(RefCell::new(f)))
    }

    pub fn on_close<F: FnMut(&mut Ui) -> bool + 'static>(&mut self, f: F) -> EventId {
        self.tree.globals.add_close(Rc::new(RefCell::new(f)))
    }

    pub fn window_id(&self) -> WindowId {
        self.tree.id
    }

    pub fn open_window(&mut self, options: WindowOptions, f: impl FnOnce(&mut Ui)) -> WindowId {
        let id = WindowId::next();
        let mut tree = RenderTree::for_window(id);
        f(&mut tree.ui());
        self.tree
            .requests
            .push(Request::Open(Box::new(tree), options));
        id
    }

    pub fn in_window(&mut self, id: WindowId, f: impl FnOnce(&mut Ui) + 'static) {
        self.tree.requests.push(Request::Run(id, Box::new(f)));
    }

    pub fn close_window(&mut self, id: WindowId) {
        self.tree.requests.push(Request::Close(id));
    }

    pub fn close(&mut self) {
        self.tree.quit = true;
    }

    /// CPU times of the parts of a frame so far. Goes through every recorded frame, so not for
    /// every frame.
    #[cfg(feature = "profile")]
    pub fn get_recordings(&self) -> Vec<Recording> {
        crate::renderer::profile::recordings()
    }

    pub fn remove_event(&mut self, id: EventId) -> bool {
        self.tree.globals.remove(id)
    }

    pub fn window_size(&self) -> Vec2 {
        self.tree.window.size()
    }

    pub fn scale_factor(&self) -> f32 {
        self.tree.window.scale
    }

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

    pub fn scroll_of(&self, id: NodeId) -> Option<Vec2> {
        Some(self.tree.nodes.get(id)?.element.geometry().scroll)
    }

    pub fn wanted_size(&self, id: NodeId) -> Option<Vec2> {
        let node = self.tree.nodes.get(id)?;
        Some(self.tree.nodes.wanted_of(node))
    }

    pub fn set_scroll(&mut self, id: NodeId, scroll: Vec2) {
        let Some(node) = self.tree.nodes.get_mut(id) else {
            return;
        };
        node.element.geometry_mut().scroll = scroll.max(Vec2::ZERO);
        self.tree.nodes.repaint(id);
    }

    pub fn shrink_memory(&mut self) -> usize {
        self.tree.nodes.arena.shrink()
    }

    pub fn clear_children(&mut self, id: NodeId) -> bool {
        self.tree.clear_children(id)
    }
}
