//! The ids of the colors in the default styles, and themes made of them.

use std::cell::Cell;

use yoru_core::__private::{GLASS_IDS, WIDGET_IDS, color as builtin_color, color_id};

use crate::utils::{Color, ColorId, ColorLayer, WindowColor, set_global_colors};

/// What the colors of the default styles are for. Set one with `Ui::set_color` and every widget
/// follows, or for one kind of widget with [`on`](Self::on), which goes over that:
///
/// ```
/// # use yoru::{utils::Color, widgets::{Widget, WidgetColor}};
/// # fn demo(ui: &mut yoru::Ui) {
/// let _ = ui.set_color(WidgetColor::Accent, Color::hex(0x4C8DFF));
/// // but sliders are green
/// let _ = ui.set_color(WidgetColor::Accent.on(Widget::Slider), Color::hex(0x40C878));
/// # }
/// ```
///
/// Until one is set each style has its own shade of it. A single widget gets other colors from its
/// `style`, which goes over both.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u32)]
pub enum WidgetColor {
    /// What is selected, filled or focused, see [`ACCENT`].
    Accent,
    /// The accent under the pointer.
    AccentHover,
    /// Text and marks on the accent.
    OnAccent,
    Text,
    /// Text that matters less: placeholders, headers and arrows.
    Faint,
    /// Text of what cannot be used.
    Disabled,
    /// A link in a `Markdown`.
    Link,
    /// Fields, boxes and what else is there to be used.
    Surface,
    /// The same under the pointer.
    SurfaceHover,
    /// What holds other things: modals, popovers, lists, menus and tables.
    Card,
    /// Every other row of a `Table`.
    Stripe,
    /// The background of a selected row of a `Table`.
    Selected,
    /// Edges and dividers.
    Border,
    /// What a slider, a progress bar or a toggle that is off runs in.
    Track,
    /// The part of those that moves.
    Knob,
    /// Goes over the content of a `HoverArea`, so it has to be see-through.
    Highlight,
}

/// The kinds of widgets with a default style, for [`WidgetColor::on`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u32)]
pub enum Widget {
    // 0 is for all of them
    Button = 1,
    Checkbox,
    Collapsible,
    ColorPicker,
    ComboBox,
    DatePicker,
    Dropdown,
    HoverArea,
    Markdown,
    Menu,
    Modal,
    NumberInput,
    Popover,
    ProgressBar,
    Radio,
    Slider,
    Spinner,
    Splitter,
    Table,
    Tabs,
    Text,
    TextInput,
    Toast,
    Toggle,
    Tooltip,
    ScrollArea,
    VirtualList,
    TreeView,
}

/// The ids each kind of widget has, one for each color.
const COLORS: u32 = WidgetColor::Highlight as u32 + 1;
// they have to fit before those of glass, with one more kind for all of them
const _: () = assert!(WIDGET_IDS + COLORS * (Widget::TreeView as u32 + 1) <= GLASS_IDS);

impl WidgetColor {
    /// The id of this color for one kind of widget only. While it is not set, the one for all of
    /// them is used.
    pub const fn on(self, widget: Widget) -> ColorId {
        color_id(self.id_on(widget))
    }

    const fn id(self) -> u32 {
        WIDGET_IDS + self as u32
    }

    const fn id_on(self, widget: Widget) -> u32 {
        self.id() + widget as u32 * COLORS
    }

    /// This color as a default style of `widget` has it, which is `default` until one is set. For
    /// widgets of your own that should follow the theme.
    pub const fn of(self, widget: Widget, default: Color) -> Color {
        builtin_color(self.id_on(widget), builtin_color(self.id(), default))
    }
}

impl From<WidgetColor> for ColorId {
    fn from(color: WidgetColor) -> Self {
        color_id(color.id())
    }
}

const AMBER: Color = Color::hex(0xFFB454);
const LIGHT_AMBER: Color = Color::hex(0xFFC474);
const INK: Color = Color::hex(0x15130E);

/// Yoru's amber, the default for what is selected, filled or focused.
pub const ACCENT: Color = builtin_color(WidgetColor::Accent.id(), AMBER);
/// [`ACCENT`] under the pointer.
pub const ACCENT_HOVER: Color = builtin_color(WidgetColor::AccentHover.id(), LIGHT_AMBER);
/// The default for text and marks on top of [`ACCENT`], where white is hard to read. A style
/// that swaps in a dark background should set its text color too.
pub const ON_ACCENT: Color = builtin_color(WidgetColor::OnAccent.id(), INK);

impl Widget {
    pub(crate) const fn accent(self) -> Color {
        WidgetColor::Accent.of(self, AMBER)
    }

    pub(crate) const fn accent_hover(self) -> Color {
        WidgetColor::AccentHover.of(self, LIGHT_AMBER)
    }

    pub(crate) const fn on_accent(self) -> Color {
        WidgetColor::OnAccent.of(self, INK)
    }

    pub(crate) const fn text(self) -> Color {
        WidgetColor::Text.of(self, Color::WHITE)
    }
}

