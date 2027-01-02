//! A spinner that stretches and catches up with itself as it turns.

use std::{cell::Cell, f32::consts::PI, rc::Rc, time::Duration};
use yoru::widgets::{Circle, Ring, Widget};
use yoru_core::FrameHandle;
use yoru_core::{
    Ui,
    utils::{Color, Ease, Vec2},
};

use crate::{GlassStyle, colors};

/// One stretch and catch up.
const CYCLE: Duration = Duration::from_millis(1300);
/// The shortest and the longest the arc gets, in degrees.
const SHORT: f32 = 24.0;
const LONG: f32 = 270.0;

/// Where the arc starts and how much of the ring it covers, in degrees, `t` of the way through a
/// cycle that started at `from`. The head runs ahead in the first half and the tail follows in the
/// second, so a cycle ends as short as it began, `LONG - SHORT` further on than the turn.
pub(crate) fn arc(from: f32, t: f32) -> (f32, f32) {
    let ease = |t: f32| (1.0 - (PI * t.clamp(0.0, 1.0)).cos()) / 2.0;
    let head = ease(2.0 * t);
    let tail = ease(2.0 * t - 1.0);
    let stretch = LONG - SHORT;
    let start = from + 360.0 * t + stretch * tail;
    (start, SHORT + stretch * (head - tail))
}

/// The arc and the track.
fn spinner_colors(style: Option<GlassStyle>) -> (Color, Color) {
    let color = style
        .and_then(|style| style.accent)
        .unwrap_or_else(|| colors::accent(Widget::Spinner));
    let track = style
        .and_then(|style| style.track)
        .unwrap_or_else(|| colors::highlight(Widget::Spinner, 28));
    (color, track)
}

/// For work that takes an unknown time. Frames are drawn as long as it turns, and it stops by
/// itself when it or a parent is hidden.
///
/// ```
/// # use yoru_glass::GlassSpinner;
/// # fn demo(ui: &mut yoru_core::Ui) {
/// let loading = GlassSpinner::new(32.0).build(ui);
/// // when the work is done
/// ui.remove_element(loading);
/// # }
/// ```
pub struct GlassSpinner {
    diameter: f32,
    at: Vec2,
    visible: bool,
    style: Option<GlassStyle>,
}

impl GlassSpinner {
    /// Gives a built spinner other colors.
    pub fn set_style(ui: &mut Ui, spinner: FrameHandle, style: GlassStyle) {
        let (color, track) = spinner_colors(Some(style));
        if let Some(mut frame) = spinner.get_mut(ui) {
            frame.style.color = track;
        }
        // the arc and its two ends
        for part in ui.children(spinner.id).to_vec() {
            if let Some(mut frame) = ui.frame_mut(part) {
                frame.style.color = color;
            }
        }
    }

    /// A ring this wide that turns.
    pub fn new(diameter: f32) -> Self {
        Self {
            diameter,
            at: Vec2::ZERO,
            visible: true,
            style: None,
        }
    }

    /// Its colors: the arc is the `accent`, and what it runs in the `track`.
    pub fn style(mut self, style: GlassStyle) -> Self {
        self.style = Some(style);
        self
    }

    /// Where it is, from its parent's top left corner.
    pub fn at(mut self, offset: impl Into<Vec2>) -> Self {
        self.at = offset.into();
        self
    }

    /// Whether it is shown, which it is unless set.
    pub fn visible(mut self, visible: bool) -> Self {
        self.visible = visible;
        self
    }

    /// Adds the spinner to `ui`. The handle is its frame.
    pub fn build(self, ui: &mut Ui) -> FrameHandle {
        let diameter = self.diameter;
        let thickness = (diameter / 9.0).max(2.5);
        let style = self.style;
        let (color, track) = spinner_colors(style);
        // the track it runs in
        let root = Ring::new(diameter, thickness, track)
            .at(self.at)
            .visible(self.visible)
            .build(ui);

        let mut parts = None;
        root.add(ui, |ui| {
            let ring = Ring::new(diameter, thickness, color)
                .sweep(0.0, SHORT)
                .build(ui);
            // round ends, one at each end of the arc
            let ends = [0, 1].map(|_| Circle::new(thickness, color).build(ui));
            parts = Some((ring, ends));
        });
        let Some((ring, ends)) = parts else {
            return root;
        };

        let place = move |ui: &mut Ui, start: f32, sweep: f32| {
            Ring::set_sweep(ui, ring, start, sweep);
            let radius = (diameter - thickness) / 2.0;
            for (end, degrees) in ends.into_iter().zip([start, start + sweep]) {
                // degrees go clockwise from the top
                let (sin, cos) = degrees.to_radians().sin_cos();
                if let Some(mut end) = end.get_mut(ui) {
                    end.geometry.offset = Vec2::splat(radius) + Vec2::new(sin, -cos) * radius;
                }
            }
        };
        place(ui, 0.0, SHORT);

        // an update runs after the animations of the same frame, so the next cycle follows at
        // once, and showing it draws a frame, which starts it again
        let turning = Rc::new(Cell::new(false));
        let from = Rc::new(Cell::new(0.0));
        root.on_update(ui, move |ui, id| {
            if turning.get() || !id.is_shown(ui) {
                return;
            }
            turning.set(true);
            let (turning, from) = (turning.clone(), from.clone());
            id.animate(ui, CYCLE, Ease::Linear, move |ui, _, t| {
                let (start, sweep) = arc(from.get(), t);
                place(ui, start, sweep);
                if t >= 1.0 {
                    from.set((from.get() + 360.0 + LONG - SHORT) % 360.0);
                    turning.set(false);
                }
            });
        });
        root
    }
}
