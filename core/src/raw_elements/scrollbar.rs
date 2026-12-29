//! The scrollbar: where the thumb is for a scroll position, and the other way around.

use crate::{
    raw_elements::{Geometry, layout::Axis},
    utils::{Area, Corners},
};

const WIDTH: f32 = 6.0;
const MARGIN: f32 = 2.0;
const MIN_THUMB: f32 = 24.0;

impl Geometry {
    fn has_bar(&self, axis: Axis) -> bool {
        let (on, _) = axis.split(self.scrollable_x, self.scrollable);
        on && self.scroll_bar && axis.main(self.content) > axis.main(self.size) + 0.5
    }

    /// How far from the start of the side a thumb moves, and the length it moves in. It stays out
    /// of a round clip's corners and border, and stops short of the other bar's corner.
    fn track(&self, axis: Axis) -> (f32, f32) {
        let Corners {
            top_right,
            bottom_right,
            bottom_left,
            ..
        } = self.round;
        let (other, first) = match axis {
            Axis::Horizontal => (Axis::Vertical, bottom_left),
            Axis::Vertical => (Axis::Horizontal, top_right),
        };
        // where the round end of a thumb is a pixel away from the curve
        let inset = |radius: f32| {
            let radius = radius.min(self.size.min_element() / 2.0 - self.border);
            self.border + (radius - WIDTH / 2.0 - (2.0 * radius - 9.0).max(0.0).sqrt()).max(MARGIN)
        };
        let corner = if self.has_bar(other) {
            WIDTH + MARGIN
        } else {
            0.0
        };
        let start = inset(first);
        let end = inset(bottom_right).max(self.border + MARGIN + corner);
        (start, axis.main(self.size) - start - end)
    }

    /// The scrollbar thumb for scrolling along `axis`, if there is one.
    pub fn thumb(&self, axis: Axis) -> Option<Area> {
        let (start, track) = self.track(axis);
        if !self.has_bar(axis) || track <= 0.0 {
            return None;
        }
        let size = axis.main(self.size);
        let length = (track * size / axis.main(self.content)).clamp(MIN_THUMB.min(track), track);
        let progress = (axis.main(self.scroll) / axis.main(self.max_scroll())).clamp(0.0, 1.0);
        let across = match axis {
            Axis::Horizontal => self.size.y(),
            Axis::Vertical => self.size.x(),
        };
        let offset = axis.join(
            start + progress * (track - length),
            across - self.border - WIDTH - MARGIN,
        );
        Some(Area::new(self.pos + offset, axis.join(length, WIDTH)))
    }

    /// The scroll position along `axis` that puts the start of its thumb at `at`.
    pub fn scroll_for_thumb(&self, axis: Axis, at: f32) -> Option<f32> {
        let length = axis.main(self.thumb(axis)?.size);
        let (start, track) = self.track(axis);
        let travel = (track - length).max(1.0);
        let progress = ((at - axis.main(self.pos) - start) / travel).clamp(0.0, 1.0);
        Some(progress * axis.main(self.max_scroll()))
    }
}
