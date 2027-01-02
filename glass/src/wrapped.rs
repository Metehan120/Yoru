//! The widgets of `yoru` on glass, built like the other glass widgets. Each one passes what it is
//! told on to the widget of `yoru` in it, and gives back that widget's handle.

use crate::colors;
use std::{cell::Cell, rc::Rc, time::Duration};
use yoru::widgets::Widget;
use yoru_core::FrameHandle;
use yoru_core::TextHandle;

use yoru::widgets::{
    ColorPicker, ColorPickerHandle, ColorPickerStyle, PasswordInput, ScrollArea, ScrollAreaHandle,
    Splitter, SplitterHandle, SplitterStyle, Table, TableHandle, TableSort, TableStyle, Text,
    TextInputHandle, TextInputStyle, TreeView, TreeViewHandle, TreeViewStyle, VirtualHandle,
    VirtualList,
};
#[cfg(feature = "markdown")]
use yoru::widgets::{Markdown, MarkdownHandle, MarkdownImage, MarkdownStyle};
#[cfg(feature = "icons")]
use yoru_core::utils::Icon;
use yoru_core::{
    NodeId, Ui,
    input::{Drag, KeyEvent, MouseEvent, Pinch, Pointer, TouchpadEvent},
    layout::{Padding, StackLayout},
    utils::{Color, Cursor, Font, Size, Span, TextAlign, Vec2, Weight, Wrap},
};

use crate::{GlassPanel, GlassStyle, panel::flatten};

const HEIGHT: f32 = 40.0;

