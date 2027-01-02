//! Yoru Glass: widgets on glass for [Yoru](https://crates.io/crates/yoru), see-through surfaces
//! that blur and bend what is behind them. Add it next to `yoru`, whose `App` and `Ui` it is used
//! with.
//!
//! The widgets work like those of `yoru`: `Widget::new(..)` describes one, `.build(ui)` adds it,
//! and what comes back is a handle to change it later from any callback. They use only the public
//! API of `yoru-core` and `yoru`, and have no shader of their own.
//!
//! # A first program
//!
//! Glass shows what is behind it, so this puts a circle under a panel. The button on the panel
//! counts its clicks:
//!
//! ```no_run
//! use yoru::{
//!     App,
//!     raw_elements::frame::Frame,
//!     utils::{Color, Size, Vec2},
//! };
//! use yoru_glass::{GlassButton, GlassPanel};
//!
//! fn main() -> Result<(), Box<dyn std::error::Error>> {
//!     let mut app = App::new().set_app_title("Glass");
//!
//!     app.setup(|ui| {
//!         ui.frame(
//!             Frame::new(Size::Px(240.0), Size::Px(240.0), Color::hex(0xFFB454))
//!                 .circle()
//!                 .at(Vec2::new(40.0, 40.0)),
//!         );
//!
//!         GlassPanel::new(Size::Px(300.0), Size::Px(160.0))
//!             .at(Vec2::new(140.0, 120.0))
//!             .build(ui, |ui| {
//!                 let mut count = 0;
//!                 let button = GlassButton::new("Click me", 180.0, 44.0)
//!                     .at(Vec2::new(60.0, 58.0))
//!                     .build(ui);
//!                 let label = button.clone();
//!                 button.set_on_click(ui, move |ui| {
//!                     count += 1;
//!                     label.set_text(ui, &format!("Clicked {count} times"));
//!                 });
//!             });
//!     });
//!
//!     app.run()
//! }
//! ```
//!
//! # Widgets
//!
//! - **Controls:** [`GlassButton`], [`GlassToggle`], [`GlassSlider`], [`GlassCheckbox`],
//!   [`GlassRadioGroup`], [`GlassTabBar`] and [`GlassTabs`].
//! - **Inputs and pickers:** [`GlassTextInput`], [`GlassPasswordInput`], [`GlassNumberInput`],
//!   [`GlassDropdown`], [`GlassComboBox`], [`GlassDatePicker`] and [`GlassColorPicker`].
//! - **Surfaces and popups:** [`GlassPanel`], [`GlassCollapsible`], [`GlassSplitter`],
//!   [`GlassScrollArea`], [`GlassModal`], [`GlassPopover`] and [`GlassTooltip`].
//! - **Menus and the window:** [`GlassMenu`], [`GlassMenuBar`] and [`GlassTitleBar`].
//! - **Data and text:** [`GlassTable`], [`GlassTreeView`], [`GlassVirtualList`], [`GlassText`]
//!   and, with the `markdown` feature, `GlassMarkdown`.
//! - **Feedback:** [`GlassToasts`], [`GlassProgressBar`] and [`GlassSpinner`].
//! - **[`GlassLoupe`]:** a magnifying glass that can be dragged around.
//!
//! Shapes, images, canvases, hover areas, plain panels and plain text have no glass look. They are
//! the ones of `yoru`, here under `Plain` names such as [`PlainRect`] and [`PlainImage`]. All of
//! `yoru` itself is also [`yoru_std`].
//!
//! # Layers
//!
//! Glass sees only the layers **below** its own, see [`Backdrop`](yoru_core::utils::Backdrop). A
//! widget sits one layer above its parent, so it sees what the parent drew. Widgets built inside a
//! [`GlassPanel`] or [`GlassModal`] are tinted only, with no backdrop of their own. Give one a
//! higher `layer` to see its siblings too. Each layer with glass in it adds a render pass.
//!
//! # Looks
//!
//! A `style` given to a widget changes that one. It is a [`GlassStyle`]:
//!
//! ```
//! # use yoru_glass::{GlassSlider, GlassStyle};
//! # fn demo(ui: &mut yoru::Ui) {
//! let volume = GlassSlider::new(240.0)
//!     .style(GlassStyle {
//!         radius: 8,
//!         ..GlassStyle::default()
//!     })
//!     .build(ui);
//! # }
//! ```
//!
//! Many widgets change at once through a shared look. What is built on a widget of `yoru`, such as
//! [`GlassTextInput`], gives the handle of that one: wrap it in [`AsGlass`] for it to take a
//! [`GlassStyle`].
//!
//! ```
//! # use yoru_glass::{AsGlass, GlassButton, GlassStyle, GlassTextInput};
//! # fn demo(ui: &mut yoru::Ui) -> Result<(), yoru::UiError> {
//! let save = GlassButton::new("Save", 100.0, 40.0).build(ui);
//! let name = GlassTextInput::new(240.0).build(ui);
//!
//! let look = ui.create_shared();
//! look.attach_widget(ui, &save)?;
//! look.attach_widget(ui, &AsGlass(name))?;
//! look.set_value(ui, GlassStyle { radius: 8, ..GlassStyle::default() })?;
//! # Ok(())
//! # }
//! ```
//!
//! # Theme
//!
//! Glass has a theme of its own, apart from the one of `yoru`: [`GlobalGlassTheme::set_theme`]
//! takes a [`GlassTheme`], which is `light()` (the default), `dark()`, `frosted()`, `clear()` or
//! your own, with colors named by [`GlassColor`].
//!
//! ```
//! use yoru::{utils::Color, widgets::Widget};
//! use yoru_glass::{GlassColor, GlassTheme, GlobalGlassTheme};
//!
//! GlobalGlassTheme::set_theme(
//!     GlassTheme::dark().color(GlassColor::Accent.on(Widget::Slider), Color::hex(0x2F9E5B)),
//! );
//! ```
//!
//! Colors change at once in every window. Opacity, blur, shine, rim and shadow are taken when a
//! widget is built, so set the theme first.
//!
//! # Features
//!
//! | Feature | Default | What it adds |
//! |---|---|---|
//! | `icons` | yes | The `Icon` enum, and icons on buttons |
//! | `markdown` | yes | `GlassMarkdown` |
//! | `headless` | yes | Screenshots and input without a window |
//! | `clipboard-image` | yes | Images on the clipboard |
//! | `thread-pool` | no | Image uploads on a thread of their own |
//! | `tray` | no | An icon in the system tray, with `Ui::set_tray` |
//! | `accessibility` | no | A screen reader tree you build yourself, with `Ui::access` |
//! | `profile` | no | The CPU time of each part of a frame |
//!
//! # Where to look next
//!
//! - The `studio` example shows every widget with its source:
//!   `cargo run --release -p yoru-glass --example studio --features profile`.
//! - The examples `basic` and `more` are smaller.
//! - The [book](https://yoru-gui.dev/book/widgets/glass.html) has a chapter on glass.
//!
//! # Platforms
//!
//! Linux (Wayland and X11, with a Vulkan driver), Windows 11 and macOS. macOS support is new, and
//! has not been run on a Mac yet.