/// Colors for the widgets of every window, given to `GlobalWidgetTheme::set_theme`. What it has no
/// color for stays as the styles come.
///
/// ```
/// # use yoru::{utils::Color, widgets::{GlobalWidgetTheme, Widget, WidgetColor, WidgetTheme}};
/// // the light one, with green sliders
/// let theme = WidgetTheme::light()
///     .color(WidgetColor::Accent.on(Widget::Slider), Color::hex(0x2F9E5B));
/// GlobalWidgetTheme::set_theme(theme);
/// # GlobalWidgetTheme::set_theme(None);
/// ```
#[derive(Debug, Clone, Default)]
pub struct WidgetTheme {
    pub(crate) colors: Vec<(ColorId, Color)>,
}

impl WidgetTheme {
    /// One without any color, to add your own to.
    pub fn new() -> Self {
        Self::default()
    }

    /// Yoru's white theme. It colors the window too, and the scrollbar thumbs. The accent stays as
    /// the widgets have it, amber in `yoru` and blue on glass, but for code in a `Markdown`, which
    /// is darker to be read: `WidgetColor::Accent.on(Widget::Markdown)`.
    pub fn light() -> Self {
        use WidgetColor::*;
        let theme = [
            (Text, 0x1A1B20),
            (Faint, 0x646773),
            (Disabled, 0xA6A8B2),
            (Link, 0x2563EB),
            (Surface, 0xECEDF1),
            (SurfaceHover, 0xE0E2E8),
            (Card, 0xFFFFFF),
            (Stripe, 0xF6F7F9),
            (Selected, 0xFFE8C2),
            (Border, 0xD0D3DB),
            (Track, 0xC9CCD5),
            (Knob, 0xFFFFFF),
        ]
        .into_iter()
        .fold(Self::new(), |theme, (id, color)| {
            theme.color(id, Color::hex(color))
        });
        theme
            .color(Highlight, Color::rgba(0, 0, 0, 18))
            // amber is too light to read as text on white
            .color(Accent.on(Widget::Markdown), Color::hex(0x9A5B00))
            // a dark mark looks like a hole in the box on white
            .color(OnAccent.on(Widget::Checkbox), Color::WHITE)
            // white on a light track is hard to find
            .color(Knob.on(Widget::Slider), Color::hex(0x4A4D57))
            .color(WindowColor::Background, Color::hex(0xF6F7F9))
            .color(WindowColor::ScrollBar, Color::rgba(0, 0, 0, 70))
            .color(WindowColor::FocusRing, Color::hex(0x9A5B00))
    }

    /// Sets one color, over what the theme had for it. The id is a `WidgetColor`, one `on` a kind
    /// of widget, a `WindowColor`, all of them built-in.
    pub fn color(mut self, id: impl Into<ColorId>, color: Color) -> Self {
        self.colors.push((id.into(), color));
        self
    }

    /// Sets a color for all widgets, those that had their own included, such as the accent of a
    /// `Markdown` in `light`. A `color` given after it for one kind of widget still goes over it.
    ///
    /// ```
    /// # use yoru::{utils::Color, widgets::{WidgetColor, WidgetTheme}};
    /// let theme = WidgetTheme::light()
    ///     .change_all(WidgetColor::Accent, Color::hex(0x2F9E5B))
    ///     .change_all(WidgetColor::AccentHover, Color::hex(0x3CB371));
    /// ```
    pub fn change_all(mut self, which: WidgetColor, color: Color) -> Self {
        // 0 is the one for all of them, then one for each kind of widget
        for widget in 0..=Widget::TreeView as u32 {
            let id = color_id(which.id() + widget * COLORS);
            self.colors.push((id, color));
        }
        self
    }
}

/// The theme of the whole app. Every window has it, and `Ui::set_color` goes over it for one
/// window.
pub struct GlobalWidgetTheme;

thread_local! {
    /// Done once a theme was chosen, by the app or as a default.
    static CHOSEN: Cell<bool> = const { Cell::new(false) };
}

impl GlobalWidgetTheme {
    /// Takes the place of the theme before, `None` goes back to Yoru's dark one. Call it on the UI
    /// thread, before the app runs or from a handler, and every window follows.
    ///
    /// ```
    /// # use yoru::widgets::{GlobalWidgetTheme, WidgetTheme};
    /// GlobalWidgetTheme::set_theme(WidgetTheme::light());
    /// # GlobalWidgetTheme::set_theme(None);
    /// ```
    pub fn set_theme(theme: impl Into<Option<WidgetTheme>>) {
        CHOSEN.set(true);
        let colors = theme.into().map_or_else(Vec::new, |theme| theme.colors);
        set_global_colors(ColorLayer::Widgets, colors);
    }

    /// Whether the widgets animate: hover colors fade, marks grow in, and lists, popups and pages
    /// slide into place. On unless turned off here, for every window. A widget built with
    /// `animated` goes by that instead.
    ///
    /// ```
    /// # use yoru::widgets::GlobalWidgetTheme;
    /// GlobalWidgetTheme::set_animations(false);
    /// # GlobalWidgetTheme::set_animations(true);
    /// ```
    pub fn set_animations(on: bool) {
        crate::widgets::motion::set_global(on);
    }

    /// For crates with widgets of their own: `theme` if the app has not called `set_theme`.
    pub(crate) fn set_default(theme: WidgetTheme) {
        if !CHOSEN.replace(true) {
            set_global_colors(ColorLayer::Widgets, theme.colors);
        }
    }
}
