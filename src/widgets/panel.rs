use crate::{
    Ui,
    elements::{NodeId, frame::Frame},
    utils::{Color, Size},
};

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

    pub fn clip(mut self, clip: bool) -> Self {
        self.frame = self.frame.clip(clip);
        self
    }

    pub fn scrollable(mut self, scrollable: bool) -> Self {
        self.frame = self.frame.scrollable(scrollable);
        self
    }

    pub fn scroll_bar(mut self, scroll_bar: bool) -> Self {
        self.frame = self.frame.scroll_bar(scroll_bar);
        self
    }

    pub fn build(self, ui: &mut Ui, children: impl FnOnce(&mut Ui)) -> NodeId {
        let id = ui.frame(self.frame);
        ui.child_of(id, children);
        id
    }
}
