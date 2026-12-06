use std::ops::{Add, Sub};

#[repr(transparent)]
#[derive(Debug, Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
pub struct Color([f32; 4]);

impl Color {
    pub const fn rgba(r: u8, g: u8, b: u8, a: u8) -> Self {
        Self([
            r as f32 / 255.0,
            g as f32 / 255.0,
            b as f32 / 255.0,
            a as f32 / 255.0,
        ])
    }

    pub const fn rgb(r: u8, g: u8, b: u8) -> Self {
        Self::rgba(r, g, b, 255)
    }

    pub const fn hex(v: u32) -> Self {
        Self::rgb((v >> 16) as u8, (v >> 8) as u8, v as u8)
    }
    pub const fn get_color(&self) -> [f32; 4] {
        self.0
    }
}

#[repr(transparent)]
#[derive(Debug, Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
pub struct Vec2([f32; 2]);

impl Vec2 {
    pub const ZERO: Vec2 = Vec2::new(0.0, 0.0);

    pub const fn new(x: f32, y: f32) -> Self {
        Self([x, y])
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
}

impl Add for Vec2 {
    type Output = Self;
    fn add(self, rhs: Self) -> Self::Output {
        Vec2::new(self.0[0] + rhs.0[0], self.0[1] + rhs.0[1])
    }
}

impl Sub for Vec2 {
    type Output = Self;
    fn sub(self, rhs: Self) -> Self {
        Self::new(self.0[0] - rhs.0[0], self.0[1] - rhs.0[1])
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum TextAlign {
    #[default]
    Left,
    Center,
    Right,
}

pub struct SizePos {
    pub size: Vec2,
    pub pos: Vec2,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Size {
    Px(f32),
    Fill,
    /// As big as the content.
    Auto,
}

impl Size {
    /// `auto` is the content size, only used for `Auto`.
    pub fn resolve(self, parent: f32, auto: f32) -> f32 {
        match self {
            Size::Px(v) => v,
            Size::Fill => parent,
            Size::Auto => auto,
        }
    }
}
