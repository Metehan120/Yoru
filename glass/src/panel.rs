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
    round_clip: Option<bool>,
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
            round_clip: None,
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

    /// What clips inside, such as a scroll area, is cut at the round corners unless this is
    /// `false`. With `true` all that is in it is, as in `Frame::round_clip`. A scrollable one cuts
    /// either way.
    pub fn round_clip(mut self, round: bool) -> Self {
        self.round_clip = Some(round);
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
        match self.round_clip {
            Some(true) => frame = frame.round_clip(true),
            // without `clip`, so that what does not clip, such as a loupe, can leave the panel
            None => frame.round_clip = true,
            Some(false) => {}
        }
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
