use crate::{
    Ui,
    raw_elements::{NodeId, frame::Frame},
    utils::{Color, Size},
    widgets::chain,
};

/// A frame that takes children.
pub struct Panel {
    frame: Frame,
}

impl Panel {
    pub fn new(width: Size, height: Size, color: Color) -> Self {
        Self {
            frame: Frame::new(width, height, color),
        }
    }

    frame_methods!();
    rounded_methods!();

    /// Nothing behind it gets input, for popups and modals.
    pub fn block_input(mut self, block: bool) -> Self {
        self.frame = self.frame.block_input(block);
        self
    }

    /// Cuts off children outside of it.
    pub fn clip(mut self, clip: bool) -> Self {
        self.frame = self.frame.clip(clip);
        self
    }

    pub fn scrollable(mut self, scrollable: bool) -> Self {
        self.frame = self.frame.scrollable(scrollable);
        self
    }

    pub fn scrollable_x(mut self, scrollable: bool) -> Self {
        self.frame = self.frame.scrollable_x(scrollable);
        self
    }

    pub fn scroll_bar(mut self, scroll_bar: bool) -> Self {
        self.frame = self.frame.scroll_bar(scroll_bar);
        self
    }

    /// Another color while the mouse is over it.
    pub fn hover(mut self, color: Color) -> Self {
        let base = self.frame.style.color;
        let handlers = self.frame.handlers_mut();
        chain(&mut handlers.hover, move |_, (s, _)| s.color = color);
        chain(&mut handlers.leave, move |_, (s, _)| s.color = base);
        self
    }

    pub fn set_visible(ui: &mut Ui, id: NodeId, visible: bool) {
        if let Some(f) = ui.frame_mut(id) {
            f.visible = visible;
        }
    }

    pub fn set_width(ui: &mut Ui, id: NodeId, width: Size) {
        if let Some(f) = ui.frame_mut(id) {
            f.geometry.width = width;
        }
    }

    pub fn build(self, ui: &mut Ui, children: impl FnOnce(&mut Ui)) -> NodeId {
        let id = ui.frame(self.frame);
        ui.child_of(id, children);
        id
    }
}
