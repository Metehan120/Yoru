//! The colors of glass. They are variables of their own, apart from those of `yoru`, so the two are
//! themed apart.

use yoru::widgets::Widget;
use yoru_core::{
    __private::{
        BUILTIN_IDS, GLASS_IDS, color as builtin_color, color_id, default_smooth_scrolling,
    },
    NodeId, Ui,
    utils::{Color, ColorId},
};

/// What the colors of glass are for. Set one in a `GlassTheme`, or for one window with
/// `Ui::set_color`, for all glass or for one kind of widget with [`on`](Self::on).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u32)]
pub enum GlassColor {
    /// The glass itself. It stays see-through whatever the color.
    Tint,
    /// The edge of the glass.
    Rim,
    /// Text.
    Text,
    /// Placeholders, names of columns and arrows.
    Faint,
    /// What is filled, on or chosen.
    Accent,
    /// What is written on the accent.
    OnAccent,
    /// Goes over glass to mark what is chosen or under the mouse.
    Highlight,
    /// The knob of a toggle or a slider.
    Knob,
    /// What a slider runs in.
    Track,
    /// A toggle that is on.
    Toggle,
    /// The ring around what Tab went to on glass.
    FocusRing,
}

impl GlassColor {
    /// The id of this color for one kind of widget only.
    pub const fn on(self, widget: Widget) -> ColorId {
        color_id(self.id_on(widget))
    }

    const fn id(self) -> u32 {
        GLASS_IDS + self as u32
    }

    const fn id_on(self, widget: Widget) -> u32 {
        self.id() + widget as u32 * COLORS
    }

    const fn of(self, widget: Widget, default: Color) -> Color {
        builtin_color(self.id_on(widget), builtin_color(self.id(), default))
    }
}

impl From<GlassColor> for ColorId {
    fn from(color: GlassColor) -> Self {
        color_id(color.id())
    }
}

/// The ids each kind of widget has, one for each color.
const COLORS: u32 = GlassColor::FocusRing as u32 + 1;
const _: () = assert!(GLASS_IDS + COLORS * (Widget::TreeView as u32 + 1) <= BUILTIN_IDS);

const DARK: Color = Color::rgb(20, 20, 30);
const BLUE: Color = Color::rgb(76, 141, 255);
const GREEN: Color = Color::rgb(64, 200, 120);
const RIM: Color = Color::rgba(255, 255, 255, 70);

/// Of no kind of widget.
pub(crate) const PANEL: Color = builtin_color(GlassColor::Tint.id(), DARK).alpha(70);
pub(crate) const PANEL_RIM: Color = builtin_color(GlassColor::Rim.id(), RIM);

pub(crate) const fn tint(kind: Widget, alpha: u8) -> Color {
    GlassColor::Tint.of(kind, DARK).alpha(alpha)
}

pub(crate) const fn rim(kind: Widget) -> Color {
    GlassColor::Rim.of(kind, RIM)
}

pub(crate) const fn accent(kind: Widget) -> Color {
    GlassColor::Accent.of(kind, BLUE)
}

pub(crate) const fn on_accent(kind: Widget) -> Color {
    GlassColor::OnAccent.of(kind, Color::WHITE)
}

pub(crate) const fn text(kind: Widget) -> Color {
    GlassColor::Text.of(kind, Color::WHITE)
}

pub(crate) const fn faint(kind: Widget, alpha: u8) -> Color {
    GlassColor::Faint.of(kind, Color::rgba(255, 255, 255, alpha))
}

pub(crate) const fn focus(kind: Widget) -> Color {
    GlassColor::Accent.of(kind, Color::rgba(255, 255, 255, 160))
}

pub(crate) const fn highlight(kind: Widget, alpha: u8) -> Color {
    GlassColor::Highlight.of(kind, Color::WHITE).alpha(alpha)
}

pub(crate) const fn knob(kind: Widget) -> Color {
    GlassColor::Knob.of(kind, Color::WHITE)
}

pub(crate) const fn track(kind: Widget) -> Color {
    GlassColor::Track.of(kind, Color::rgba(255, 255, 255, 60))
}

pub(crate) const fn toggle(kind: Widget) -> Color {
    GlassColor::Toggle.of(kind, GREEN).alpha(170)
}

/// Gives what is built in `root` the focus ring of glass, white unless the theme says otherwise.
pub(crate) fn ringed(ui: &mut Ui, root: NodeId) {
    // every widget of glass comes by here, and a window of glass scrolls smoothly
    default_smooth_scrolling(ui);
    let ring = builtin_color(GlassColor::FocusRing.id(), Color::WHITE);
    let _ = ui.set_focus_ring(root, ring);
}
