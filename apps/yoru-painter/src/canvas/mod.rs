//! The picture as plain RGBA pixels: strokes, undo and redo. Nothing here knows about the UI.

use yoru::utils::Vec2;

pub const WIDTH: u32 = 960;
pub const HEIGHT: u32 = 600;
pub const PAPER: [u8; 3] = [255, 255, 255];
const HISTORY: usize = 30;

/// A part of the picture, in pixels.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Region {
    pub x: u32,
    pub y: u32,
    pub width: u32,
    pub height: u32,
}

impl Region {
    pub const ALL: Self = Self {
        x: 0,
        y: 0,
        width: WIDTH,
        height: HEIGHT,
    };
}

pub struct Canvas {
    pub pixels: Vec<u8>,
    undo: Vec<Vec<u8>>,
    redo: Vec<Vec<u8>>,
}

impl Canvas {
    pub fn new() -> Self {
        Self {
            pixels: [PAPER[0], PAPER[1], PAPER[2], 255].repeat((WIDTH * HEIGHT) as usize),
            undo: Vec::new(),
            redo: Vec::new(),
        }
    }

    /// Remembers the picture as it is, so what comes next can be undone.
    pub fn checkpoint(&mut self) {
        if self.undo.len() == HISTORY {
            self.undo.remove(0);
        }
        self.undo.push(self.pixels.clone());
        self.redo.clear();
    }

    /// A round stroke from `from` to `to`, the edge smoothed over a pixel. Returns what changed.
    pub fn line(&mut self, from: Vec2, to: Vec2, radius: f32, color: [u8; 3]) -> Option<Region> {
        let reach = radius + 1.0;
        let x0 = (from.x().min(to.x()) - reach).max(0.0) as u32;
        let y0 = (from.y().min(to.y()) - reach).max(0.0) as u32;
        let x1 = (from.x().max(to.x()) + reach).clamp(0.0, WIDTH as f32) as u32;
        let y1 = (from.y().max(to.y()) + reach).clamp(0.0, HEIGHT as f32) as u32;
        if x0 >= x1 || y0 >= y1 {
            return None;
        }

        let (dx, dy) = (to.x() - from.x(), to.y() - from.y());
        let length = dx * dx + dy * dy;
        for y in y0..y1 {
            for x in x0..x1 {
                // the distance from the middle of the pixel to the segment
                let (px, py) = (x as f32 + 0.5 - from.x(), y as f32 + 0.5 - from.y());
                let along = if length > 0.0 {
                    ((px * dx + py * dy) / length).clamp(0.0, 1.0)
                } else {
                    0.0
                };
                let distance = (px - dx * along).hypot(py - dy * along);
                let cover = (radius - distance + 0.5).clamp(0.0, 1.0);
                if cover == 0.0 {
                    continue;
                }
                let at = ((y * WIDTH + x) * 4) as usize;
                for (old, new) in self.pixels[at..at + 3].iter_mut().zip(color) {
                    *old = (*old as f32 + (new as f32 - *old as f32) * cover).round() as u8;
                }
            }
        }
        Some(Region {
            x: x0,
            y: y0,
            width: x1 - x0,
            height: y1 - y0,
        })
    }

    pub fn clear(&mut self) {
        self.checkpoint();
        self.pixels = Self::new().pixels;
    }

    /// False if there is nothing to undo.
    pub fn undo(&mut self) -> bool {
        let Some(previous) = self.undo.pop() else {
            return false;
        };
        self.redo
            .push(std::mem::replace(&mut self.pixels, previous));
        true
    }

    /// False if there is nothing to redo.
    pub fn redo(&mut self) -> bool {
        let Some(next) = self.redo.pop() else {
            return false;
        };
        self.undo.push(std::mem::replace(&mut self.pixels, next));
        true
    }
}

#[cfg(test)]
mod test;
