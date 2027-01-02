//! Ready-made controls.
//!
//! A widget is a builder that adds elements to a window. For example a `Button` is a box with a
//! text inside and a few handlers. The widgets here only use the public API, so you can make your
//! own the same way, see [`crate::raw_elements`].
//!
//! # Builders and handles
//!
//! Every widget is made in two steps. `Button::new("Save", 120.0, 36.0)` describes it, and
//! `.build(ui)` adds it to the window and gives you a handle. In between you can chain options:
//! `.at(..)` for a position, `.style(..)` for colors and sizes, and `.on_click(..)`, `.on_change(..)`
//! or similar for what happens. Inside a row, column or grid, the layout places the widget and
//! `.at` is not needed.
//!
//! Keep the handle if you want to change the widget later:
//!
//! ```
//! # use yoru::widgets::{Button, Slider, Text};
//! # fn demo(ui: &mut yoru::Ui) {
//! let volume = Slider::new(240.0).value(0.8).build(ui);
//! let save = Button::new("Save", 120.0, 36.0)
//!     .on_click(move |ui| volume.set_value(ui, 0.0))
//!     .build(ui);
//! save.set_text(ui, "Saved");
//!
//! // a plain `Text` returns the `TextHandle` of its element
//! let label = Text::new("hello").build(ui);
//! label.set_text(ui, "bye");
//! # }
//! ```
//!
//! A widget that holds other widgets, such as `Panel`, takes a closure that adds its children:
//! `.build(ui, |ui| { .. })`.
//!
//! The handle can also swap a callback later (`set_on_change` and the like). A callback may use its
//! own widget while it runs, and since it is `FnMut` it can keep its own counters.
//!
//! # The widgets
//!
//! Text and input: `Text`, `Markdown` (formatted text from Markdown, with the default `markdown` feature), `TextInput`, `PasswordInput`, `NumberInput`. Buttons and choices: `Button`, `Checkbox`,
//! `Toggle`, `RadioGroup`, `Dropdown`, `ComboBox` to search in the options, `DatePicker`, `Slider`, `ColorPicker`, `Tabs`. Display: `Image`, `Canvas`, `Rect` and the other shapes,
//! `ProgressBar`, `Spinner`, `Tooltip`, and `Toast` for short messages. Containers: `Panel`, `ScrollArea`,
//! `HoverArea`, `Collapsible` for content under a header that hides it, `Splitter` for two panes with a
//! draggable divider, and `VirtualList`, for long lists, which only builds the rows that are on
//! screen, and `Table`, the same with columns to sort and resize. Over the rest: `Modal` for a card that takes all the input, `Popover` for any content under a button, and `Menu` for a list that
//! opens at the pointer or under a node. `MenuBar` is the row of menus of an app, and `TreeView` a
//! list of things in things, such as folders. `TitleBar` is for a window without decorations.