#[macro_use]
mod common;
mod button;
mod check;
mod collapsible;
mod colors;
mod combo_box;
mod date_picker;
mod dropdown;
mod loupe;
mod menu;
mod menu_bar;
mod modal;
mod number_input;
mod panel;
mod plain;
mod popover;
mod popup;
mod progress;
mod slider;
mod spinner;
mod style;
mod tab_bar;
#[cfg(test)]
mod test;
mod text_input;
mod theme;
mod title_bar;
mod toast;
mod toggle;
mod tooltip;
mod wrapped;

pub use button::{GlassButton, GlassButtonHandle};
pub use check::{GlassCheckbox, GlassCheckboxHandle, GlassRadioGroup, GlassRadioGroupHandle};
pub use collapsible::{GlassCollapsible, GlassCollapsibleHandle};
pub use colors::GlassColor;
pub use combo_box::{GlassComboBox, GlassComboBoxHandle};
pub use date_picker::{GlassDatePicker, GlassDatePickerHandle};
pub use dropdown::{GlassDropdown, GlassDropdownHandle};
pub use loupe::GlassLoupe;
pub use menu::{GlassMenu, GlassMenuHandle};
pub use menu_bar::{GlassMenuBar, GlassMenuBarHandle};
pub use modal::{GlassModal, GlassModalHandle};
pub use number_input::{GlassNumberInput, GlassNumberInputHandle};
pub use panel::GlassPanel;
pub use plain::*;
pub use popover::{GlassPopover, GlassPopoverHandle};
pub use progress::{GlassProgressBar, GlassProgressBarHandle};
pub use slider::{GlassSlider, GlassSliderHandle};
pub use spinner::GlassSpinner;
pub use style::GlassStyle;
pub use tab_bar::{GlassTabBar, GlassTabBarHandle, GlassTabs, GlassTabsHandle};
pub use text_input::GlassTextInput;
pub use theme::{GlassTheme, GlobalGlassTheme};
pub use title_bar::{GlassTitleBar, GlassTitleBarHandle};
pub use toast::GlassToasts;
pub use toggle::{GlassToggle, GlassToggleHandle};
pub use tooltip::{GlassTooltip, GlassTooltipHandle};
#[cfg(feature = "markdown")]
pub use wrapped::GlassMarkdown;
pub use wrapped::{
    GlassColorPicker, GlassPasswordInput, GlassScrollArea, GlassSplitter, GlassTable, GlassText,
    GlassTreeView, GlassVirtualList,
};

