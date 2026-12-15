/// An sRGB color with alpha.
#[repr(transparent)]
#[derive(Debug, Clone, Copy, PartialEq, bytemuck::Pod, bytemuck::Zeroable)]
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

    /// From `0xRRGGBB`, opaque.
    pub const fn hex(v: u32) -> Self {
        Self::rgb((v >> 16) as u8, (v >> 8) as u8, v as u8)
    }
    /// The color `t` of the way to `to`.
    ///
    /// ```
    /// # use yoru::{utils::Color};
    /// # fn demo(ui: &mut yoru::Ui) {
    /// let half = Color::hex(0x000000).lerp(Color::hex(0xFFFFFF), 0.5);
    /// # }
    /// ```
    pub fn lerp(self, to: Self, t: f32) -> Self {
        Self(std::array::from_fn(|i| {
            self.0[i] + (to.0[i] - self.0[i]) * t
        }))
    }

    /// As `[r, g, b, a]` from 0 to 1.
    pub const fn get_color(&self) -> [f32; 4] {
        self.0
    }
}
