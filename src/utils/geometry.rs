use std::ops::{Add, AddAssign, Div, DivAssign, Mul, MulAssign, Neg, Sub, SubAssign};

/// A radius per corner.
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, bytemuck::Pod, bytemuck::Zeroable)]
pub struct Corners {
    pub top_left: f32,
    pub top_right: f32,
    pub bottom_right: f32,
    pub bottom_left: f32,
}

impl Corners {
    pub const ZERO: Corners = Corners::all(0.0);

    pub const fn new(top_left: f32, top_right: f32, bottom_right: f32, bottom_left: f32) -> Self {
        Self {
            top_left,
            top_right,
            bottom_right,
            bottom_left,
        }
    }

    pub const fn all(radius: f32) -> Self {
        Self::new(radius, radius, radius, radius)
    }
}

impl From<f32> for Corners {
    fn from(radius: f32) -> Self {
        Self::all(radius)
    }
}

impl From<u32> for Corners {
    fn from(radius: u32) -> Self {
        Self::all(radius as f32)
    }
}

/// A point, offset or size, in logical pixels. Arithmetic is per component.
#[repr(transparent)]
#[derive(Debug, Default, Clone, Copy, PartialEq, bytemuck::Pod, bytemuck::Zeroable)]
pub struct Vec2([f32; 2]);

impl Vec2 {
    pub const ZERO: Vec2 = Vec2::new(0.0, 0.0);

    pub const fn new(x: f32, y: f32) -> Self {
        Self([x, y])
    }

    pub const fn splat(v: f32) -> Self {
        Self::new(v, v)
    }

    pub const fn get(&self) -> [f32; 2] {
        self.0
    }

    pub const fn x(&self) -> f32 {
        self.0[0]
    }

    pub const fn y(&self) -> f32 {
        self.0[1]
    }

    fn zip(self, rhs: Self, f: impl Fn(f32, f32) -> f32) -> Self {
        Self::new(f(self.x(), rhs.x()), f(self.y(), rhs.y()))
    }

    /// The point `t` of the way to `to`.
    pub fn lerp(self, to: Self, t: f32) -> Self {
        self.zip(to, |from, to| from + (to - from) * t)
    }

    pub fn min(self, rhs: Self) -> Self {
        self.zip(rhs, f32::min)
    }

    pub fn max(self, rhs: Self) -> Self {
        self.zip(rhs, f32::max)
    }

    pub fn abs(self) -> Self {
        Self::new(self.x().abs(), self.y().abs())
    }

    pub fn min_element(self) -> f32 {
        self.x().min(self.y())
    }

    pub fn max_element(self) -> f32 {
        self.x().max(self.y())
    }
}

impl From<[f32; 2]> for Vec2 {
    fn from(v: [f32; 2]) -> Self {
        Self(v)
    }
}

impl From<(f32, f32)> for Vec2 {
    fn from((x, y): (f32, f32)) -> Self {
        Self::new(x, y)
    }
}

impl From<Vec2> for [f32; 2] {
    fn from(v: Vec2) -> Self {
        v.0
    }
}

/// `Vec2 op Vec2` and `Vec2 op f32`, both component-wise, with their assigning forms.
macro_rules! vec2_ops {
    ($($op:ident::$method:ident, $assign:ident::$assign_method:ident;)*) => {$(
        impl $op for Vec2 {
            type Output = Self;
            fn $method(self, rhs: Self) -> Self {
                self.zip(rhs, <f32 as $op>::$method)
            }
        }

        impl $op<f32> for Vec2 {
            type Output = Self;
            fn $method(self, rhs: f32) -> Self {
                $op::$method(self, Self::splat(rhs))
            }
        }

        impl $assign for Vec2 {
            fn $assign_method(&mut self, rhs: Self) {
                *self = $op::$method(*self, rhs);
            }
        }

        impl $assign<f32> for Vec2 {
            fn $assign_method(&mut self, rhs: f32) {
                *self = $op::$method(*self, rhs);
            }
        }
    )*};
}

vec2_ops! {
    Add::add, AddAssign::add_assign;
    Sub::sub, SubAssign::sub_assign;
    Mul::mul, MulAssign::mul_assign;
    Div::div, DivAssign::div_assign;
}

impl Mul<Vec2> for f32 {
    type Output = Vec2;
    fn mul(self, rhs: Vec2) -> Vec2 {
        rhs * self
    }
}

impl Neg for Vec2 {
    type Output = Self;
    fn neg(self) -> Self {
        Self::new(-self.x(), -self.y())
    }
}

/// A box as its edges, which is what clipping works with. Laid out as
/// `[left, top, right, bottom]` for the GPU.
#[repr(transparent)]
#[derive(Debug, Default, Clone, Copy, PartialEq, bytemuck::Pod, bytemuck::Zeroable)]
pub struct Bounds([f32; 4]);

