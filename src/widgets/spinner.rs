use std::{cell::Cell, rc::Rc, time::Duration};

use crate::widgets::Ring;
use crate::widgets::theme::Widget;
use crate::{
    FrameHandle, NodeId, Ui,
    utils::{Color, Ease, Vec2},
};

/// How much of the ring is drawn, in degrees.
const SWEEP: f32 = 270.0;

/// Colors and speed of a `Spinner`.
#[derive(Clone, Copy)]
pub struct SpinnerStyle {
    pub color: Color,
    pub thickness: f32,
    /// The time of one turn.
    pub turn: Duration,
}

impl Default for SpinnerStyle {
    fn default() -> Self {
        Self {
            color: Widget::Spinner.accent(),
            thickness: 3.0,
            turn: Duration::from_millis(900),
        }
    }
}

/// Changes a built `Spinner`.
#[derive(Clone)]
pub struct SpinnerHandle {
    pub root: FrameHandle,
    turn: Rc<Cell<Duration>>,
}

handle_methods!(SpinnerHandle);

impl SpinnerHandle {
    /// A new time of a turn is taken from the next one on.
    pub fn set_style(&self, ui: &mut Ui, style: SpinnerStyle) {
        self.turn.set(style.turn);
        Ring::set_look(ui, self.root, style.thickness, style.color);
    }
}

/// A turning ring, for work that takes an unknown time. See `ProgressBar` for work that can tell
/// how far it is.
///
/// Frames are drawn as long as it turns. It stops by itself, at the end of a turn, when it or a
/// parent is hidden, and goes on once it is shown again.
///
/// ```
/// # use yoru::widgets::Spinner;
/// # fn demo(ui: &mut yoru::Ui) {
/// let loading = Spinner::new(24.0).build(ui);
/// // when the work is done
/// ui.remove_element(loading);
/// # }
/// ```
pub struct Spinner {
    diameter: f32,
    at: Vec2,
    visible: bool,
    style: SpinnerStyle,
}

impl Spinner {
    pub fn new(diameter: f32) -> Self {
        Self {
            diameter,
            at: Vec2::ZERO,
            visible: true,
            style: SpinnerStyle::default(),
        }
    }

    pub fn at(mut self, offset: impl Into<Vec2>) -> Self {
        self.at = offset.into();
        self
    }

    pub fn visible(mut self, visible: bool) -> Self {
        self.visible = visible;
        self
    }

    pub fn style(mut self, style: SpinnerStyle) -> Self {
        self.style = style;
        self
    }

    /// Hides or shows a built one.
    pub fn set_visible(ui: &mut Ui, id: impl Into<NodeId>, visible: bool) {
        let id = id.into();
        if let Some(mut f) = ui.frame_mut(id) {
            f.visible = visible;
        }
    }

    pub fn build(self, ui: &mut Ui) -> SpinnerHandle {
        let SpinnerStyle {
            color,
            thickness,
            turn,
        } = self.style;
        let root = Ring::new(self.diameter, thickness, color)
            .sweep(0.0, SWEEP)
            .at(self.at)
            .visible(self.visible)
            .build(ui);

        // an update runs after the animations of the same frame, so the next turn follows at once,
        // and showing it draws a frame, which starts it again
        let turning = Rc::new(Cell::new(false));
        let time = Rc::new(Cell::new(turn));
        let wanted = time.clone();
        root.on_update(ui, move |ui, id| {
            if turning.get() || !id.is_shown(ui) {
                return;
            }
            turning.set(true);
            let turning = turning.clone();
            id.animate(ui, wanted.get(), Ease::Linear, move |ui, id, t| {
                Ring::set_sweep(ui, id, 360.0 * t, SWEEP);
                turning.set(t < 1.0);
            });
        });
        SpinnerHandle { root, turn: time }
    }
}
