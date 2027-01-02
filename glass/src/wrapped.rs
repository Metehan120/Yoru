//! The widgets of `yoru` on glass, built like the other glass widgets. Each one passes what it is
//! told on to the widget of `yoru` in it, and gives back that widget's handle.

use crate::colors;
use std::{cell::Cell, rc::Rc};
use yoru::widgets::Widget;
use yoru_core::FrameHandle;
use yoru_core::TextHandle;

use yoru::widgets::{
    ColorPicker, ColorPickerHandle, ColorPickerStyle, PasswordInput, ScrollArea, ScrollAreaHandle,
    Splitter, SplitterHandle, SplitterStyle, Table, TableHandle, TableSort, TableStyle, Text,
    TextInputHandle, TextInputStyle, VirtualHandle, VirtualList,
};
#[cfg(feature = "markdown")]
use yoru::widgets::{Markdown, MarkdownHandle, MarkdownImage, MarkdownStyle};
use yoru_core::{
    NodeId, Ui,
    input::{KeyEvent, MouseEvent},
    layout::{Padding, StackLayout},
    utils::{Color, Cursor, Font, Size, Span, TextAlign, Vec2, Weight, Wrap},
};

use crate::{GlassPanel, GlassStyle, panel::flatten};

const HEIGHT: f32 = 40.0;

