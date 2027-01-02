//! The touchpad: scrolling that goes on after the fingers are lifted, pinches, and raw gestures.
//! A smooth wheel and a drag of the content glide the same way, and the middle button scrolls.

use std::{
    collections::VecDeque,
    time::{Duration, Instant},
};

use winit::event::TouchPhase;

use crate::{
    raw_elements::{
        ElementKind, Geometry, NodeId, Pinch, TouchpadEvent, TouchpadKind, events::Interest,
    },
    renderer::render_tree::RenderTree,
    utils::Vec2,
};

/// The speed is measured over the last part of a scroll.
const MEASURED: Duration = Duration::from_millis(100);
/// Moves that arrive in one batch look faster than they were, so no time is taken as shorter.
const SHORTEST: Duration = Duration::from_millis(20);
/// Fingers that were still for this long before they were lifted do not start a glide.
const STILL: Duration = Duration::from_millis(50);
/// Seconds until a glide has slowed to about a third. It goes this many seconds of its first
/// speed far.
const SLOWDOWN: f32 = 0.325;
/// How long a glide after a drag mostly takes, unless the app set another time.
pub const COAST: Duration = Duration::from_millis(975);
/// In pixels a second. A glide starts at no more than the fastest, and ends at the slowest.
const FASTEST: f32 = 8000.0;
const SLOWEST: f32 = 30.0;
/// Seconds until what is left of a smooth wheel notch is about a third of it, unless the app set
/// another time.
pub const NOTCH: f32 = 0.06;

/// Pixels around where an autoscroll started in which it stands still.
const DEAD_ZONE: f32 = 10.0;
/// Pixels a second an autoscroll gains for every pixel further out.
const PULL: f32 = 10.0;

pub struct Touchpad {
    /// The latest moves of the scroll under way.
    moves: VecDeque<(Instant, Vec2)>,
    glide: Option<Glide>,
    auto: Option<Autoscroll>,
    /// How far the pinch under way has zoomed.
    pinched: f32,
    /// The `on_touchpad` node the gesture under way started on, which gets the rest of it.
    captured: Option<NodeId>,
}

impl Default for Touchpad {
    fn default() -> Self {
        Self {
            moves: VecDeque::new(),
            glide: None,
            auto: None,
            pinched: 1.0,
            captured: None,
        }
    }
}

struct Glide {
    /// What was under the fingers, so that nothing that comes under the pointer takes over.
    targets: Vec<(NodeId, bool)>,
    shifted: bool,
    /// Pixels a second.
    speed: Vec2,
    last: Instant,
    /// The `SLOWDOWN` or `NOTCH` of this one.
    slowdown: f32,
    /// Of a wheel, which has to arrive all the way, and not of fingers.
    wheel: bool,
}

/// Scrolling with the middle button, faster the further the pointer is from `origin`.
struct Autoscroll {
    targets: Vec<(NodeId, bool)>,
    origin: Vec2,
    /// Pixels a second. Zero while there is nothing to do, so that no frames are drawn for it.
    speed: Vec2,
    last: Instant,
}

impl Autoscroll {
    fn speed_at(&self, cursor: Vec2) -> Vec2 {
        let away = cursor - self.origin;
        let pull = |v: f32| ((v.abs() - DEAD_ZONE).max(0.0) * PULL).min(FASTEST) * v.signum();
        Vec2::new(pull(away.x()), pull(away.y()))
    }
}

impl Touchpad {
    pub fn gliding(&self) -> bool {
        self.glide.is_some() || self.auto.as_ref().is_some_and(|a| a.speed != Vec2::ZERO)
    }

    /// Whether it goes on by itself after fingers or a drag.
    pub fn coasting(&self) -> bool {
        self.glide.as_ref().is_some_and(|glide| !glide.wheel)
    }

    pub fn autoscrolling(&self) -> bool {
        self.auto.is_some()
    }

    pub fn end_autoscroll(&mut self) {
        self.auto = None;
    }

    /// The middle button came up. Away from where it went down that is the end, and otherwise the
    /// autoscroll goes on until the next press.
    pub fn release_autoscroll(&mut self, cursor: Vec2) {
        self.auto
            .take_if(|auto| auto.speed_at(cursor) != Vec2::ZERO);
    }

    pub fn steer(&mut self, cursor: Vec2, now: Instant) {
        if let Some(auto) = &mut self.auto {
            if auto.speed == Vec2::ZERO {
                auto.last = now;
            }
            auto.speed = auto.speed_at(cursor);
        }
    }

