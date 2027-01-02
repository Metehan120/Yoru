//! Glass widgets for Yoru: see-through surfaces that blur and bend what is behind them.
//!
//! Glass sees only the layers below its own, see [`Backdrop`](yoru_core::utils::Backdrop). The
//! widgets here sit one layer above their parent unless given another `layer`.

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