/// Builder methods that go to the builder of `yoru` in `$inner`.
macro_rules! forward {
    ($inner:ident: $($(#[$doc:meta])* $name:ident($($arg:ident: $ty:ty),*);)*) => {$(
        $(#[$doc])*
        pub fn $name(mut self, $($arg: $ty),*) -> Self {
            self.$inner = self.$inner.$name($($arg),*);
            self
        }
    )*};
}

/// The glass of a field to type in, unless it is given another.
pub(crate) fn field_glass(kind: Widget) -> GlassStyle {
    GlassStyle {
        radius: (HEIGHT / 2.0) as u32,
        ..GlassStyle::of(kind)
    }
}

/// Gives a built field another look.
pub(crate) fn restyle_field(ui: &mut Ui, kind: Widget, input: &TextInputHandle, glass: GlassStyle) {
    input.set_style(ui, field(kind, &glass));
    if let Some(mut frame) = input.root.get_mut(ui)
        && frame.backdrop.is_some()
    {
        frame.backdrop = Some(Box::new(glass.backdrop));
    }
}

/// The look of a field of this glass. A field has no shadow or sheen.
pub(crate) fn field(kind: Widget, glass: &GlassStyle) -> TextInputStyle {
    let base = TextInputStyle::default();
    TextInputStyle {
        background: glass.tint,
        border_color: glass.rim,
        border_width: glass.rim_width,
        radius: glass.radius,
        height: HEIGHT,
        padding: 16.0,
        text: colors::text(kind),
        caret: colors::text(kind),
        placeholder: colors::faint(kind, 140),
        focus: colors::focus(kind),
        selection: colors::accent(kind).alpha(110),
        ..base
    }
}

/// The callbacks of a field hold its widget, which holds the field. They are let go once `root` is
/// removed, or neither would ever be freed.
pub(crate) fn unhook(
    ui: &mut Ui,
    root: NodeId,
    input: TextInputHandle,
    mut gone: impl FnMut(&mut Ui) + 'static,
) {
    let hook = Rc::new(Cell::new(None));
    let own = hook.clone();
    hook.set(Some(ui.add_on_layout(move |ui| {
        if ui.is_stale(root) {
            input.set_on_change(|_, _| {});
            input.set_on_submit(|_, _| {});
            input.set_on_focus(|_, _| {});
            gone(ui);
            if let Some(hook) = own.get() {
                ui.remove_on_layout(hook);
            }
        }
    })));
}

/// Glass sees only what is in lower layers.
pub(crate) fn raise(ui: &mut Ui, id: FrameHandle) {
    if let Some(mut frame) = id.get_mut(ui) {
        frame.geometry.layer = 1;
    }
}

/// A glass field that hides what is typed.
///
/// ```
/// # use yoru_glass::GlassPasswordInput;
/// # fn demo(ui: &mut yoru_core::Ui) {
/// GlassPasswordInput::new(240.0).placeholder("Password").build(ui);
/// # }
/// ```
pub struct GlassPasswordInput {
    input: PasswordInput,
    style: Option<GlassStyle>,
}

impl GlassPasswordInput {
    pub fn new(width: f32) -> Self {
        Self {
            input: PasswordInput::new(width),
            style: None,
        }
    }

    style_builder!(
        /// The look of the field.
    );

    forward! { input:
        placeholder(placeholder: &str);
        clear_on_submit(clear: bool);
        at(offset: impl Into<Vec2>);
        visible(visible: bool);
        on_mouse(f: impl FnMut(&mut Ui, NodeId, &MouseEvent) + 'static);
        on_key(f: impl FnMut(&mut Ui, NodeId, &KeyEvent) + 'static);
        focus_on_click(focus: bool);
        stay_focused_on_escape(stay: bool);
        change_cursor(cursor: Cursor);
        on_change(f: impl FnMut(&mut Ui, &str) + 'static);
        on_submit(f: impl FnMut(&mut Ui, &str) + 'static);
    }

    pub fn build(self, ui: &mut Ui) -> TextInputHandle {
        let glass = self.style.unwrap_or_else(|| field_glass(Widget::TextInput));
        let handle = self
            .input
            .style(field(Widget::TextInput, &glass))
            .backdrop(glass.backdrop)
            .build(ui);
        raise(ui, handle.root);
        colors::ringed(ui, handle.root.id);
        handle
    }
}

/// A `Table` of `yoru` on glass.
///
/// ```
/// # use yoru_core::utils::Size;
/// # use yoru_glass::GlassTable;
/// # fn demo(ui: &mut yoru_core::Ui) {
/// GlassTable::new(Size::Px(300.0), Size::Px(200.0))
///     .column("Name", 200.0)
///     .count(10)
///     .build(ui);
/// # }
/// ```
pub struct GlassTable {
    table: Table,
}

impl GlassTable {
    pub fn new(width: Size, height: Size) -> Self {
        Self {
            table: Table::new(width, height),
        }
    }

    forward! { table:
        /// Adds a column to the right of the others.
        column(title: impl Into<String>, width: f32);
        count(count: usize);
        at(offset: impl Into<Vec2>);
        visible(visible: bool);
        /// Builds what is in a cell, given its row and column.
        cell(f: impl FnMut(&mut Ui, usize, usize) + 'static);
        /// Makes the headers sort.
        on_sort(f: impl FnMut(&mut Ui, TableSort) + 'static);
        /// Makes the rows selectable.
        on_select(f: impl FnMut(&mut Ui, usize) + 'static);
    }

    pub fn build(self, ui: &mut Ui) -> TableHandle {
        let glass = GlassStyle::of(Widget::Table);
        let clear = Color::TRANSPARENT;
        let hover = colors::highlight(Widget::Table, 35);
        let faint = colors::faint(Widget::Table, 170);
        let accent = colors::accent(Widget::Table);
        let style = TableStyle {
            background: colors::tint(Widget::Table, 70),
            header: colors::highlight(Widget::Table, 25),
            header_hover: hover,
            stripe: clear,
            hover,
            selected: colors::highlight(Widget::Table, 55),
            header_text: faint,
            arrow: faint,
            divider: colors::highlight(Widget::Table, 40),
            divider_hover: accent,
            border_color: glass.rim,
            border_width: glass.rim_width,
            radius: 16,
            ..TableStyle::default()
        };
        let handle = self.table.style(style).backdrop(glass.backdrop).build(ui);
        raise(ui, handle.root);
        colors::ringed(ui, handle.root.id);
        handle
    }
}

/// A `ColorPicker` of `yoru` on a panel of glass.
///
/// ```
/// # use yoru_glass::GlassColorPicker;
/// # fn demo(ui: &mut yoru_core::Ui) {
/// GlassColorPicker::new(220.0).at((20.0, 20.0)).build(ui);
/// # }
/// ```
pub struct GlassColorPicker {
    picker: ColorPicker,
    at: Vec2,
    visible: bool,
}

impl GlassColorPicker {
    /// The width of the picker, without the panel around it.
    pub fn new(width: f32) -> Self {
        Self {
            picker: ColorPicker::new(width),
            at: Vec2::ZERO,
            visible: true,
        }
    }

    forward! { picker:
        /// The color it starts with.
        value(color: Color);
        on_change(f: impl FnMut(&mut Ui, Color) + 'static);
    }

    /// Where the panel goes.
    pub fn at(mut self, offset: impl Into<Vec2>) -> Self {
        self.at = offset.into();
        self
    }

    pub fn visible(mut self, visible: bool) -> Self {
        self.visible = visible;
        self
    }

    pub fn build(self, ui: &mut Ui) -> ColorPickerHandle {
        let mut built = None;
        let panel = GlassPanel::new(Size::Auto, Size::Auto)
            .at(self.at)
            .visible(self.visible);
        panel.build(ui, |ui| {
            let padded = StackLayout::vertical(Size::Auto, Size::Auto).padding(16.0);
            let style = ColorPickerStyle {
                radius: 12,
                input: field(Widget::ColorPicker, &field_glass(Widget::ColorPicker)),
                ..ColorPickerStyle::default()
            };
            ui.stack(padded, |ui| {
                built = Some(self.picker.style(style).build(ui));
            });
        });
        built.expect("the panel builds what is in it at once")
    }
}

/// A `Splitter` of `yoru` with a divider for glass.
///
/// ```
/// # use yoru_core::utils::Size;
/// # use yoru_glass::GlassSplitter;
/// # fn demo(ui: &mut yoru_core::Ui) {
/// GlassSplitter::horizontal(Size::Px(400.0), Size::Px(200.0)).build(ui, |_| {}, |_| {});
/// # }
/// ```
pub struct GlassSplitter {
    splitter: Splitter,
}

impl GlassSplitter {
    pub fn horizontal(width: Size, height: Size) -> Self {
        Self {
            splitter: Splitter::horizontal(width, height),
        }
    }

    pub fn vertical(width: Size, height: Size) -> Self {
        Self {
            splitter: Splitter::vertical(width, height),
        }
    }

    forward! { splitter:
        first_size(size: f32);
        min_sizes(first: f32, second: f32);
        at(offset: impl Into<Vec2>);
        visible(visible: bool);
        on_resize(f: impl FnMut(&mut Ui, f32) + 'static);
    }

    pub fn build(
        self,
        ui: &mut Ui,
        first: impl FnOnce(&mut Ui),
        second: impl FnOnce(&mut Ui),
    ) -> SplitterHandle {
        let style = SplitterStyle {
            divider: colors::highlight(Widget::Splitter, 35),
            hover: colors::accent(Widget::Splitter),
            ..SplitterStyle::default()
        };
        self.splitter.style(style).build(ui, first, second)
    }
}

/// A `Text` of `yoru` in the text color of glass.
///
/// ```
/// # use yoru_glass::GlassText;
/// # fn demo(ui: &mut yoru_core::Ui) {
/// GlassText::new("Hello").font_size(24.0).bold().build(ui);
/// # }
/// ```
pub struct GlassText {
    text: Text,
}

impl GlassText {
    pub fn new(text: &str) -> Self {
        Self::glass(Text::new(text))
    }

    pub fn rich(spans: impl IntoIterator<Item = Span>) -> Self {
        Self::glass(Text::rich(spans))
    }

    fn glass(text: Text) -> Self {
        Self {
            text: text
                .color(colors::text(Widget::Text))
                .selection_color(colors::accent(Widget::Text).alpha(90)),
        }
    }

    forward! { text:
        weight(weight: Weight);
        bold();
        italic();
        underline();
        strikethrough();
        font_size(font_size: f32);
        font(font: Font);
        color(color: Color);
        letter_spacing(px: f32);
        line_height(line_height: f32);
        wrap(wrap: Wrap);
        max_lines(lines: u16);
        ellipsis();
        width(width: Size);
        height(height: Size);
        centered(center: bool);
        align(align: TextAlign);
        at(offset: impl Into<Vec2>);
        visible(visible: bool);
        selectable(selectable: bool);
        block_under(block: bool);
        change_cursor(cursor: Cursor);
        on_link(f: impl FnMut(&mut Ui, &str) + 'static);
        on_click(f: impl FnMut(&mut Ui) + 'static);
    }

    pub fn build(self, ui: &mut Ui) -> TextHandle {
        self.text.build(ui)
    }
}

/// A `Markdown` of `yoru` in the colors of glass. It has no surface of its own, so put it on one,
/// such as a `GlassPanel`.
///
/// ```
/// # use yoru_glass::GlassMarkdown;
/// # fn demo(ui: &mut yoru_core::Ui) {
/// GlassMarkdown::new("# Title\n\n**Bold** and `code`").build(ui);
/// # }
/// ```
#[cfg(feature = "markdown")]
pub struct GlassMarkdown {
    markdown: Markdown,
}

#[cfg(feature = "markdown")]
impl GlassMarkdown {
    pub fn new(source: &str) -> Self {
        Self {
            markdown: Markdown::new(source),
        }
    }

    forward! { markdown:
        width(width: Size);
        at(offset: impl Into<Vec2>);
        visible(visible: bool);
        /// Called with the address of a link that is clicked.
        on_link(f: impl FnMut(&mut Ui, &str) + 'static);
        /// Gives the pixels of an image by its address, see `Markdown::images`.
        images(f: impl FnMut(&str) -> Option<MarkdownImage> + 'static);
    }

    pub fn build(self, ui: &mut Ui) -> MarkdownHandle {
        let kind = Widget::Markdown;
        let style = MarkdownStyle {
            text: colors::text(kind),
            muted: colors::faint(kind, 160),
            link: colors::accent(kind),
            code_text: colors::text(kind),
            code_background: colors::highlight(kind, 22),
            quote_background: colors::highlight(kind, 14),
            rule: colors::rim(kind),
            radius: 12,
            ..MarkdownStyle::default()
        };
        self.markdown.style(style).build(ui)
    }
}

/// Gives a scrolling frame of `yoru` the look of a `GlassPanel`.
fn glaze(ui: &mut Ui, id: FrameHandle, kind: Widget) {
    if let Some(mut frame) = id.get_mut(ui) {
        GlassStyle::of(kind).apply(&mut frame);
        frame.geometry.layer = 1;
    }
    colors::ringed(ui, id.id);
}

/// A `ScrollArea` of `yoru` on glass. What is in it is tinted only, as in a `GlassPanel`.
///
/// ```
/// # use yoru_core::utils::Size;
/// # use yoru_glass::{GlassScrollArea, GlassText};
/// # fn demo(ui: &mut yoru_core::Ui) {
/// let log = GlassScrollArea::new(Size::Px(320.0), Size::Px(200.0))
///     .padding(16.0)
///     .build(ui, |_| {});
/// log.add(ui, |ui| {
///     GlassText::new("A line").build(ui);
/// });
/// # }
/// ```
pub struct GlassScrollArea {
    area: ScrollArea,
}

impl GlassScrollArea {
    pub fn new(width: Size, height: Size) -> Self {
        Self {
            area: ScrollArea::new(width, height),
        }
    }

    forward! { area:
        /// A row that scrolls sideways, instead of a column.
        horizontal(horizontal: bool);
        gap(gap: f32);
        padding(padding: impl Into<Padding>);
        scroll_bar(scroll_bar: bool);
        at(offset: impl Into<Vec2>);
        visible(visible: bool);
    }

    pub fn build(self, ui: &mut Ui, children: impl FnOnce(&mut Ui)) -> ScrollAreaHandle {
        let handle = self.area.round_clip(true).build(ui, children);
        glaze(ui, handle.root, Widget::ScrollArea);
        flatten(ui, handle.root.id);
        handle
    }
}

/// A `VirtualList` of `yoru` on glass.
///
/// ```
/// # use yoru_glass::{GlassText, GlassVirtualList};
/// # fn demo(ui: &mut yoru_core::Ui) {
/// GlassVirtualList::new(320.0, 240.0)
///     .count(100_000)
///     .row(|ui, index, _| {
///         GlassText::new(&format!("Row {index}")).build(ui);
///     })
///     .build(ui);
/// # }
/// ```
pub struct GlassVirtualList {
    list: VirtualList,
}

impl GlassVirtualList {
    pub fn new(width: f32, height: f32) -> Self {
        Self {
            list: VirtualList::new(width, height),
        }
    }

    forward! { list:
        count(count: usize);
        fill();
        at(offset: impl Into<Vec2>);
        visible(visible: bool);
        focus_on_click(focus: bool);
        stay_focused_on_escape(stay: bool);
        on_key(f: impl FnMut(&mut Ui, NodeId, &KeyEvent) + 'static);
        on_mouse(f: impl FnMut(&mut Ui, NodeId, &MouseEvent) + 'static);
        fit(f: impl Fn(Vec2) -> Vec2 + 'static);
        row(f: impl FnMut(&mut Ui, usize, &VirtualHandle) + 'static);
    }

    pub fn build(self, ui: &mut Ui) -> VirtualHandle {
        let handle = self.list.round_clip(true).build(ui);
        glaze(ui, handle.list, Widget::VirtualList);
        handle
    }
}
