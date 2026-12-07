use std::{cell::RefCell, rc::Rc, sync::Arc, time::Duration};

pub use crate::renderer::{input::EventId, tasks::TaskId};

use crate::{
    elements::{
        Element, FileDrop, MouseEvent, Node, NodeId,
        frame::Frame,
        layout::{GridLayout, HorizontalLayout, VerticalLayout},
        on_draw::OnDraw,
        text::Label,
    },
    renderer::render_tree::RenderTree,
    utils::{Cursor, Font, SizePos, TextAlign, TextLayout, Vec2},
};

pub struct Ui<'a> {
    pub(crate) tree: &'a mut RenderTree,
    pub(crate) parent: Option<NodeId>,
}

impl Ui<'_> {
    pub fn frame(&mut self, frame: Frame) -> NodeId {
        self.add(Element::Frame(frame))
    }

    pub fn text_label(&mut self, label: Label) -> NodeId {
        self.add(Element::Label(label))
    }

    fn add(&mut self, mut element: Element) -> NodeId {
        if let Some(p) = self.parent {
            let parent = &self.tree.node(p).element;
            let bump = matches!(parent, Element::Frame(_)) as u16;
            let base = parent.geometry().layer.saturating_add(bump);

            let g = element.geometry_mut();
            g.layer = g.layer.saturating_add(base);
        }
        let node = Node::new_element(element, self.parent, None);
        self.tree.insert(node)
    }

    pub fn child_of(&mut self, id: NodeId, f: impl FnOnce(&mut Ui)) {
        f(&mut Ui {
            tree: &mut *self.tree,
            parent: Some(id),
        });
        self.tree.mark(id);
    }

    pub fn parent_size_pos(&self) -> Option<SizePos> {
        let parent = self.tree.node(self.parent?);
        let geometry = parent.element.geometry();
        Some(SizePos {
            size: geometry.size,
            pos: geometry.pos,
        })
    }

    pub fn load_font(&mut self, data: Vec<u8>) -> Option<Font> {
        let mut found = glyphon::fontdb::Database::new();
        found.load_font_data(data.clone());
        let font = Font::named(&found.faces().next()?.families.first()?.0);
        self.tree.new_fonts.push(data);
        self.tree.apply_fonts();
        self.tree.dirty = true;
        Some(font)
    }

    pub fn set_default_font(&mut self, font: Font) {
        self.tree.new_default_font = Some(font);
        self.tree.apply_fonts();
        self.tree.dirty = true;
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
                .text_layout(text, font_size, width, align, font),
        )
    }

    pub fn position_of(&self, id: NodeId) -> Option<Vec2> {
        Some(self.tree.dynamic_tree.get(&id)?.element.geometry().pos)
    }

    pub fn set_ime_area(&self, pos: Vec2, size: Vec2) {
        if let Some(w) = &self.tree.window_handle {
            w.set_ime_cursor_area(
                winit::dpi::LogicalPosition::new(pos.x(), pos.y()),
                winit::dpi::LogicalSize::new(size.x().max(1.0), size.y().max(1.0)),
            );
        }
    }

    pub fn set_cursor(&mut self, cursor: Cursor) {
        self.tree.cursor = cursor;
        self.tree.apply_cursor();
    }

    pub fn focus(&mut self, id: NodeId) -> bool {
        if self.tree.focused == Some(id) {
            return self.tree.dynamic_tree.contains_key(&id);
        }
        let node = self.tree.dynamic_tree.get(&id);
        if !node.is_some_and(|n| n.element.focusable()) {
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
            .focused
            .filter(|id| self.tree.dynamic_tree.contains_key(id))
    }

    pub fn change_cursor(&mut self, id: NodeId, cursor: Cursor) -> bool {
        match self.tree.node_mut_for_ui(id).map(|n| &mut n.element) {
            Some(Element::Frame(f)) => f.cursor = Some(cursor),
            Some(Element::Label(l)) => l.cursor = Some(cursor),
            _ => return false,
        }
        true
    }

    pub(crate) fn set_ime_password(&self, password: bool) {
        use winit::window::ImePurpose;
        if let Some(w) = &self.tree.window_handle {
            w.set_ime_purpose(if password {
                ImePurpose::Password
            } else {
                ImePurpose::Normal
            });
        }
    }

    pub fn ctrl(&self) -> bool {
        self.tree.modifiers.control_key()
    }

    pub fn clicks(&self) -> u8 {
        self.tree.clicks
    }

    pub fn shortcut(&self) -> bool {
        self.tree.shortcut()
    }

    pub fn selected_text(&self) -> Option<String> {
        self.tree.selected_text()
    }

    /// The modifier for jumping by word: Option on macOS, Ctrl elsewhere.
    pub fn word_jump(&self) -> bool {
        if cfg!(target_os = "macos") {
            self.tree.modifiers.alt_key()
        } else {
            self.tree.modifiers.control_key()
        }
    }

    pub fn shift(&self) -> bool {
        self.tree.modifiers.shift_key()
    }

    pub fn vertical(&mut self, layout: VerticalLayout, f: impl FnOnce(&mut Ui)) -> NodeId {
        let id = self.add(Element::Vertical(layout));
        self.child_of(id, f);
        id
    }

    pub fn horizontal(&mut self, layout: HorizontalLayout, f: impl FnOnce(&mut Ui)) -> NodeId {
        let id = self.add(Element::Horizontal(layout));
        self.child_of(id, f);
        id
    }

    pub fn grid(&mut self, layout: GridLayout, f: impl FnOnce(&mut Ui)) -> NodeId {
        let id = self.add(Element::Grid(layout));
        self.child_of(id, f);
        id
    }

    pub fn frame_mut(&mut self, id: NodeId) -> Option<&mut Frame> {
        match &mut self.tree.node_mut_for_ui(id)?.element {
            Element::Frame(f) => Some(f),
            _ => None,
        }
    }

    pub fn text_mut(&mut self, id: NodeId) -> Option<&mut Label> {
        match &mut self.tree.node_mut_for_ui(id)?.element {
            Element::Label(f) => Some(f),
            _ => None,
        }
    }

    pub fn vertical_mut(&mut self, id: NodeId) -> Option<&mut VerticalLayout> {
        match &mut self.tree.node_mut_for_ui(id)?.element {
            Element::Vertical(f) => Some(f),
            _ => None,
        }
    }

    pub fn horizontal_mut(&mut self, id: NodeId) -> Option<&mut HorizontalLayout> {
        match &mut self.tree.node_mut_for_ui(id)?.element {
            Element::Horizontal(f) => Some(f),
            _ => None,
        }
    }

    pub fn grid_mut(&mut self, id: NodeId) -> Option<&mut GridLayout> {
        match &mut self.tree.node_mut_for_ui(id)?.element {
            Element::Grid(f) => Some(f),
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

    pub fn add_on_draw(&mut self, f: OnDraw) -> NodeId {
        self.tree.insert_on_draw(f)
    }

    pub fn remove_on_draw(&mut self, id: NodeId) {
        self.tree.remove_on_draw(id);
    }

    pub fn remove_element(&mut self, id: NodeId) -> bool {
        self.tree.remove_element(id)
    }

    pub fn on_update<F: FnMut(&mut Ui, NodeId) + 'static>(&mut self, id: NodeId, f: F) -> bool {
        let Some(frame) = self.frame_mut(id) else {
            return false;
        };
        frame.on_update = Some(Box::new(f));
        if !self.tree.updates.contains(&id) {
            self.tree.updates.push(id);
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
        self.tree.schedule(id, delay, None, Box::new(once))
    }

    pub fn every<F: FnMut(&mut Ui, NodeId) + 'static>(
        &mut self,
        id: NodeId,
        period: Duration,
        f: F,
    ) -> TaskId {
        self.tree.schedule(id, period, Some(period), Box::new(f))
    }

    pub fn cancel(&mut self, task: TaskId) -> bool {
        self.tree.cancel(task)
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

    pub fn close(&mut self) {
        self.tree.quit = true;
    }

    pub fn remove_event(&mut self, id: EventId) -> bool {
        self.tree.globals.remove(id)
    }

    pub fn window_size(&self) -> Vec2 {
        self.tree.size()
    }

    pub fn scale_factor(&self) -> f32 {
        self.tree.scale
    }

    pub fn on_resize<F: FnMut(&mut Ui, Vec2) + 'static>(&mut self, mut f: F) -> NodeId {
        let mut last = None;
        self.add_on_draw(OnDraw::new(move |ui, _| {
            let window = ui.window_size();
            if last == Some(window.get()) {
                return;
            }
            last = Some(window.get());
            f(ui, window);
        }))
    }

    pub fn scroll_of(&self, id: NodeId) -> Option<f32> {
        Some(self.tree.dynamic_tree.get(&id)?.element.geometry().scroll)
    }

    pub fn wanted_size(&self, id: NodeId) -> Option<Vec2> {
        self.tree.dynamic_tree.contains_key(&id).then(|| {
            let (w, h) = self.tree.want(id);
            Vec2::new(w, h)
        })
    }

    pub fn set_scroll(&mut self, id: NodeId, scroll: f32) {
        let Some(node) = self.tree.dynamic_tree.get_mut(&id) else {
            return;
        };
        node.element.geometry_mut().scroll = scroll.max(0.0);
        self.tree.touch(id);
    }

    pub fn shrink_memory(&mut self) -> usize {
        self.tree.dynamic_tree.shrink()
    }

    pub fn clear_children(&mut self, id: NodeId) -> bool {
        self.tree.clear_children(id)
    }
}