macro_rules! frame_methods {
    () => {
        /// The offset inside a parent frame. Parent layouts place their children themselves.
        pub fn at(mut self, offset: impl Into<$crate::utils::Vec2>) -> Self {
            self.frame = self.frame.at(offset);
            self
        }

        pub fn visible(mut self, visible: bool) -> Self {
            self.frame = self.frame.visible(visible);
            self
        }

        /// The mouse cursor shown over it and its children.
        pub fn change_cursor(mut self, cursor: $crate::utils::Cursor) -> Self {
            self.frame.cursor = Some(cursor);
            self
        }

        pub fn border(mut self, width: f32, color: $crate::utils::Color) -> Self {
            self.frame = self.frame.border(width, color);
            self
        }

        /// A soft copy of the shape under it, moved by `offset`.
        pub fn shadow(
            mut self,
            offset: impl Into<$crate::utils::Vec2>,
            blur: f32,
            color: $crate::utils::Color,
        ) -> Self {
            self.frame = self.frame.shadow(offset, blur, color);
            self
        }

        /// Shows what is behind it, blurred or bent like by glass, under its color. See `Backdrop`.
        ///
        /// ```
        /// # use yoru::{widgets::Rect, utils::{Backdrop, Color, Size}};
        /// # fn demo(ui: &mut yoru::Ui) {
        /// Rect::new(Size::Fill, Size::Px(56.0), Color::rgba(20, 20, 30, 120))
        ///     .layer(1)
        ///     .backdrop(Backdrop::blur(24.0))
        ///     .build(ui);
        /// # }
        /// ```
        pub fn backdrop(mut self, backdrop: $crate::utils::Backdrop) -> Self {
            self.frame = self.frame.backdrop(backdrop);
            self
        }

        /// Fades from the color to `to`, `angle` in degrees.
        pub fn gradient(mut self, to: $crate::utils::Color, angle: f32) -> Self {
            self.frame = self.frame.gradient(to, angle);
            self
        }

        /// Another color on the way, `at` from 0 to 1.
        pub fn gradient_stop(mut self, at: f32, color: $crate::utils::Color) -> Self {
            self.frame = self.frame.gradient_stop(at, color);
            self
        }

        /// ```
        /// # use yoru::{widgets::Rect, utils::{Color, Size}};
        /// # fn demo(ui: &mut yoru::Ui) {
        /// Rect::new(Size::Px(100.0), Size::Px(100.0), Color::hex(0xFFB454))
        ///     .on_click(|_| println!("clicked"))
        ///     .build(ui);
        /// # }
        /// ```
        pub fn on_click<F: FnMut(&mut $crate::Ui) + 'static>(mut self, mut f: F) -> Self {
            self.frame.set_on_click(move |ui, _| f(ui));
            self
        }

        /// Whether it keeps the clicks, hover and drags it does not take from what is behind it,
        /// its parent included. On by default.
        pub fn block_under(mut self, block: bool) -> Self {
            self.frame = self.frame.block_under(block);
            self
        }

        /// How many layers above its parent it draws.
        pub fn layer(mut self, layer: u16) -> Self {
            self.frame.geometry.layer = layer;
            self
        }

        /// The mouse came over it:
        ///
        /// ```
        /// # use yoru::{widgets::Rect, utils::{Color, Size}};
        /// # fn demo(ui: &mut yoru::Ui) {
        /// Rect::new(Size::Px(100.0), Size::Px(100.0), Color::hex(0xFFB454))
        ///     .on_hover(|_| println!("over"))
        ///     .build(ui);
        /// # }
        /// ```
        pub fn on_hover<F: FnMut(&mut $crate::Ui) + 'static>(mut self, mut f: F) -> Self {
            self.frame.add_on_hover(move |ui, _| f(ui));
            self
        }

        /// The mouse left it:
        ///
        /// ```
        /// # use yoru::{widgets::Rect, utils::{Color, Size}};
        /// # fn demo(ui: &mut yoru::Ui) {
        /// Rect::new(Size::Px(100.0), Size::Px(100.0), Color::hex(0xFFB454))
        ///     .on_leave(|_| println!("gone"))
        ///     .build(ui);
        /// # }
        /// ```
        pub fn on_leave<F: FnMut(&mut $crate::Ui) + 'static>(mut self, mut f: F) -> Self {
            self.frame.add_on_leave(move |ui, _| f(ui));
            self
        }

        /// Mouse movement over it.
        ///
        /// Where the mouse is, as a share of the size:
        ///
        /// ```
        /// # use yoru::{widgets::Rect, utils::{Color, Size}};
        /// # fn demo(ui: &mut yoru::Ui) {
        /// Rect::new(Size::Px(100.0), Size::Px(100.0), Color::hex(0xFFB454))
        ///     .on_move(|_, pointer| println!("{:?}", pointer.normalized().get()))
        ///     .build(ui);
        /// # }
        /// ```
        pub fn on_move<F>(mut self, mut f: F) -> Self
        where
            F: FnMut(&mut $crate::Ui, &$crate::input::Pointer) + 'static,
        {
            self.frame.set_on_move(move |ui, _, pointer| f(ui, pointer));
            self
        }

        /// ```
        /// # use yoru::{widgets::Rect, utils::{Color, Size}, input::DragPhase};
        /// # fn demo(ui: &mut yoru::Ui) {
        /// Rect::new(Size::Px(100.0), Size::Px(100.0), Color::hex(0xFFB454))
        ///     .on_drag(|_, drag| {
        ///         if drag.phase == DragPhase::End {
        ///             println!("moved by {:?}", drag.total.get());
        ///         }
        ///     })
        ///     .build(ui);
        /// # }
        /// ```
        pub fn on_drag<F>(mut self, mut f: F) -> Self
        where
            F: FnMut(&mut $crate::Ui, &$crate::input::Drag) + 'static,
        {
            self.frame.set_on_drag(move |ui, _, drag| f(ui, drag));
            self
        }

        /// Gets the wheel amount. Returning false passes it on to what is behind.
        ///
        /// Return false to pass the wheel on to what is behind:
        ///
        /// ```
        /// # use yoru::{widgets::Rect, utils::{Color, Size}};
        /// # fn demo(ui: &mut yoru::Ui) {
        /// Rect::new(Size::Px(100.0), Size::Px(100.0), Color::hex(0xFFB454))
        ///     .on_wheel(|_, dy| {
        ///         println!("{dy}");
        ///         true
        ///     })
        ///     .build(ui);
        /// # }
        /// ```
        pub fn on_wheel<F: FnMut(&mut $crate::Ui, f32) -> bool + 'static>(mut self, f: F) -> Self {
            self.frame.set_on_wheel(f);
            self
        }

        /// A pinch on a touchpad, see `Pinch`. Returning false passes it on to what is behind.
        ///
        /// Zooming around the pointer:
        ///
        /// ```
        /// # use yoru::{widgets::Rect, utils::{Color, Size}};
        /// # fn demo(ui: &mut yoru::Ui) {
        /// Rect::new(Size::Px(100.0), Size::Px(100.0), Color::hex(0xFFB454))
        ///     .on_pinch(|ui, id, pinch| {
        ///         if let Some(mut frame) = ui.frame_mut(id) {
        ///             let size = pinch.size * pinch.scale;
        ///             frame.geometry.width = Size::Px(size.x());
        ///             frame.geometry.height = Size::Px(size.y());
        ///             let offset = frame.geometry.offset;
        ///             frame.geometry.offset = offset + pinch.local * (1.0 - pinch.scale);
        ///         }
        ///         true
        ///     })
        ///     .build(ui);
        /// # }
        /// ```
        pub fn on_pinch<F>(mut self, f: F) -> Self
        where
            F: FnMut(&mut $crate::Ui, $crate::NodeId, &$crate::input::Pinch) -> bool + 'static,
        {
            self.frame.set_on_pinch(f);
            self
        }

        /// Raw scrolls, pinches, rotations and other touchpad gestures, see `TouchpadEvent`.
        ///
        /// ```
        /// # use yoru::{widgets::Rect, utils::{Color, Size}, input::TouchpadKind};
        /// # fn demo(ui: &mut yoru::Ui) {
        /// Rect::new(Size::Px(100.0), Size::Px(100.0), Color::hex(0xFFB454))
        ///     .on_touchpad(|_, _, event| {
        ///         if let TouchpadKind::Rotate { degrees } = event.kind {
        ///             println!("{:?}: turned by {degrees}", event.phase);
        ///         }
        ///     })
        ///     .build(ui);
        /// # }
        /// ```
        pub fn on_touchpad<F>(mut self, f: F) -> Self
        where
            F: FnMut(&mut $crate::Ui, $crate::NodeId, &$crate::input::TouchpadEvent) + 'static,
        {
            self.frame.set_on_touchpad(f);
            self
        }

        /// Raw presses, releases, moves and wheel, see `MouseEvent`.
        ///
        /// Every button, moves and the wheel:
        ///
        /// ```
        /// # use yoru::{widgets::Rect, utils::{Color, Size}, input::MouseKind};
        /// # fn demo(ui: &mut yoru::Ui) {
        /// Rect::new(Size::Px(100.0), Size::Px(100.0), Color::hex(0xFFB454))
        ///     .on_mouse(|_, _, event| {
        ///         if let MouseKind::Press(button) = event.kind {
        ///             println!("{button:?} at {:?}", event.local.get());
        ///         }
        ///     })
        ///     .build(ui);
        /// # }
        /// ```
        pub fn on_mouse<
            F: FnMut(&mut $crate::Ui, $crate::NodeId, &$crate::input::MouseEvent) + 'static,
        >(
            mut self,
            f: F,
        ) -> Self {
            self.frame.set_on_mouse(f);
            self
        }

        /// Whether a click gives it the focus, which key events go to.
        pub fn focus_on_click(mut self, focus: bool) -> Self {
            self.frame.focus_on_click = focus;
            self
        }

        pub fn stay_focused_on_escape(mut self, stay: bool) -> Self {
            self.frame.escape = !stay;
            self
        }

        /// Key events while it has the focus.
        ///
        /// Keys arrive while it has the focus:
        ///
        /// ```
        /// # use yoru::{widgets::Rect, utils::{Color, Size}, input::{ElementState, Key, NamedKey}};
        /// # fn demo(ui: &mut yoru::Ui) {
        /// Rect::new(Size::Px(100.0), Size::Px(100.0), Color::hex(0xFFB454))
        ///     .focus_on_click(true)
        ///     .on_key(|_, _, event| {
        ///         if event.state == ElementState::Pressed && event.logical_key == Key::Named(NamedKey::Enter) {
        ///             println!("enter");
        ///         }
        ///     })
        ///     .build(ui);
        /// # }
        /// ```
        pub fn on_key<F>(mut self, f: F) -> Self
        where
            F: FnMut(&mut $crate::Ui, $crate::NodeId, &$crate::input::KeyEvent) + 'static,
        {
            self.frame.set_on_key(f);
            self
        }

        /// The frame it would build, to change or add by hand.
        pub fn into_frame(self) -> $crate::raw_elements::frame::Frame {
            self.frame
        }
    };
}

