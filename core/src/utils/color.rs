use std::sync::{
    PoisonError, RwLock,
    atomic::{AtomicU32, Ordering},
};

/// An sRGB color with alpha, or a variable that a window has a color for, see [`Color::var`].
#[repr(transparent)]
#[derive(Debug, Clone, Copy, PartialEq, bytemuck::Pod, bytemuck::Zeroable)]
pub struct Color([f32; 4]);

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
    const fn lightened(&self) -> f32 {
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
    const fn own_alpha(&self) -> Option<f32> {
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
    const fn fallback(&self) -> [f32; 4] {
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

const fn toward_white([r, g, b, a]: [f32; 4], t: f32) -> [f32; 4] {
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
    id: u32,
    fallback: Color,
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
const SPACE: u32 = 20;
const SPACES: usize = 5;
const RUNTIME: usize = 4;
/// A runtime id has its slot below this bit, and the generation above.
const GENERATION: u32 = 12;

#[derive(Default, Clone, Copy)]
struct Slot {
    color: Option<Color>,
    generation: u8,
}

/// The colors given for the variables, in arenas: finding one is an array index.
#[derive(Default)]
pub(crate) struct Colors {
    spaces: [Vec<Slot>; SPACES],
    /// Removed runtime slots.
    free: Vec<u32>,
}

/// The space of an id, its slot in it, and its generation.
fn place(id: u32) -> (usize, usize, u8) {
    let (space, mut index) = ((id >> SPACE) as usize, id & ((1 << SPACE) - 1));
    let mut generation = 0;
    if space == RUNTIME {
        generation = (index >> GENERATION) as u8;
        index &= (1 << GENERATION) - 1;
    }
    (space, index as usize, generation)
}

impl Colors {
    const fn new() -> Self {
        Self {
            spaces: [const { Vec::new() }; SPACES],
            free: Vec::new(),
        }
    }

    pub fn add(&mut self, color: Color) -> ColorId {
        let slots = &mut self.spaces[RUNTIME];
        let index = self.free.pop().unwrap_or_else(|| {
            assert!(slots.len() < 1 << GENERATION, "too many colors");
            slots.push(Slot::default());
            slots.len() as u32 - 1
        });
        let slot = &mut slots[index as usize];
        slot.color = Some(color);
        let id = (RUNTIME as u32) << SPACE | u32::from(slot.generation) << GENERATION | index;
        ColorId {
            id,
            fallback: color,
        }
    }

    /// Whether there was a color to remove.
    pub fn remove(&mut self, color: ColorId) -> bool {
        let (_, index, generation) = place(color.id);
        let slot = self.spaces[RUNTIME].get_mut(index);
        let Some(slot) = slot.filter(|slot| slot.generation == generation && slot.color.is_some())
        else {
            return false;
        };
        slot.color = None;
        slot.generation = slot.generation.wrapping_add(1);
        self.free.push(index as u32);
        true
    }

    /// `None` goes back to the fallback. An id that nothing can have, or of a removed color, is
    /// left.
    pub fn set(&mut self, id: u32, color: Option<Color>) {
        let (space, index, generation) = place(id);
        let Some(slots) = self.spaces.get_mut(space) else {
            return;
        };
        if index >= slots.len() {
            // runtime slots are only made by `add`
            if space == RUNTIME || color.is_none() {
                return;
            }
            slots.resize(index + 1, Slot::default());
        }
        if slots[index].generation == generation {
            slots[index].color = color;
        }
    }

    fn own(&self, id: u32) -> Option<Color> {
        let (space, index, generation) = place(id);
        let slot = self.spaces.get(space)?.get(index)?;
        slot.color.filter(|_| slot.generation == generation)
    }

    /// The window's color for `id`, or else a global one.
    fn find(&self, id: u32) -> Option<Color> {
        self.own(id).or_else(|| {
            if global_version() == 0 {
                return None;
            }
            let layers = GLOBAL.read().unwrap_or_else(PoisonError::into_inner);
            layers.iter().find_map(|colors| colors.own(id))
        })
    }

    /// The color to draw, which is never a variable.
    #[inline]
    pub fn get(&self, color: Color) -> Color {
        self.resolve(color, MOST_STEPS)
    }

    /// What was given for `id`, ready to draw.
    pub fn set_to(&self, id: u32) -> Option<Color> {
        self.find(id).map(|color| self.get(color))
    }

    /// A variable is what was given for its id, else for the id it falls back to, else its own
    /// fallback. `steps` ends variables that were given each other.
    fn resolve(&self, color: Color, steps: u32) -> Color {
        let Some(id) = color.id() else {
            return color;
        };
        let next = || (color.0[2] as u32).checked_sub(1);
        let found = (steps > 0)
            .then(|| self.find(id).or_else(|| self.find(next()?)))
            .flatten();
        let mut shown = match found {
            Some(found) => self.resolve(found, steps - 1).get_color(),
            None => color.fallback(),
        };
        if let Some(alpha) = color.own_alpha() {
            shown[3] = alpha;
        }
        Color(toward_white(shown, color.lightened()))
    }
}

const MOST_STEPS: u32 = 8;

/// What every window has for the variables it has no color of its own for.
static GLOBAL: RwLock<[Colors; 2]> = RwLock::new([Colors::new(), Colors::new()]);
/// Counts the calls of `set_global_colors`, so windows can tell, and 0 spares them the lock.
static GLOBAL_VERSION: AtomicU32 = AtomicU32::new(0);

/// Which of the two sets of global colors to give, so that one does not take the place of the
/// other. Where both have an id, `Glass` goes first.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ColorLayer {
    Glass,
    Widgets,
}

/// Gives variables colors for all windows, in place of what this layer had before. `Ui::set_color`
/// of a window goes over these. Call it on the UI thread, before the app runs or from a handler.
pub fn set_global_colors(layer: ColorLayer, colors: impl IntoIterator<Item = (u32, Color)>) {
    let mut new = Colors::new();
    for (id, color) in colors {
        new.set(id, Some(color));
    }
    GLOBAL.write().unwrap_or_else(PoisonError::into_inner)[layer as usize] = new;
    GLOBAL_VERSION.fetch_add(1, Ordering::Release);
}

pub(crate) fn global_version() -> u32 {
    GLOBAL_VERSION.load(Ordering::Acquire)
}

const fn to_byte(part: f32) -> u32 {
    (part * 255.0 + 0.5) as u8 as u32
}
