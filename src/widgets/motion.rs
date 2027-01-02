//! The animations of the widgets. State is set at once and an animation plays up to it, so what
//! reads a widget sees where it is going. Of two on the same thing the later one wins, as it runs
//! after the other in each frame.

use std::{
    sync::atomic::{AtomicBool, Ordering},
    time::Duration,
};

use crate::{
    FrameHandle, NodeId, Ui,
    raw_elements::frame::Frame,
    utils::{Color, Ease, Size, Vec2},
};

/// A change of color, unless the widget was given its own time.
const FADE: Duration = Duration::from_millis(120);
/// Something that appears or moves, likewise.
pub(crate) const POP: Duration = Duration::from_millis(160);

static ON: AtomicBool = AtomicBool::new(true);

pub(crate) fn set_global(on: bool) {
    ON.store(on, Ordering::Relaxed);
}

/// Shared with `yoru-glass`, not API.
///
/// What one widget was told about its animations: nothing, to follow the global switch, or its own
/// time, with `None` for no animations.
#[derive(Clone, Copy, Default)]
pub struct Motion(Option<Option<Duration>>);

impl Motion {
    pub fn new(own: Option<Duration>) -> Self {
        Self(Some(own))
    }

    /// How long an animation takes that takes `usual` by default, if there is to be one.
    pub fn time(self, usual: Duration) -> Option<Duration> {
        match self.0 {
            Some(own) => own,
            None => ON.load(Ordering::Relaxed).then_some(usual),
        }
    }

    /// Makes a frame fade between two colors as the mouse comes over it and leaves.
    pub fn hover(self, frame: &mut Frame, id: FrameHandle, rest: Color, over: Color) {
        frame.set_on_hover(move |ui, _| self.fade(ui, id, over));
        frame.set_on_leave(move |ui, _| self.fade(ui, id, rest));
    }

    /// `hover` for the color of the border too: `rest` and `over` are the frame's and its border's.
    pub fn hover_border(
        self,
        frame: &mut Frame,
        id: FrameHandle,
        rest: [Color; 2],
        over: [Color; 2],
    ) {
        let fade = move |ui: &mut Ui, [color, border]: [Color; 2]| {
            self.fade(ui, id, color);
            self.fade_border(ui, id, border);
        };
        frame.set_on_hover(move |ui, _| fade(ui, over));
        frame.set_on_leave(move |ui, _| fade(ui, rest));
    }

    fn fade_border(self, ui: &mut Ui, id: FrameHandle, to: Color) {
        let Some(from) = id.get_mut(ui).map(|f| f.style.border_color) else {
            return;
        };
        let time = self.time(FADE).unwrap_or_default();
        id.animate(ui, time, Ease::Out, move |ui, id, t| {
            let color = ui.mix(from, to, t);
            if let Some(style) = id.get_style(ui) {
                style.border_color = color;
            }
        });
    }

    /// Fades a frame from the color it has to `to`.
    pub fn fade(self, ui: &mut Ui, id: FrameHandle, to: Color) {
        let Some(from) = id.get_mut(ui).map(|f| f.style.color) else {
            return;
        };
        if self.time(FADE).is_some() {
            self.fade_from(ui, id, from, to);
        } else if let Some(style) = id.get_style(ui) {
            style.color = to;
        }
    }

    /// Fades a frame that already has the color `to`, starting at `from`.
    pub fn fade_from(self, ui: &mut Ui, id: FrameHandle, from: Color, to: Color) {
        let Some(time) = self.time(FADE) else {
            return;
        };
        id.animate(ui, time, Ease::Out, move |ui, id, t| {
            let color = ui.mix(from, to, t);
            if let Some(style) = id.get_style(ui) {
                style.color = color;
            }
        });
    }

    /// Moves a frame or a stack to `to`, starting `by` away from it.
    pub fn slide(self, ui: &mut Ui, id: impl Into<NodeId>, to: Vec2, by: Vec2) {
        let Some(time) = self.time(POP) else {
            return;
        };
        ui.animate(id, time, Ease::Out, move |ui, id, t| {
            let offset = to + by * (1.0 - t);
            if let Some(mut frame) = ui.frame_mut(id) {
                frame.geometry.offset = offset;
            } else if let Some(mut stack) = ui.stack_mut(id) {
                stack.geometry.offset = offset;
            }
        });
    }

    /// Grows a mark from its middle to the size it has.
    pub fn grow(self, ui: &mut Ui, id: FrameHandle, at: Vec2, size: f32) {
        let Some(time) = self.time(POP) else {
            return;
        };
        id.animate(ui, time, Ease::Back, move |ui, id, t| {
            if let Some(geometry) = id.get_geometry(ui) {
                let now = size * t;
                geometry.width = Size::Px(now);
                geometry.height = Size::Px(now);
                geometry.offset = at + Vec2::splat((size - now) / 2.0);
            }
        });
    }
}