    pub fn stop(&mut self) {
        self.moves.clear();
        self.glide = None;
        self.auto = None;
    }

    /// Keeps a move, to know how fast it was in the end.
    pub fn track(&mut self, by: Vec2, now: Instant) {
        self.moves.push_back((now, by));
        while let Some(&(at, _)) = self.moves.front()
            && now.saturating_duration_since(at) > MEASURED
        {
            self.moves.pop_front();
        }
    }

    /// Glides on as fast as the moves were. With `shift` a vertical glide goes sideways.
    pub fn let_go(
        &mut self,
        targets: Vec<(NodeId, bool)>,
        shift: bool,
        slowdown: f32,
        now: Instant,
    ) {
        if let Some(speed) = self.take_speed(now).filter(|_| slowdown > 0.0) {
            self.glide = Some(Glide {
                targets,
                shifted: shift && speed.x() == 0.0,
                speed,
                last: now,
                slowdown,
                wheel: false,
            });
        }
    }

    /// How fast the fingers were when they were lifted, and forgets their moves.
    fn take_speed(&mut self, now: Instant) -> Option<Vec2> {
        let moves = std::mem::take(&mut self.moves);
        let (&(first, _), &(last, _)) = (moves.front()?, moves.back()?);
        if now.saturating_duration_since(last) > STILL {
            return None;
        }
        // the first move happened before the time that is measured
        let moved = moves.iter().skip(1).fold(Vec2::ZERO, |sum, m| sum + m.1);
        let speed = moved * (1.0 / (last - first).max(SHORTEST).as_secs_f32());
        let length = length(speed);
        (length > SLOWEST).then(|| speed * (FASTEST / length).min(1.0))
    }
}

fn length(v: Vec2) -> f32 {
    v.x().hypot(v.y())
}

impl RenderTree {
    /// Follows a scroll made with fingers, which `scroll` has already done, to glide on from it.
    pub fn finger_scroll(&mut self, phase: TouchPhase, cursor: Vec2, wheel: Vec2, now: Instant) {
        let touchpad = &mut self.input.touchpad;
        match phase {
            TouchPhase::Started | TouchPhase::Moved => {
                touchpad.glide = None;
                touchpad.auto = None;
                if phase == TouchPhase::Started {
                    touchpad.moves.clear();
                }
                touchpad.track(wheel, now);
            }
            // each axis can end on its own, and the second must not stop the glide of the first
            TouchPhase::Ended => {
                // nothing was scrolled since, so the other axis may be gliding
                if !touchpad.moves.is_empty() {
                    let (targets, shift) = (
                        self.scroll_targets(cursor),
                        self.input.modifiers.shift_key(),
                    );
                    self.input.touchpad.let_go(targets, shift, SLOWDOWN, now);
                }
            }
            TouchPhase::Cancelled => touchpad.stop(),
        }
    }

    pub(super) fn start_autoscroll(&mut self, cursor: Vec2) {
        if !self.input.autoscroll {
            return;
        }
        let targets = self.scrollers(cursor, Interest::Mouse, Geometry::overflows);
        if !targets.is_empty() {
            self.input.touchpad.auto = Some(Autoscroll {
                targets,
                origin: cursor,
                speed: Vec2::ZERO,
                last: self.clock.now(),
            });
        }
    }

    fn autoscroll(&mut self, mut auto: Autoscroll, now: Instant) -> bool {
        let passed = now.saturating_duration_since(auto.last).as_secs_f32();
        let step = auto.speed * passed;
        auto.last = now;
        let scrolled = self.scroll_through(&auto.targets, step, false);
        // at the end, until the pointer moves again
        if !scrolled && step != Vec2::ZERO {
            auto.speed = Vec2::ZERO;
        }
        if self.nodes.contains(auto.targets[0].0) {
            self.input.touchpad.auto = Some(auto);
        }
        scrolled
    }

