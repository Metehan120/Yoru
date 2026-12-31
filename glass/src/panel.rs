use crate::common::Place;
use yoru_core::{
    NodeId, Ui,
    utils::Size,
};

use crate::GlassStyle;

/// A piece of glass that takes children. The widgets built in it are tinted like glass but show no
/// backdrop of their own.
///
/// ```
/// # use yoru_core::utils::Size;
/// # use yoru_glass::GlassPanel;
/// # fn demo(ui: &mut yoru_core::Ui) {
/// GlassPanel::new(Size::Px(320.0), Size::Px(64.0)).build(ui, |_| {});
/// # }
/// ```
pub struct GlassPanel {
    width: Size,
    height: Size,
    place: Place,
    layer: u16,
    style: GlassStyle,
    scrollable: bool,
    round_clip: bool,
}

impl GlassPanel {
    pub fn new(width: Size, height: Size) -> Self {
        Self {
            width,
            height,
            place: Place::default(),
            layer: 1,
            style: GlassStyle::default(),
            scrollable: false,
            round_clip: false,
        }
    }

    placement_builders!();

    /// Layers above its parent. It sees what is in the layers below.
    pub fn layer(mut self, layer: u16) -> Self {
        self.layer = layer;
        self
    }

    /// Scrolls what does not fit, cut at the round corners.
    pub fn scrollable(mut self, scrollable: bool) -> Self {
        self.scrollable = scrollable;
        self
    }

    /// Cuts off what is in it at its round corners, see `Frame::round_clip`. A scrollable one does
    /// this already.
    pub fn round_clip(mut self, round: bool) -> Self {
        self.round_clip = round;
        self
    }

    pub fn style(mut self, style: GlassStyle) -> Self {
        self.style = style;
        self
    }

    pub fn build(self, ui: &mut Ui, children: impl FnOnce(&mut Ui)) -> NodeId {
        let mut frame = self.style.frame(self.width, self.height);
        frame.geometry.layer = self.layer;
        if self.scrollable {
            frame = frame.scrollable(true).round_clip(true);
        }
        if self.round_clip {
            frame = frame.round_clip(true);
        }
        // what clips inside, such as a scroll area, is cut at the round corners. What does not,
        // such as a loupe, can still leave the panel
        frame.round_clip = true;
        let id = ui.frame(frame);
        crate::colors::ringed(ui, id);
        self.place.apply(ui, id);
        ui.child_of(id, children);
        flatten(ui, id);
        id
    }
}

/// Takes the backdrop from the widgets on a surface that is glass already, which would cost a layer
/// of its own for little to see. What was given a layer above theirs, as a loupe is, keeps it.
pub(crate) fn flatten(ui: &mut Ui, surface: NodeId) {
    for child in ui.children(surface).to_vec() {
        if let Some(mut frame) = ui.frame_mut(child)
            && frame.geometry.layer <= 1
            && frame.backdrop.is_some()
        {
            frame.backdrop = None;
        }
        flatten(ui, child);
    }
}