macro_rules! rounded_methods {
    () => {
        pub fn radius(mut self, radius: u32) -> Self {
            self.frame = self.frame.radius(radius);
            self
        }

        /// A radius for each corner, clockwise from the top left.
        pub fn corners(
            mut self,
            top_left: u32,
            top_right: u32,
            bottom_right: u32,
            bottom_left: u32,
        ) -> Self {
            self.frame = self
                .frame
                .corners(top_left, top_right, bottom_right, bottom_left);
            self
        }

        /// Rounds it as far as it goes.
        pub fn circle(mut self) -> Self {
            self.frame = self.frame.circle();
            self
        }
    };
}

#[macro_use]
mod common;
mod button;
mod canvas;
mod checkbox;
mod collapsible;
mod color_picker;
mod combo_box;
#[cfg(test)]
mod core_test;
mod date_picker;
mod dropdown;
mod hover_area;
mod image;
#[cfg(feature = "markdown")]
mod markdown;
mod menu;
mod menu_bar;
mod modal;
pub(crate) mod motion;
mod number_input;
mod panel;
mod password_input;
mod popover;
pub(crate) mod progress_bar;
mod radio;
mod scroll_area;
mod shapes;
mod slider;
mod spinner;
mod splitter;
#[cfg(feature = "svg")]
mod svg;
mod table;
mod tabs;
#[cfg(test)]
mod test;
mod text;
mod text_input;
mod theme;
mod title_bar;
mod toast;
mod toggle;
pub(crate) mod tooltip;
mod tree_view;
mod virtual_list;
#[cfg(feature = "markdown")]
pub use markdown::{Markdown, MarkdownHandle, MarkdownImage, MarkdownStyle};
#[cfg(feature = "svg")]
pub use svg::Svg;
pub use {
    button::*,
    canvas::*,
    checkbox::*,
    collapsible::{Collapsible, CollapsibleHandle, CollapsibleStyle},
    color_picker::{ColorPicker, ColorPickerHandle, ColorPickerStyle},
    combo_box::{ComboBox, ComboBoxHandle, ComboBoxStyle},
    date_picker::{Date, DatePicker, DatePickerHandle, DatePickerStyle},
    dropdown::{Dropdown, DropdownHandle, DropdownStyle},
    hover_area::*,
    image::*,
    menu::{Menu, MenuHandle, MenuStyle},
    menu_bar::{MenuBar, MenuBarHandle, MenuBarStyle},
    modal::{Modal, ModalHandle, ModalStyle},
    number_input::{NumberInput, NumberInputHandle, NumberInputStyle},
    panel::*,
    password_input::*,
    popover::{Popover, PopoverHandle, PopoverStyle},
    progress_bar::*,
    radio::{RadioGroup, RadioGroupHandle, RadioStyle},
    scroll_area::*,
    shapes::*,
    slider::*,
    spinner::{Spinner, SpinnerHandle, SpinnerStyle},
    splitter::{Splitter, SplitterHandle, SplitterStyle},
    table::{Table, TableHandle, TableSort, TableStyle},
    tabs::*,
    text::*,
    text_input::*,
    theme::{ACCENT, ACCENT_HOVER, GlobalWidgetTheme, ON_ACCENT, Widget, WidgetColor, WidgetTheme},
    title_bar::*,
    toast::{Toast, ToastHandle, ToastStyle},
    toggle::*,
    tooltip::{Tooltip, TooltipHandle, TooltipStyle},
    tree_view::{TreeView, TreeViewHandle, TreeViewStyle},
    virtual_list::*,
};