/// Builder methods that go to the builder of `yoru` in `$inner`.
macro_rules! forward {
    ($inner:ident: $($(#[$doc:meta])* $name:ident($($arg:ident: $ty:ty),*);)*) => {$(
        $(#[$doc])*
        #[doc = concat!("The `", stringify!($name), "` of the widget of `yoru` it is built on.")]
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
        text: glass.text_or(kind),
        caret: glass.text_or(kind),
        placeholder: glass.faint_or(kind, 140),
        focus: glass.accent.unwrap_or_else(|| colors::focus(kind)),
        selection: glass.accent_or(kind).alpha(110),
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
    /// An empty password field `width` wide.
    pub fn new(width: f32) -> Self {
        Self {
            input: PasswordInput::new(width),
            style: None,
        }
    }

    /// Gives a built field another look.
    pub fn set_style(ui: &mut Ui, input: &TextInputHandle, style: GlassStyle) {
        restyle_field(ui, Widget::TextInput, input, style);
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

    /// Adds the field to `ui`. The handle is the one of `yoru`.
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
    style: Option<GlassStyle>,
}

impl GlassTable {
    /// An empty table of this size.
    pub fn new(width: Size, height: Size) -> Self {
        Self {
            table: Table::new(width, height),
            style: None,
        }
    }

    /// Gives a built table another look.
    pub fn set_style(ui: &mut Ui, table: &TableHandle, style: GlassStyle) {
        table.set_style(ui, table_style(&style));
        if let Some(mut frame) = table.root.get_mut(ui)
            && frame.backdrop.is_some()
        {
            frame.backdrop = Some(Box::new(style.backdrop));
        }
    }

    /// The look of the table.
    pub fn style(mut self, style: GlassStyle) -> Self {
        self.style = Some(style);
        self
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

    /// Adds the table to `ui`. The handle is the one of `yoru`.
    pub fn build(self, ui: &mut Ui) -> TableHandle {
        let glass = self.style.unwrap_or_else(|| GlassStyle {
            radius: 16,
            ..GlassStyle::of(Widget::Table)
        });
        let style = table_style(&glass);
        let handle = self.table.style(style).backdrop(glass.backdrop).build(ui);
        raise(ui, handle.root);
        colors::ringed(ui, handle.root.id);
        handle
    }
}

fn table_style(glass: &GlassStyle) -> TableStyle {
    let kind = Widget::Table;
    let hover = glass.highlight_or(kind, 35);
    let faint = glass.faint_or(kind, 170);
    TableStyle {
        background: glass.tint,
        header: glass.highlight_or(kind, 25),
        header_hover: hover,
        stripe: Color::TRANSPARENT,
        hover,
        selected: glass.highlight_or(kind, 55),
        header_text: faint,
        arrow: faint,
        divider: glass.highlight_or(kind, 40),
        divider_hover: glass.accent_or(kind),
        border_color: glass.rim,
        border_width: glass.rim_width,
        radius: glass.radius,
        ..TableStyle::default()
    }
}

/// `look` is that of the field.
fn picker_style(look: &GlassStyle) -> ColorPickerStyle {
    ColorPickerStyle {
        radius: 12,
        input: field(Widget::ColorPicker, look),
        ..ColorPickerStyle::default()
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
    style: Option<GlassStyle>,
}

impl GlassColorPicker {
    /// The width of the picker, without the panel around it.
    pub fn new(width: f32) -> Self {
        Self {
            picker: ColorPicker::new(width),
            at: Vec2::ZERO,
            visible: true,
            style: None,
        }
    }

    /// Gives a built color picker another look, the panel around it too.
    pub fn set_style(ui: &mut Ui, picker: &ColorPickerHandle, style: GlassStyle) {
        let look = GlassStyle {
            radius: (HEIGHT / 2.0) as u32,
            ..style
        };
        picker.set_style(ui, picker_style(&look));
        // it is in a stack in the panel
        if let Some(panel) = ui
            .parent_of(picker.root)
            .and_then(|padded| ui.parent_of(padded))
        {
            GlassPanel::set_style(ui, FrameHandle { id: panel }, style);
        }
    }

    forward! { picker:
        /// The color it starts with.
        value(color: Color);
        /// Adds a bar for how see-through the color is, see `ColorPicker::alpha`.
        alpha(alpha: bool);
        on_change(f: impl FnMut(&mut Ui, Color) + 'static);
    }

    /// The look of the panel, and the colors of the field in it.
    pub fn style(mut self, style: GlassStyle) -> Self {
        self.style = Some(style);
        self
    }

    /// Where the panel goes.
    pub fn at(mut self, offset: impl Into<Vec2>) -> Self {
        self.at = offset.into();
        self
    }

    /// Whether it is shown, which it is unless set.
    pub fn visible(mut self, visible: bool) -> Self {
        self.visible = visible;
        self
    }

    /// Adds the color picker, on a panel of glass, to `ui`. The handle is the one of `yoru`.
    pub fn build(self, ui: &mut Ui) -> ColorPickerHandle {
        let mut built = None;
        let mut panel = GlassPanel::new(Size::Auto, Size::Auto);
        if let Some(style) = self.style {
            panel = panel.style(style);
        }
        let look = self.style.map_or_else(
            || field_glass(Widget::ColorPicker),
            |style| GlassStyle {
                radius: (HEIGHT / 2.0) as u32,
                ..style
            },
        );
        let panel = panel.at(self.at).visible(self.visible);
        panel.build(ui, |ui| {
            let padded = StackLayout::vertical(Size::Auto, Size::Auto).padding(16.0);
            let style = picker_style(&look);
            ui.stack(padded, |ui| {
                built = Some(self.picker.style(style).build(ui));
            });
        });
        built.expect("the panel builds what is in it at once")
    }
}

fn splitter_style(style: Option<GlassStyle>) -> SplitterStyle {
    SplitterStyle {
        divider: style.and_then(|style| style.highlight).map_or_else(
            || colors::highlight(Widget::Splitter, 35),
            |color| color.alpha(35),
        ),
        hover: style
            .and_then(|style| style.accent)
            .unwrap_or_else(|| colors::accent(Widget::Splitter)),
        ..SplitterStyle::default()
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
    style: Option<GlassStyle>,
}

impl GlassSplitter {
    /// Two panes side by side, with a divider to drag.
    pub fn horizontal(width: Size, height: Size) -> Self {
        Self {
            splitter: Splitter::horizontal(width, height),
            style: None,
        }
    }

    /// Two panes, one over the other, with a divider to drag.
    pub fn vertical(width: Size, height: Size) -> Self {
        Self {
            splitter: Splitter::vertical(width, height),
            style: None,
        }
    }

    /// The colors of the divider: `highlight` at rest and `accent` under the mouse.
    pub fn style(mut self, style: GlassStyle) -> Self {
        self.style = Some(style);
        self
    }

    /// Gives a built splitter another look.
    pub fn set_style(ui: &mut Ui, splitter: &SplitterHandle, style: GlassStyle) {
        splitter.set_style(ui, splitter_style(Some(style)));
    }

    forward! { splitter:
        animated(duration: impl Into<Option<Duration>>);
        first_size(size: f32);
        min_sizes(first: f32, second: f32);
        at(offset: impl Into<Vec2>);
        visible(visible: bool);
        on_resize(f: impl FnMut(&mut Ui, f32) + 'static);
    }

    /// Adds it to `ui`. `first` and `second` build the panes.
    pub fn build(
        self,
        ui: &mut Ui,
        first: impl FnOnce(&mut Ui),
        second: impl FnOnce(&mut Ui),
    ) -> SplitterHandle {
        let style = splitter_style(self.style);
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
    style: Option<GlassStyle>,
}

impl GlassText {
    /// Text in the colors of glass.
    pub fn new(text: &str) -> Self {
        Self::glass(Text::new(text))
    }

    /// Text made of spans, each with a style of its own.
    pub fn rich(spans: impl IntoIterator<Item = Span>) -> Self {
        Self::glass(Text::rich(spans))
    }

    /// A `Text::icon` of `yoru` in the text color of glass.
    #[cfg(feature = "icons")]
    pub fn icon(icon: Icon, size: f32) -> Self {
        Self::glass(Text::icon(icon, size))
    }

    fn glass(text: Text) -> Self {
        Self {
            text: text
                .color(colors::text(Widget::Text))
                .selection_color(colors::accent(Widget::Text).alpha(90)),
            style: None,
        }
    }

    /// Its colors: `text`, and `accent` for what is selected. They go over `color`.
    pub fn style(mut self, style: GlassStyle) -> Self {
        self.style = Some(style);
        self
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
        on_hover(f: impl FnMut(&mut Ui) + 'static);
        on_leave(f: impl FnMut(&mut Ui) + 'static);
        on_move(f: impl FnMut(&mut Ui, &Pointer) + 'static);
        on_drag(f: impl FnMut(&mut Ui, &Drag) + 'static);
        on_wheel(f: impl FnMut(&mut Ui, f32) -> bool + 'static);
        on_pinch(f: impl FnMut(&mut Ui, NodeId, &Pinch) -> bool + 'static);
        on_touchpad(f: impl FnMut(&mut Ui, NodeId, &TouchpadEvent) + 'static);
        on_key(f: impl FnMut(&mut Ui, NodeId, &KeyEvent) + 'static);
        on_mouse(f: impl FnMut(&mut Ui, NodeId, &MouseEvent) + 'static);
        focus_on_click(focus: bool);
        stay_focused_on_escape(stay: bool);
        exclude_from_global(exclude: bool);
        outline(width: f32, color: Color);
        selection_color(color: Color);
    }

    /// Adds the text to `ui`. The handle is the one of `yoru`.
    pub fn build(self, ui: &mut Ui) -> TextHandle {
        let mut text = self.text;
        if let Some(style) = self.style {
            if let Some(color) = style.text {
                text = text.color(color);
            }
            if let Some(color) = style.accent {
                text = text.selection_color(color.alpha(90));
            }
        }
        text.build(ui)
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
    style: Option<GlassStyle>,
}

#[cfg(feature = "markdown")]
impl GlassMarkdown {
    /// The Markdown in `source`, in the colors of glass.
    pub fn new(source: &str) -> Self {
        Self {
            markdown: Markdown::new(source),
            style: None,
        }
    }

    /// Gives a built one other colors.
    pub fn set_style(ui: &mut Ui, markdown: &MarkdownHandle, style: GlassStyle) {
        markdown.set_style(ui, markdown_style(&style));
    }

    /// Its colors: `text`, `faint`, `accent` for links, `highlight` behind code and `rim` for rules.
    pub fn style(mut self, style: GlassStyle) -> Self {
        self.style = Some(style);
        self
    }

    forward! { markdown:
        width(width: Size);
        at(offset: impl Into<Vec2>);
        visible(visible: bool);
        /// Called with the address of a link that is clicked.
        on_link(f: impl FnMut(&mut Ui, &str) + 'static);
        /// Gives the pixels of an image by its address, see `Markdown::images`.
        images(f: impl FnMut(&str) -> Option<MarkdownImage> + 'static);
        change_cursor(cursor: Cursor);
        focus_on_click(focus: bool);
        stay_focused_on_escape(stay: bool);
        on_key(f: impl FnMut(&mut Ui, NodeId, &KeyEvent) + 'static);
        on_mouse(f: impl FnMut(&mut Ui, NodeId, &MouseEvent) + 'static);
    }

    /// Adds it to `ui`. The handle is the one of `yoru`.
    pub fn build(self, ui: &mut Ui) -> MarkdownHandle {
        let glass = self
            .style
            .unwrap_or_else(|| GlassStyle::of(Widget::Markdown));
        let style = markdown_style(&glass);
        self.markdown.style(style).build(ui)
    }
}

#[cfg(feature = "markdown")]
fn markdown_style(glass: &GlassStyle) -> MarkdownStyle {
    let kind = Widget::Markdown;
    MarkdownStyle {
        text: glass.text_or(kind),
        muted: glass.faint_or(kind, 160),
        link: glass.accent_or(kind),
        code_text: glass.text_or(kind),
        code_background: glass.highlight_or(kind, 22),
        quote_background: glass.highlight_or(kind, 14),
        rule: glass.rim,
        radius: 12,
        ..MarkdownStyle::default()
    }
}

/// Gives a scrolling frame of `yoru` the look of a `GlassPanel`.
fn glaze(ui: &mut Ui, id: FrameHandle, kind: Widget, style: Option<GlassStyle>) {
    if let Some(mut frame) = id.get_mut(ui) {
        style
            .unwrap_or_else(|| GlassStyle::of(kind))
            .apply(&mut frame);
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
    round_clip: bool,
    area: ScrollArea,
    style: Option<GlassStyle>,
}

impl GlassScrollArea {
    /// A scroll area of this size, on glass.
    pub fn new(width: Size, height: Size) -> Self {
        Self {
            area: ScrollArea::new(width, height),
            round_clip: true,
            style: None,
        }
    }

    /// Gives a built one another look.
    pub fn set_style(ui: &mut Ui, area: &ScrollAreaHandle, style: GlassStyle) {
        style.restyle(ui, area.root);
    }

    /// The look of its surface.
    pub fn style(mut self, style: GlassStyle) -> Self {
        self.style = Some(style);
        self
    }

    forward! { area:
        /// A row that scrolls sideways, instead of a column.
        horizontal(horizontal: bool);
        color(color: Color);
        gap(gap: f32);
        padding(padding: impl Into<Padding>);
        scroll_bar(scroll_bar: bool);
        drag_scroll(drag_scroll: bool);
        drag_scroll_time(time: Duration);
        at(offset: impl Into<Vec2>);
        visible(visible: bool);
    }

    /// Whether what is in it is cut at its round corners, which it is unless set.
    pub fn round_clip(mut self, round: bool) -> Self {
        self.round_clip = round;
        self
    }

    /// Adds it to `ui`. `children` builds what scrolls.
    pub fn build(self, ui: &mut Ui, children: impl FnOnce(&mut Ui)) -> ScrollAreaHandle {
        let handle = self.area.round_clip(self.round_clip).build(ui, children);
        glaze(ui, handle.root, Widget::ScrollArea, self.style);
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
    round_clip: bool,
    list: VirtualList,
    style: Option<GlassStyle>,
}

impl GlassVirtualList {
    /// A list on glass, of `width` by `height`, that builds only the rows near the view.
    pub fn new(width: f32, height: f32) -> Self {
        Self {
            list: VirtualList::new(width, height),
            round_clip: true,
            style: None,
        }
    }

    /// Gives a built one another look.
    pub fn set_style(ui: &mut Ui, list: &VirtualHandle, style: GlassStyle) {
        style.restyle(ui, list.list);
    }

    /// The look of its surface.
    pub fn style(mut self, style: GlassStyle) -> Self {
        self.style = Some(style);
        self
    }

    forward! { list:
        count(count: usize);
        fill();
        drag_scroll(drag_scroll: bool);
        drag_scroll_time(time: Duration);
        at(offset: impl Into<Vec2>);
        visible(visible: bool);
        focus_on_click(focus: bool);
        stay_focused_on_escape(stay: bool);
        on_key(f: impl FnMut(&mut Ui, NodeId, &KeyEvent) + 'static);
        on_mouse(f: impl FnMut(&mut Ui, NodeId, &MouseEvent) + 'static);
        fit(f: impl Fn(Vec2) -> Vec2 + 'static);
        row(f: impl FnMut(&mut Ui, usize, &VirtualHandle) + 'static);
    }

    /// Whether the rows are cut at its round corners, which they are unless set.
    pub fn round_clip(mut self, round: bool) -> Self {
        self.round_clip = round;
        self
    }

    /// Adds the list to `ui`. The handle is the one of `yoru`.
    pub fn build(self, ui: &mut Ui) -> VirtualHandle {
        let handle = self.list.round_clip(self.round_clip).build(ui);
        glaze(ui, handle.list, Widget::VirtualList, self.style);
        handle
    }
}

/// A `TreeView` of `yoru` on glass. Build its rows with `GlassText`, which has the text color of
/// glass.
///
/// ```
/// # use yoru_glass::{GlassText, GlassTreeView};
/// # fn demo(ui: &mut yoru_core::Ui) {
/// GlassTreeView::new(240.0, 320.0)
///     .roots([1, 2])
///     .children(|node| if node == 1 { vec![10, 11] } else { Vec::new() })
///     .row(|ui, node| {
///         GlassText::new(&format!("node {node}")).build(ui);
///     })
///     .build(ui);
/// # }
/// ```
pub struct GlassTreeView {
    tree: TreeView,
    style: Option<GlassStyle>,
}

impl GlassTreeView {
    /// A tree on glass, of `width` by `height`.
    pub fn new(width: f32, height: f32) -> Self {
        Self {
            tree: TreeView::new(width, height),
            style: None,
        }
    }

    /// Gives a built one another look.
    pub fn set_style(ui: &mut Ui, tree: &TreeViewHandle, style: GlassStyle) {
        tree.set_style(ui, tree_style(&style));
        style.restyle(ui, tree.root);
    }

    style_builder!(
        /// The look of its surface, and `highlight` for the rows and `text` for the arrows.
    );

    forward! { tree:
        /// The nodes at the top.
        roots(roots: impl IntoIterator<Item = u64>);
        /// The nodes under one.
        children(f: impl Fn(u64) -> Vec<u64> + 'static);
        /// Whether a node has any, for its arrow.
        has_children(f: impl Fn(u64) -> bool + 'static);
        /// Builds what is in the row of a node.
        row(f: impl FnMut(&mut Ui, u64) + 'static);
        /// Nodes that are open from the start.
        open(nodes: impl IntoIterator<Item = u64>);
        on_select(f: impl FnMut(&mut Ui, u64) + 'static);
        at(offset: impl Into<Vec2>);
        visible(visible: bool);
    }

    /// Adds the tree to `ui`. The handle is the one of `yoru`.
    pub fn build(self, ui: &mut Ui) -> TreeViewHandle {
        let glass = self.style.unwrap_or_else(|| tree_glass(Widget::TreeView));
        let handle = self.tree.style(tree_style(&glass)).build(ui);
        if let Some(mut frame) = handle.root.get_mut(ui) {
            // the rows are cut at the round corners
            frame.round_clip = true;
        }
        glaze(ui, handle.root, Widget::TreeView, Some(glass));
        handle
    }
}

fn tree_glass(kind: Widget) -> GlassStyle {
    GlassStyle {
        radius: 16,
        ..GlassStyle::of(kind)
    }
}

fn tree_style(glass: &GlassStyle) -> TreeViewStyle {
    let kind = Widget::TreeView;
    TreeViewStyle {
        background: glass.tint,
        hover: glass.highlight_or(kind, 35),
        selected: glass.highlight_or(kind, 55),
        arrow: glass.text_or(kind),
        radius: 10,
        ..TreeViewStyle::default()
    }
}
