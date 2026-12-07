//! The scrollbar: where the thumb is for a scroll position, and the other way around.

use crate::{
    raw_elements::{Geometry, layout::Axis},
    utils::Area,
};

const WIDTH: f32 = 6.0;
const MARGIN: f32 = 2.0;
const MIN_THUMB: f32 = 24.0;

impl Geometry {
    fn has_bar(&self, axis: Axis) -> bool {
        let (on, _) = axis.split(self.scrollable_x, self.scrollable);
        on && self.scroll_bar && axis.main(self.content) > axis.main(self.size) + 0.5
    }

    /// The length a thumb moves in. It stops short of the other bar's corner.
    fn track(&self, axis: Axis) -> f32 {
        let other = match axis {
            Axis::Horizontal => Axis::Vertical,
            Axis::Vertical => Axis::Horizontal,
        };
        let corner = if self.has_bar(other) {
            WIDTH + MARGIN
        } else {
            0.0
        };
        axis.main(self.size) - 2.0 * MARGIN - corner
    }

    /// The scrollbar thumb for scrolling along `axis`, if there is one.
    pub fn thumb(&self, axis: Axis) -> Option<Area> {
        let track = self.track(axis);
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
            MARGIN + progress * (track - length),
            across - WIDTH - MARGIN,
        );
        Some(Area::new(self.pos + offset, axis.join(length, WIDTH)))
    }

    /// The scroll position along `axis` that puts the start of its thumb at `start`.
    pub(crate) fn scroll_for_thumb(&self, axis: Axis, start: f32) -> Option<f32> {
        let length = axis.main(self.thumb(axis)?.size);
        let travel = (self.track(axis) - length).max(1.0);
        let progress = ((start - axis.main(self.pos) - MARGIN) / travel).clamp(0.0, 1.0);
        Some(progress * axis.main(self.max_scroll()))
    }
}
