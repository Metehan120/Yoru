use crate::common::Place;
use std::time::Duration;
use yoru_core::FrameHandle;
use yoru_core::{
    NodeId, Ui,
    utils::{Color, Size},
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
    scrollable_x: bool,
    scroll_bar: bool,
    clip: bool,
    block_input: bool,
    hover: Option<Color>,
    round_clip: Option<bool>,
    drag_scroll: bool,
    drag_scroll_time: Option<Duration>,
}

impl GlassPanel {
    /// A panel of glass of this size.
    pub fn new(width: Size, height: Size) -> Self {
        Self {
            width,
            height,
            place: Place::default(),
            layer: 1,
            style: GlassStyle::default(),
            scrollable: false,
            scrollable_x: false,
            scroll_bar: true,
            clip: false,
            block_input: false,
            hover: None,
            round_clip: None,
            drag_scroll: false,
            drag_scroll_time: None,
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

    /// Scrolls sideways what does not fit.
    pub fn scrollable_x(mut self, scrollable: bool) -> Self {
        self.scrollable_x = scrollable;
        self
    }

    /// Whether one that scrolls shows where it is. It does unless told not to.
    pub fn scroll_bar(mut self, scroll_bar: bool) -> Self {
        self.scroll_bar = scroll_bar;
        self
    }

    /// Scrolls with a drag of its content too, see `Frame::drag_scroll`.
    pub fn drag_scroll(mut self, drag_scroll: bool) -> Self {
        self.drag_scroll = drag_scroll;
        self
    }

    /// How long it goes on after a drag is let go, instead of the window's
    /// `Ui::set_drag_scroll_time`.
    pub fn drag_scroll_time(mut self, time: Duration) -> Self {
        self.drag_scroll_time = Some(time);
        self
    }

    /// Cuts off children outside of it.
    pub fn clip(mut self, clip: bool) -> Self {
        self.clip = clip;
        self
    }

    /// Nothing behind it gets input.
    pub fn block_input(mut self, block: bool) -> Self {
        self.block_input = block;
        self
    }

    /// Another tint while the mouse is over it.
    pub fn hover(mut self, tint: Color) -> Self {
        self.hover = Some(tint);
        self
    }

    /// Gives a built panel another look. One built with `hover` goes back to its first look when
    /// the mouse leaves.
    pub fn set_style(ui: &mut Ui, id: FrameHandle, style: GlassStyle) {
        style.restyle(ui, id);
    }

    /// What clips inside, such as a scroll area, is cut at the round corners unless this is
    /// `false`. With `true` all that is in it is, as in `Frame::round_clip`. A scrollable one cuts
    /// either way.
    pub fn round_clip(mut self, round: bool) -> Self {
        self.round_clip = Some(round);
        self
    }

    /// What this one looks like, instead of the glass of the theme.
    pub fn style(mut self, style: GlassStyle) -> Self {
        self.style = style;
        self
    }

    /// Adds the panel to `ui`. `children` builds what is on it. The handle is its frame.
    pub fn build(self, ui: &mut Ui, children: impl FnOnce(&mut Ui)) -> FrameHandle {
        let mut frame = self.style.frame(self.width, self.height);
        frame.geometry.layer = self.layer;
        if self.scrollable {
            frame = frame.scrollable(true).round_clip(true);
        }
        if self.scrollable_x {
            frame = frame.scrollable_x(true).round_clip(true);
        }
        frame.geometry.drag_scroll_time = self.drag_scroll_time;
        if self.block_input {
            frame = frame.block_input(true);
        }
        if self.clip {
            frame = frame.clip(true);
        }
        frame = frame
            .scroll_bar(self.scroll_bar)
            .drag_scroll(self.drag_scroll);
        match self.round_clip {
            Some(true) => frame = frame.round_clip(true),
            // without `clip`, so that what does not clip, such as a loupe, can leave the panel
            None => frame.round_clip = true,
            Some(false) => {}
        }
        let id = ui.frame(frame);
        crate::colors::ringed(ui, id.into());
        self.place.apply(ui, id);
        if let Some(tint) = self.hover
            && let Some(mut frame) = id.get_mut(ui)
        {
            let style = self.style;
            frame.add_on_hover(move |ui, _| {
                if let Some(mut frame) = id.get_mut(ui) {
                    style.paint(&mut frame, tint);
                }
            });
            frame.add_on_leave(move |ui, _| {
                if let Some(mut frame) = id.get_mut(ui) {
                    style.paint(&mut frame, style.tint);
                }
            });
        }
        id.add(ui, children);
        flatten(ui, id.into());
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
