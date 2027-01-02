//! The theme of all glass: its colors and its look.

use std::cell::{Cell, RefCell};

use yoru::__private::set_default_theme;
use yoru::widgets::{Widget, WidgetColor, WidgetTheme};
use yoru_core::utils::{Backdrop, Color, ColorId, ColorLayer, WindowColor, set_global_colors};

use crate::GlassColor;

thread_local! {
    static THEME: RefCell<Option<GlassTheme>> = const { RefCell::new(None) };
    /// Set once the colors of a theme were given to the windows.
    static GIVEN: Cell<bool> = const { Cell::new(false) };
}

/// Light glass is on a light window, where the widgets of `yoru` have to be light to be read.
fn give(mut colors: Vec<(ColorId, Color)>) {
    let window = ColorId::from(WindowColor::Background);
    if colors.iter().any(|&(id, _)| id == window) {
        set_default_theme(WidgetTheme::light());
    }
    // text of `yoru`, as in a `Markdown`, is selected in the accent of glass. First, so that the
    // theme can give it another color
    let text = WidgetColor::Accent.on(Widget::Text);
    colors.insert(0, (text, crate::colors::accent(Widget::Text)));
    set_global_colors(ColorLayer::Glass, colors);
}

/// The theme of the glass widgets. A `style` given to a widget goes over it.
#[derive(Clone)]
pub struct GlassTheme {
    /// How much of the tint shows, from 0 for clear to 255 for solid. Lists, modals and the like
    /// keep their own, so they can be read over anything.
    pub opacity: u8,
    /// The light on the top and bottom edges, from 0 to 1.
    pub sheen: f32,
    /// How wide the rim is.
    pub rim_width: f32,
    /// The color of the shadow.
    pub shadow: Color,
    /// What the glass does to what is behind it, such as blurring and bending it.
    pub backdrop: Backdrop,
    /// By id, see [`color`](Self::color).
    pub colors: Vec<(ColorId, Color)>,
}

/// White glass with dark text, on a white window.
impl Default for GlassTheme {
    fn default() -> Self {
        Self::dark().light_colors()
    }
}

impl GlassTheme {
    /// Dark see-through glass with white text. Where widgets of `yoru` are with it and no theme was
    /// set for them, `GlobalWidgetTheme::set_theme(None)` makes them dark too.
    pub fn dark() -> Self {
        Self {
            opacity: 70,
            sheen: 0.14,
            rim_width: 1.0,
            shadow: Color::rgba(0, 0, 0, 90),
            backdrop: Backdrop::blur(14.0).bend(0.8),
            colors: Vec::new(),
        }
    }

    /// The default: white glass with dark text, on a white window.
    pub fn light() -> Self {
        Self::default()
    }

    fn light_colors(mut self) -> Self {
        use GlassColor::*;
        self.shadow = Color::rgba(0, 0, 0, 40);
        self.color(Tint, Color::hex(0xFFFFFF))
            .color(Rim, Color::hex(0xD0D3DB))
            .color(FocusRing, Color::BLACK)
            .color(Text, Color::hex(0x1A1B20))
            .color(Faint, Color::hex(0x646773))
            .color(Highlight, Color::BLACK)
            .color(Track, Color::hex(0xC9CCD5))
            .color(Knob.on(Widget::Slider), Color::hex(0x4A4D57))
            .color(WindowColor::Background, Color::hex(0xF6F7F9))
            .color(WindowColor::ScrollBar, Color::rgba(0, 0, 0, 70))
    }

    /// Sets one color: a `GlassColor`, one `on` a kind of widget, or a `WindowColor`.
    pub fn color(mut self, id: impl Into<ColorId>, color: Color) -> Self {
        self.colors.push((id.into(), color));
        self
    }

    /// Cloudy glass, which is easier to read on.
    pub fn frosted() -> Self {
        Self {
            opacity: 140,
            backdrop: Backdrop::blur(28.0).bend(0.5),
            ..Self::default()
        }
    }

    /// Glass that bends what is behind it and barely blurs it.
    pub fn clear() -> Self {
        Self {
            opacity: 30,
            backdrop: Backdrop::blur(3.0).bend(1.0),
            ..Self::default()
        }
    }
}

/// The glass theme of the whole app.
pub struct GlobalGlassTheme;

impl GlobalGlassTheme {
    /// `None` goes back to the default, which is light. Call it on the UI thread. The colors change at once in every
    /// window. The rest, such as the blur, is taken when a widget is built, so set those first.
    ///
    /// ```
    /// # use yoru_glass::{GlassTheme, GlobalGlassTheme};
    /// GlobalGlassTheme::set_theme(GlassTheme::frosted());
    /// # GlobalGlassTheme::set_theme(None);
    /// ```
    pub fn set_theme(theme: impl Into<Option<GlassTheme>>) {
        let theme = theme.into();
        GIVEN.set(true);
        give(theme.clone().unwrap_or_default().colors);
        THEME.set(theme);
    }

    /// Every glass widget asks for it as it is built, so the first one also gives the windows the
    /// colors of the default theme, if the app set none.
    pub(crate) fn current() -> GlassTheme {
        if !GIVEN.replace(true) {
            give(GlassTheme::default().colors);
        }
        THEME.with_borrow(Clone::clone).unwrap_or_default()
    }
}
