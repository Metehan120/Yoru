/// An sRGB color with alpha, or a variable that a window has a color for, see [`Color::var`].
#[repr(transparent)]
#[derive(Debug, Clone, Copy, PartialEq, bytemuck::Pod, bytemuck::Zeroable)]
pub struct Color(pub(crate) [f32; 4]);

impl Color {
    pub const WHITE: Self = Self::rgb(255, 255, 255);
    pub const BLACK: Self = Self::rgb(0, 0, 0);
    /// Draws nothing. It is black underneath, so to fade a color out, `lerp` to that color with an
    /// alpha of 0 instead.
    pub const TRANSPARENT: Self = Self::rgba(0, 0, 0, 0);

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

    /// A color the window looks up when it draws, so that `Ui::set_color` changes everything that
    /// has it at once. It is `fallback` for as long as the window has none for `id`.
    ///
    /// The ids are yours, best the variants of an enum. They are slot numbers, so keep them small, and
    /// below 2^20: `yoru` and `yoru-glass` have theirs from there.
    ///
    /// ```
    /// # use yoru::utils::Color;
    /// enum Paint {
    ///     Canvas,
    ///     Danger,
    /// }
    /// const CANVAS: Color = Color::var(Paint::Canvas as u32, Color::hex(0x181A20));
    /// const DANGER: Color = Color::var(Paint::Danger as u32, Color::hex(0xE5484D));
    ///
    /// # fn demo(ui: &mut yoru::Ui) {
    /// // a light theme
    /// ui.set_color(Paint::Canvas as u32, Color::hex(0xF4F4F6));
    /// ui.set_color(Paint::Danger as u32, Color::hex(0xC62A2F));
    /// # }
    /// ```
    ///
    /// `fallback` can be a variable too, for a color that is the same as another one until it gets
    /// its own. The window's color for that one is then used before its fallback. An `alpha` given to
    /// `fallback` is only for the color it comes with.
    pub const fn var(id: u32, fallback: Color) -> Self {
        assert!(id < MOST_IDS, "the id of a color is too high");
        let [r, g, b, a] = fallback.get_color();
        let rgb = (to_byte(r) << 16) | (to_byte(g) << 8) | to_byte(b);
        let next = match fallback.id() {
            Some(id) => id + 1,
            None => 0,
        };
        // all are whole numbers an `f32` holds exactly
        let rest = NO_ALPHA | to_byte(a);
        Self([id as f32, rgb as f32, next as f32, VARIABLE - rest as f32])
    }

    /// The id of a variable, `None` for a plain color.
    pub const fn id(&self) -> Option<u32> {
        // no blend of two colors goes this low, not even one that overshoots
        if self.0[3] <= VARIABLE {
            Some(self.0[0] as u32)
        } else {
            None
        }
    }

    /// The color with another alpha. A variable stays one, whatever alpha the window's color has.
    pub const fn alpha(self, a: u8) -> Self {
        let [x, y, z, _] = self.0;
        if self.id().is_some() {
            let rest = self.rest() & !(0x1FF << 8) | (a as u32) << 8;
            Self([x, y, z, VARIABLE - rest as f32])
        } else {
            Self([x, y, z, a as f32 / 255.0])
        }
    }

    /// The color `t` of the way to white. Unlike `lerp` it keeps a variable a variable, so what is
    /// lit stays of the theme.
    pub fn lighten(self, t: f32) -> Self {
        if self.id().is_none() {
            return self.lerp(Self::WHITE, t);
        }
        let new = 1.0 - (1.0 - self.lightened()) * (1.0 - t.clamp(0.0, 1.0));
        let steps = (new * WHITEST as f32 + 0.5) as u32;
        let rest = self.rest() & !(WHITEST << LIGHTENED) | steps << LIGHTENED;
        let [x, y, z, _] = self.0;
        Self([x, y, z, VARIABLE - rest as f32])
    }

    /// How far to white a variable is, from 0 to 1.
    pub(crate) const fn lightened(&self) -> f32 {
        ((self.rest() >> LIGHTENED) & WHITEST) as f32 / WHITEST as f32
    }