impl Bounds {
    pub const ZERO: Bounds = Bounds([0.0; 4]);
    /// Clips nothing.
    pub const EVERYTHING: Bounds = Bounds([-1e9, -1e9, 1e9, 1e9]);

    pub fn new(start: Vec2, end: Vec2) -> Self {
        Self([start.x(), start.y(), end.x(), end.y()])
    }

    /// The top left corner.
    pub fn start(&self) -> Vec2 {
        Vec2::new(self.0[0], self.0[1])
    }

    /// The bottom right corner.
    pub fn end(&self) -> Vec2 {
        Vec2::new(self.0[2], self.0[3])
    }

    pub fn corners(&self) -> [Vec2; 4] {
        let [left, top, right, bottom] = self.0;
        [
            Vec2::new(left, top),
            Vec2::new(right, top),
            Vec2::new(left, bottom),
            Vec2::new(right, bottom),
        ]
    }

    /// The smallest bounds holding every point.
    pub fn around(points: impl IntoIterator<Item = Vec2>) -> Self {
        let empty = (Vec2::splat(f32::MAX), Vec2::splat(f32::MIN));
        let (start, end) = points
            .into_iter()
            .fold(empty, |(start, end), p| (start.min(p), end.max(p)));
        Self::new(start, end)
    }

    pub fn intersect(self, other: Self) -> Self {
        Self::new(self.start().max(other.start()), self.end().min(other.end()))
    }

    pub fn overlaps(&self, other: Self) -> bool {
        let [left, top, right, bottom] = other.0;
        left < self.0[2] && right > self.0[0] && top < self.0[3] && bottom > self.0[1]
    }

    /// The right and bottom edges are outside.
    pub fn contains(&self, point: Vec2) -> bool {
        let [left, top, right, bottom] = self.0;
        point.x() >= left && point.x() < right && point.y() >= top && point.y() < bottom
    }
}

/// A box: its top left corner and size.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Area {
    pub pos: Vec2,
    pub size: Vec2,
}

impl Area {
    pub const fn new(pos: Vec2, size: Vec2) -> Self {
        Self { pos, size }
    }

    /// The bottom right corner.
    pub fn end(&self) -> Vec2 {
        self.pos + self.size
    }

    pub fn bounds(&self) -> Bounds {
        Bounds::new(self.pos, self.end())
    }

    /// The right and bottom edges are outside.
    pub fn contains(&self, point: Vec2) -> bool {
        self.bounds().contains(point)
    }

    pub fn center(&self) -> Vec2 {
        self.pos + self.size * 0.5
    }

    pub fn translate(self, by: Vec2) -> Self {
        Self::new(self.pos + by, self.size)
    }

    /// Grown by `by` on every side.
    pub fn expand(self, by: f32) -> Self {
        Self::new(
            self.pos - Vec2::splat(by),
            self.size + Vec2::splat(2.0 * by),
        )
    }

    /// The smallest box holding both.
    pub fn union(self, other: Self) -> Self {
        let pos = self.pos.min(other.pos);
        let end = self.end().max(other.end());
        Self::new(pos, end - pos)
    }
}

/// How wide or high an element asks to be.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Size {
    /// Logical pixels.
    Px(f32),
    /// The parent's size, or in a stack, an equal share of what the others leave.
    Fill,
    /// As big as the content.
    Auto,
    /// A share of the parent's inner size out of 100. Counts as nothing towards an `Auto` parent.
    Percent(f32),
}

impl Size {
    /// `auto` is the content size, only used for `Auto`.
    pub fn resolve(self, parent: f32, auto: f32) -> f32 {
        match self {
            Size::Px(v) => v,
            Size::Fill => parent,
            Size::Auto => auto,
            Size::Percent(p) => (parent * p / 100.0).max(0.0),
        }
    }

    /// `resolve` where `Fill` gets less than the whole parent, which `Percent` is still taken from.
    pub(crate) fn resolve_in(self, parent: f32, fill: f32, auto: f32) -> f32 {
        match self {
            Size::Fill => fill,
            _ => self.resolve(parent, auto),
        }
    }
}

/// To `[x, y, width, height]`.
impl From<Area> for [f32; 4] {
    fn from(area: Area) -> Self {
        let [x, y] = area.pos.get();
        let [width, height] = area.size.get();
        [x, y, width, height]
    }
}

/// From `[x, y, width, height]`.
impl From<[f32; 4]> for Area {
    fn from([x, y, width, height]: [f32; 4]) -> Self {
        Self::new(Vec2::new(x, y), Vec2::new(width, height))
    }
}