pub use yoru as yoru_std;

macro_rules! styled {
    ($($handle:ident: $style:ident),* $(,)?) => {$(
        impl yoru_core::Styled for $handle {
            type Style = $style;

            fn node(&self) -> Option<yoru_core::NodeId> {
                Some(self.root.id)
            }

            fn apply(&self, ui: &mut yoru_core::Ui, style: &$style) {
                self.set_style(ui, style.clone());
            }
        }
    )*};
}

// the handles that `Shared::attach_widget` takes. Their files see to `root`
styled!(
    GlassButtonHandle: GlassStyle,
    GlassCheckboxHandle: GlassStyle,
    GlassRadioGroupHandle: GlassStyle,
    GlassCollapsibleHandle: GlassStyle,
    GlassComboBoxHandle: GlassStyle,
    GlassDatePickerHandle: GlassStyle,
    GlassDropdownHandle: GlassStyle,
    GlassMenuBarHandle: GlassStyle,
    GlassModalHandle: GlassStyle,
    GlassNumberInputHandle: GlassStyle,
    GlassPopoverHandle: GlassStyle,
    GlassProgressBarHandle: GlassStyle,
    GlassSliderHandle: GlassStyle,
    GlassTabBarHandle: GlassStyle,
    GlassTabsHandle: GlassStyle,
    GlassTitleBarHandle: GlassStyle,
    GlassToggleHandle: GlassStyle,
);

impl yoru_core::Styled for GlassTooltipHandle {
    type Style = GlassStyle;

    fn node(&self) -> Option<yoru_core::NodeId> {
        Some(self.target())
    }

    fn apply(&self, ui: &mut yoru_core::Ui, style: &GlassStyle) {
        self.set_style(ui, *style);
    }
}

impl yoru_core::Styled for GlassMenuHandle {
    type Style = GlassStyle;

    fn node(&self) -> Option<yoru_core::NodeId> {
        None
    }

    fn apply(&self, _: &mut yoru_core::Ui, style: &GlassStyle) {
        self.set_style(*style);
    }
}

/// Gives a `GlassStyle` to what `yoru` has the handle of, for `Shared::attach_widget`. Without it
/// such a handle takes the style of `yoru`.
///
/// ```
/// # use yoru_glass::{AsGlass, GlassStyle, GlassTextInput};
/// # fn demo(ui: &mut yoru_core::Ui) -> Result<(), yoru_core::UiError> {
/// let fields = ui.create_shared();
/// let name = GlassTextInput::new(240.0).build(ui);
/// fields.attach_widget(ui, &AsGlass(name))?;
/// fields.set_value(ui, GlassStyle::default())?;
/// # Ok(())
/// # }
/// ```
#[derive(Clone)]
pub struct AsGlass<H>(pub H);

// a panel, and what is built on the widgets of `yoru`
macro_rules! as_glass {
    ($($(#[$meta:meta])? $handle:ty: $widget:ident, $node:ident),* $(,)?) => {$(
        $(#[$meta])?
        impl yoru_core::Styled for AsGlass<$handle> {
            type Style = GlassStyle;

            fn node(&self) -> Option<yoru_core::NodeId> {
                Some(self.0.$node.into())
            }

            fn apply(&self, ui: &mut yoru_core::Ui, style: &GlassStyle) {
                $widget::set_style(ui, &self.0, *style);
            }
        }
    )*};
}

as_glass!(
    yoru::widgets::ColorPickerHandle: GlassColorPicker, root,
    yoru::widgets::SplitterHandle: GlassSplitter, root,
    yoru::widgets::TextInputHandle: GlassTextInput, root,
    yoru::widgets::TableHandle: GlassTable, root,
    #[cfg(feature = "markdown")]
    yoru::widgets::MarkdownHandle: GlassMarkdown, root,
    yoru::widgets::ScrollAreaHandle: GlassScrollArea, root,
    yoru::widgets::VirtualHandle: GlassVirtualList, list,
    yoru::widgets::TreeViewHandle: GlassTreeView, root,
);

impl yoru_core::Styled for AsGlass<yoru_core::FrameHandle> {
    type Style = GlassStyle;

    fn node(&self) -> Option<yoru_core::NodeId> {
        Some(self.0.into())
    }

    fn apply(&self, ui: &mut yoru_core::Ui, style: &GlassStyle) {
        GlassPanel::set_style(ui, self.0, *style);
    }
}

impl yoru_core::Styled for GlassToasts {
    type Style = GlassStyle;

    fn node(&self) -> Option<yoru_core::NodeId> {
        None
    }

    fn apply(&self, _: &mut yoru_core::Ui, style: &GlassStyle) {
        self.set_style(*style);
    }
}