macro_rules! styled {
    ($($(#[$meta:meta])? $handle:ident: $style:ident, $node:ident);* $(;)?) => {$(
        $(#[$meta])?
        impl yoru_core::Styled for $handle {
            type Style = $style;

            fn node(&self) -> Option<yoru_core::NodeId> {
                Some(self.$node.into())
            }

            fn apply(&self, ui: &mut yoru_core::Ui, style: &$style) {
                self.set_style(ui, style.clone());
            }
        }
    )*};
}

// the handles that `Shared::attach_widget` takes
styled!(
    ButtonHandle: ButtonStyle, root;
    CheckboxHandle: CheckboxStyle, root;
    CollapsibleHandle: CollapsibleStyle, root;
    ColorPickerHandle: ColorPickerStyle, root;
    ComboBoxHandle: ComboBoxStyle, root;
    DatePickerHandle: DatePickerStyle, root;
    DropdownHandle: DropdownStyle, root;
    #[cfg(feature = "markdown")]
    MarkdownHandle: MarkdownStyle, root;
    HoverAreaHandle: HoverAreaStyle, root;
    MenuBarHandle: MenuBarStyle, root;
    ModalHandle: ModalStyle, root;
    NumberInputHandle: NumberInputStyle, root;
    PopoverHandle: PopoverStyle, card;
    ProgressHandle: ProgressBarStyle, bar;
    RadioGroupHandle: RadioStyle, root;
    SliderHandle: SliderStyle, root;
    SpinnerHandle: SpinnerStyle, root;
    SplitterHandle: SplitterStyle, root;
    TableHandle: TableStyle, root;
    TabsHandle: TabsStyle, root;
    TextInputHandle: TextInputStyle, root;
    TitleBarHandle: TitleBarStyle, root;
    ToastHandle: ToastStyle, root;
    ToggleHandle: ToggleStyle, root;
    TreeViewHandle: TreeViewStyle, root;
    VirtualHandle: VirtualListStyle, list;
);

impl yoru_core::Styled for TooltipHandle {
    type Style = TooltipStyle;

    fn node(&self) -> Option<yoru_core::NodeId> {
        Some(self.target())
    }

    fn apply(&self, ui: &mut yoru_core::Ui, style: &TooltipStyle) {
        self.set_style(ui, *style);
    }
}

impl yoru_core::Styled for MenuHandle {
    type Style = MenuStyle;

    fn node(&self) -> Option<yoru_core::NodeId> {
        None
    }

    fn apply(&self, ui: &mut yoru_core::Ui, style: &MenuStyle) {
        self.set_style(ui, *style);
    }
}
