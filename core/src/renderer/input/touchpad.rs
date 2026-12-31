//! The touchpad: scrolling that goes on after the fingers are lifted, pinches, and raw gestures.
//! A smooth wheel glides the same way.

use std::{
    collections::VecDeque,
    time::{Duration, Instant},
};

use winit::event::TouchPhase;

use crate::{
    raw_elements::{ElementKind, NodeId, Pinch, TouchpadEvent, TouchpadKind, events::Interest},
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
/// In pixels a second. A glide starts at no more than the fastest, and ends at the slowest.
const FASTEST: f32 = 8000.0;
const SLOWEST: f32 = 30.0;
/// Seconds until what is left of a smooth wheel notch is about a third of it, unless the app set
/// another time.
pub const NOTCH: f32 = 0.06;

pub struct Touchpad {
    /// The latest moves of the scroll under way.
    moves: VecDeque<(Instant, Vec2)>,
    glide: Option<Glide>,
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
    /// Of a wheel, which has to arrive all the way, and not of fingers.
    wheel: bool,
}

impl Touchpad {
    pub fn gliding(&self) -> bool {
        self.glide.is_some()
    }

    pub fn stop(&mut self) {
        self.moves.clear();
        self.glide = None;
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
                if phase == TouchPhase::Started {
                    touchpad.moves.clear();
                }
                touchpad.moves.push_back((now, wheel));
                while let Some(&(at, _)) = touchpad.moves.front()
                    && now.saturating_duration_since(at) > MEASURED
                {
                    touchpad.moves.pop_front();
                }
            }
            // each axis can end on its own, and the second must not stop the glide of the first
            TouchPhase::Ended => {
                if let Some(speed) = touchpad.take_speed(now) {
                    self.input.touchpad.glide = Some(Glide {
                        targets: self.scroll_targets(cursor),
                        shifted: self.shifted(speed),
                        speed,
                        last: now,
                        wheel: false,
                    });
                }
            }
            TouchPhase::Cancelled => touchpad.stop(),
        }
    }

    /// Moves a glide on to `now`. It ends once it is slow, or nothing scrolls any further.
    pub fn glide(&mut self, now: Instant) -> bool {
        let Some(mut glide) = self.input.touchpad.glide.take() else {
            return false;
        };
        let passed = now.saturating_duration_since(glide.last).as_secs_f32();
        // exact for any time between frames, so the distance does not depend on the display
        let (slowdown, slowest) = if glide.wheel {
            (self.input.notch, 0.0)
        } else {
            (SLOWDOWN, SLOWEST)
        };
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

    /// Scrolls by a wheel notch over the frames to come, see `Ui::enable_smooth_scrolling`.
    /// Returns whether a frame is needed.
    pub fn smooth_scroll(&mut self, cursor: Vec2, wheel: Vec2, now: Instant) -> bool {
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