    /// Moves a glide on to `now`. It ends once it is slow, or nothing scrolls any further.
    pub fn glide(&mut self, now: Instant) -> bool {
        if let Some(auto) = self.input.touchpad.auto.take() {
            return self.autoscroll(auto, now);
        }
        let Some(mut glide) = self.input.touchpad.glide.take() else {
            return false;
        };
        let passed = now.saturating_duration_since(glide.last).as_secs_f32();
        // exact for any time between frames, so the distance does not depend on the display
        let slowdown = glide.slowdown;
        let slowest = if glide.wheel { 0.0 } else { SLOWEST };
        let kept = (-passed / slowdown).exp();
        let mut step = glide.speed * (slowdown * (1.0 - kept));
        glide.speed *= kept;
        glide.last = now;
        // the last half pixel is not worth a frame of its own
        if glide.wheel && length(glide.speed) * slowdown < 0.5 {
            step = step + glide.speed * slowdown;
            glide.speed = Vec2::ZERO;
        }

        let scrolled = self.scroll_through(&glide.targets, step, glide.shifted);
        if (scrolled || step == Vec2::ZERO) && length(glide.speed) > slowest {
            self.input.touchpad.glide = Some(glide);
        }
        scrolled
    }

    /// Scrolls by a wheel notch over the frames to come, see `Ui::set_smooth_scrolling`.
    /// Returns whether a frame is needed.
    pub fn smooth_scroll(&mut self, cursor: Vec2, wheel: Vec2, now: Instant) -> bool {
        self.input.touchpad.auto = None;
        let targets = self.scroll_targets(cursor);
        // a handler counts the wheel in steps of its own, such as a month for each
        if targets.iter().any(|&(_, handles)| handles) {
            self.input.touchpad.stop();
            return self.scroll_through(&targets, wheel, self.shifted(wheel));
        }
        if targets.is_empty() {
            return false;
        }
        let shifted = self.shifted(wheel);
        let mut speed = wheel * (1.0 / self.input.notch);
        let mut last = now;
        // what is left of the notches before goes with this one, unless it turns back
        if let Some(old) = self.input.touchpad.glide.take()
            && old.wheel
            && old.targets == targets
            && old.shifted == shifted
            && old.speed.x() * speed.x() + old.speed.y() * speed.y() > 0.0
        {
            speed = speed + old.speed;
            last = old.last;
        }
        self.input.touchpad.glide = Some(Glide {
            targets,
            shifted,
            speed,
            last,
            slowdown: self.input.notch,
            wheel: true,
        });
        true
    }

    /// Raw input for `on_touchpad`.
    pub fn touchpad(&mut self, kind: TouchpadKind, phase: TouchPhase, cursor: Vec2) -> bool {
        // a double tap is a gesture of its own
        if phase == TouchPhase::Started || kind == TouchpadKind::DoubleTap {
            self.input.touchpad.captured = self.top(cursor, Interest::Touchpad);
        }
        let Some(id) = self.input.touchpad.captured else {
            return false;
        };
        let Some(pointer) = self.pointer(id, cursor) else {
            return false;
        };
        let event = TouchpadEvent {
            kind,
            phase,
            cursor: pointer.cursor,
            local: pointer.local,
            size: pointer.size,
        };
        self.invoke(id, |h| &mut h.touchpad, |ui, f| f(ui, id, &event))
            .is_some()
    }

    pub fn start_pinch(&mut self, cursor: Vec2) -> bool {
        self.input.touchpad.stop();
        self.input.touchpad.pinched = 1.0;
        let kind = TouchpadKind::Pinch { scale: 1.0 };
        self.touchpad(kind, TouchPhase::Started, cursor)
    }

    /// The system gives how much was added to the zoom since the pinch started, handlers get the
    /// factor since the last event.
    pub fn move_pinch(&mut self, added: f32, cursor: Vec2) -> bool {
        // winit says it can be NaN
        if !added.is_finite() {
            return false;
        }
        let before = self.input.touchpad.pinched;
        let pinched = (before + added).max(0.01);
        self.input.touchpad.pinched = pinched;
        let scale = pinched / before;
        let raw = self.touchpad(TouchpadKind::Pinch { scale }, TouchPhase::Moved, cursor);
        self.pinch(scale, cursor) || raw
    }

    /// Topmost first, until an `on_pinch` returns true.
    fn pinch(&mut self, scale: f32, cursor: Vec2) -> bool {
        let targets: Vec<NodeId> = self
            .reachable(cursor)
            .filter(|(_, element)| element.listens(Interest::Pinch))
            .map(|(target, _)| target.id)
            .collect();
        targets.into_iter().any(|id| {
            let Some(pointer) = self.pointer(id, cursor) else {
                return false;
            };
            let pinch = Pinch {
                scale,
                cursor: pointer.cursor,
                local: pointer.local,
                size: pointer.size,
            };
            self.invoke(id, |h| &mut h.pinch, |ui, f| f(ui, id, &pinch)) == Some(true)
        })
    }
}