    /// The color `t` of the way to `to`. Of a variable it takes the fallback, as only a window knows
    /// more: use `Ui::mix` for those. At 0 and 1 it is the color itself, variable or not.
    ///
    /// ```
    /// # use yoru::{utils::Color};
    /// # fn demo(ui: &mut yoru::Ui) {
    /// let half = Color::BLACK.lerp(Color::WHITE, 0.5);
    /// # }
    /// ```
    pub fn lerp(self, to: Self, t: f32) -> Self {
        if t == 0.0 {
            return self;
        }
        if t == 1.0 {
            return to;
        }
        let (from, to) = (self.get_color(), to.get_color());
        Self(std::array::from_fn(|i| from[i] + (to[i] - from[i]) * t))
    }

    /// Of a variable: the alpha of its fallback in the lowest 8 bits, then what `alpha` gave it or
    /// `NO_ALPHA`, then how far `lighten` took it.
    const fn rest(&self) -> u32 {
        (VARIABLE - self.0[3]) as u32
    }

    /// What `alpha` gave a variable.
    pub(crate) const fn own_alpha(&self) -> Option<f32> {
        if self.id().is_none() || self.rest() & NO_ALPHA != 0 {
            None
        } else {
            Some((self.rest() >> 8) as u8 as f32 / 255.0)
        }
    }

    /// As `[r, g, b, a]` from 0 to 1. A variable gives its fallback, see `Ui::color`.
    pub const fn get_color(&self) -> [f32; 4] {
        if self.id().is_none() {
            return self.0;
        }
        toward_white(self.fallback(), self.lightened())
    }

    /// Of a variable, before `lighten`.
    pub(crate) const fn fallback(&self) -> [f32; 4] {
        let rgb = self.0[1] as u32;
        [
            (rgb >> 16) as u8 as f32 / 255.0,
            (rgb >> 8) as u8 as f32 / 255.0,
            rgb as u8 as f32 / 255.0,
            match self.own_alpha() {
                Some(alpha) => alpha,
                None => self.rest() as u8 as f32 / 255.0,
            },
        ]
    }
}

pub(crate) const fn toward_white([r, g, b, a]: [f32; 4], t: f32) -> [f32; 4] {
    [
        r + (1.0 - r) * t,
        g + (1.0 - g) * t,
        b + (1.0 - b) * t,
        a + (1.0 - a) * t,
    ]
}

/// The highest alpha of a variable, below which it has its `rest`. A variable is its id, the color of
/// its fallback, the id above 0 of the variable that is its fallback, and this.
const VARIABLE: f32 = -1.0;
const MOST_IDS: u32 = (SPACES as u32) << SPACE;
const NO_ALPHA: u32 = 1 << 16;
/// Where in `rest` the steps of `lighten` are, and how many there are to white.
const LIGHTENED: u32 = 17;
const WHITEST: u32 = 63;

/// The colors of a window that no element gives, to set like a variable.
///
/// ```
/// # use yoru::utils::{Color, WindowColor};
/// # fn demo(ui: &mut yoru::Ui) {
/// ui.set_color(WindowColor::Background, Color::hex(0xF6F7F9));
/// # }
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u32)]
pub enum WindowColor {
    /// What shows where nothing is drawn.
    Background = 3 << SPACE,
    /// The scrollbar thumbs, unless `Ui::set_scroll_bar_color` was called.
    ScrollBar,
    /// The ring around what Tab went to.
    FocusRing,
}

impl From<WindowColor> for u32 {
    fn from(color: WindowColor) -> Self {
        color as Self
    }
}

/// A color made while the app runs, by `Ui::add_color`. Like a `NodeId` it is a slot and the
/// generation of the slot, so the id of a removed color finds nothing.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ColorId {
    pub(crate) id: u32,
    pub(crate) fallback: Color,
}

impl ColorId {
    /// The variable, to put where a color goes. Once removed it draws what it was added with.
    pub const fn color(self) -> Color {
        Color::var(self.id, self.fallback)
    }
}

impl From<ColorId> for u32 {
    fn from(color: ColorId) -> Self {
        color.id
    }
}

/// An id is a space, `id >> SPACE`, and a place in it. The spaces are those of the app, `yoru`,
/// `yoru-glass`, the window, and the colors made at runtime.
pub(crate) const SPACE: u32 = 20;
pub(crate) const SPACES: usize = 5;

const fn to_byte(part: f32) -> u32 {
    (part * 255.0 + 0.5) as u8 as u32
}
