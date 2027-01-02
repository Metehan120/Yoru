use crate::{
    FrameHandle, Ui,
    raw_elements::{NodeId, frame::Frame},
    utils::{Color, Direction, Shape, Size},
};

/// A box without children. `shape` can turn it into any `Shape`.
///
/// ```
/// # use yoru::{widgets::Rect, utils::{Color, Size, Vec2}};
/// # fn demo(ui: &mut yoru::Ui) {
/// Rect::new(Size::Px(200.0), Size::Px(120.0), Color::hex(0xFFB454))
///     .radius(12)
///     .gradient(Color::hex(0x3E63DD), 90.0)
///     .shadow(Vec2::new(0.0, 4.0), 16.0, Color::rgba(0, 0, 0, 120))
///     .build(ui);
/// # }
/// ```
pub struct Rect {
    frame: Frame,
}

impl Rect {
    pub fn new(width: Size, height: Size, color: Color) -> Self {
        Self {
            frame: Frame::new(width, height, color),
        }
    }

    frame_methods!();
    rounded_methods!();

    pub fn shape(mut self, shape: Shape) -> Self {
        self.frame = self.frame.shape(shape);
        self
    }

    pub fn build(self, ui: &mut Ui) -> FrameHandle {
        ui.frame(self.frame)
    }
}

/// A filled circle.
pub struct Circle {
    frame: Frame,
}

impl Circle {
    pub fn new(diameter: f32, color: Color) -> Self {
        Self {
            frame: Frame::new(Size::Px(diameter), Size::Px(diameter), color).circle(),
        }
    }

    frame_methods!();

    pub fn build(self, ui: &mut Ui) -> FrameHandle {
        ui.frame(self.frame)
    }
}

/// A triangle pointing one way.
pub struct Triangle {
    frame: Frame,
}

impl Triangle {
    pub fn new(width: Size, height: Size, direction: Direction, color: Color) -> Self {
        Self {
            frame: Frame::new(width, height, color).triangle(direction),
        }
    }

    frame_methods!();

    pub fn build(self, ui: &mut Ui) -> FrameHandle {
        ui.frame(self.frame)
    }
}

/// An ellipse filling its box.
pub struct Ellipse {
    frame: Frame,
}

impl Ellipse {
    pub fn new(width: Size, height: Size, color: Color) -> Self {
        Self {
            frame: Frame::new(width, height, color).shape(Shape::Ellipse),
        }
    }

    frame_methods!();

    pub fn build(self, ui: &mut Ui) -> FrameHandle {
        ui.frame(self.frame)
    }
}

/// A regular polygon with a corner at the top.
pub struct Polygon {
    frame: Frame,
}

impl Polygon {
    pub fn new(diameter: f32, sides: u32, color: Color) -> Self {
        Self {
            frame: Frame::new(Size::Px(diameter), Size::Px(diameter), color)
                .shape(Shape::Polygon(sides)),
        }
    }

    frame_methods!();

    pub fn build(self, ui: &mut Ui) -> FrameHandle {
        ui.frame(self.frame)
    }
}

/// A star with a point at the top.
///
/// ```
/// # use yoru::{widgets::Star, utils::Color};
/// # fn demo(ui: &mut yoru::Ui) {
/// Star::new(48.0, 5, Color::hex(0xFFD43B)).inner(0.45).build(ui);
/// # }
/// ```
pub struct Star {
    frame: Frame,
}

impl Star {
    pub fn new(diameter: f32, points: u32, color: Color) -> Self {
        Self {
            frame: Frame::new(Size::Px(diameter), Size::Px(diameter), color)
                .shape(Shape::Star { points, inner: 0.5 }),
        }
    }

    /// How far in the corners between the points are, from 0 to 1 of the radius. 0.5 by default.
    pub fn inner(mut self, ratio: f32) -> Self {
        if let Shape::Star { inner, .. } = &mut self.frame.style.shape {
            *inner = ratio;
        }
        self
    }

    frame_methods!();

    pub fn build(self, ui: &mut Ui) -> FrameHandle {
        ui.frame(self.frame)
    }
}

/// A ring, or part of one.
///
/// ```
/// # use yoru::{widgets::Ring, utils::Color};
/// # fn demo(ui: &mut yoru::Ui) {
/// let progress = Ring::new(64.0, 8.0, Color::hex(0xFFB454)).sweep(0.0, 90.0).build(ui);
/// Ring::set_sweep(ui, progress, 0.0, 180.0);
/// # }
/// ```
pub struct Ring {
    frame: Frame,
}

impl Ring {
    pub fn new(diameter: f32, thickness: f32, color: Color) -> Self {
        Self {
            frame: Frame::new(Size::Px(diameter), Size::Px(diameter), color).shape(Shape::Arc {
                start: 0.0,
                sweep: 360.0,
                thickness,
            }),
        }
    }

    /// Draws only `sweep` degrees from `start`, clockwise from the top.
    pub fn sweep(mut self, start: f32, sweep: f32) -> Self {
        set_arc(&mut self.frame.style.shape, start, sweep);
        self
    }

    /// `sweep` for a built ring.
    ///
    /// ```
    /// # use yoru::{widgets::Ring, utils::{Color, Ease}};
    /// # fn demo(ui: &mut yoru::Ui) {
    /// # use std::time::Duration;
    /// let spinner = Ring::new(48.0, 6.0, Color::hex(0xFFB454)).build(ui);
    /// ui.animate(spinner, Duration::from_secs(1), Ease::Out, |ui, id, t| {
    ///     Ring::set_sweep(ui, id, 0.0, 360.0 * t);
    /// });
    /// # }
    /// ```
    pub fn set_sweep(ui: &mut Ui, id: impl Into<NodeId>, start: f32, sweep: f32) {
        let id = id.into();
        if let Some(mut f) = ui.frame_mut(id) {
            set_arc(&mut f.borrow_mut_style().shape, start, sweep);
        }
    }

    /// Gives a built ring another thickness and color.
    pub fn set_look(ui: &mut Ui, id: impl Into<NodeId>, thickness: f32, color: Color) {
        if let Some(mut frame) = ui.frame_mut(id.into()) {
            frame.style.color = color;
            if let Shape::Arc { thickness: old, .. } = &mut frame.style.shape {
                *old = thickness;
            }
        }
    }

    frame_methods!();

    pub fn build(self, ui: &mut Ui) -> FrameHandle {
        ui.frame(self.frame)
    }
}

fn set_arc(shape: &mut Shape, from: f32, by: f32) {
    if let Shape::Arc { start, sweep, .. } = shape {
        *start = from;
        *sweep = by;
    }
}
