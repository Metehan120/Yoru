//! The scrollbar: where the thumb is for a scroll position, and the other way around.

use crate::{
    elements::Geometry,
    utils::{Area, Vec2},
};

const WIDTH: f32 = 6.0;
const MARGIN: f32 = 2.0;
const MIN_THUMB: f32 = 24.0;

impl Geometry {
    fn track_height(&self) -> f32 {
        self.size.y() - 2.0 * MARGIN
    }

    /// The scrollbar thumb, if there is one.
    pub fn thumb(&self) -> Option<Area> {
        let track = self.track_height();
        if !self.scrollable
            || !self.scroll_bar
            || track <= 0.0
            || self.content <= self.size.y() + 0.5
        {
            return None;
        }
        let height = (track * self.size.y() / self.content).clamp(MIN_THUMB.min(track), track);
        let progress = (self.scroll / self.max_scroll()).clamp(0.0, 1.0);
        let offset = Vec2::new(
            self.size.x() - WIDTH - MARGIN,
            MARGIN + progress * (track - height),
        );
        Some(Area::new(self.pos + offset, Vec2::new(WIDTH, height)))
    }

    /// The scroll position that puts the top of the thumb at `top`.
    pub(crate) fn scroll_for_thumb(&self, top: f32) -> Option<f32> {
        let travel = (self.track_height() - self.thumb()?.size.y()).max(1.0);
        let progress = ((top - self.pos.y() - MARGIN) / travel).clamp(0.0, 1.0);
        Some(progress * self.max_scroll())
    }
}
