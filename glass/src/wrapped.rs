//! The widgets of `yoru` on glass. Each takes the builder, so everything it can do is there, gives
//! it the glass look and builds it.

use crate::colors;
use std::{cell::Cell, rc::Rc};
use yoru::widgets::Widget;

use yoru::widgets::{
    ColorPicker, ColorPickerHandle, ColorPickerStyle, PasswordInput, SpinnerStyle, SplitterStyle,
    Table, TableHandle, TableStyle, TextInputHandle, TextInputStyle,
};
use yoru_core::{
    NodeId, Ui,
    layout::StackLayout,
    utils::{Color, Size, Vec2},
};

use crate::{GlassPanel, GlassStyle};

const HEIGHT: f32 = 40.0;

/// The look of a field to type in.
pub(crate) fn field(kind: Widget) -> TextInputStyle {
    let glass = GlassStyle::of(kind);
    let base = TextInputStyle::default();
    TextInputStyle {
        background: glass.tint,
        border_color: glass.rim,
        border_width: glass.rim_width,
        radius: (HEIGHT / 2.0) as u32,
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
pub(crate) fn raise(ui: &mut Ui, id: NodeId) {
    if let Some(mut frame) = ui.frame_mut(id) {
        frame.geometry.layer = 1;
    }
}

/// ```
/// # use yoru::widgets::PasswordInput;
/// # fn demo(ui: &mut yoru_core::Ui) {
/// yoru_glass::glass_password_input(ui, PasswordInput::new(240.0).placeholder("Password"));
/// # }
/// ```
pub fn glass_password_input(ui: &mut Ui, input: PasswordInput) -> TextInputHandle {
    let backdrop = GlassStyle::default().backdrop;
    let handle = input
        .style(field(Widget::TextInput))
        .backdrop(backdrop)
        .build(ui);
    raise(ui, handle.root);
    colors::ringed(ui, handle.root);
    handle
}

/// ```
/// # use yoru::{utils::Size, widgets::Table};
/// # fn demo(ui: &mut yoru_core::Ui) {
/// let table = Table::new(Size::Px(300.0), Size::Px(200.0)).column("Name", 200.0);
/// yoru_glass::glass_table(ui, table);
/// # }
/// ```
pub fn glass_table(ui: &mut Ui, table: Table) -> TableHandle {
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
    let handle = table.style(style).backdrop(glass.backdrop).build(ui);
    raise(ui, handle.root);
    colors::ringed(ui, handle.root);
    handle
}

/// The picker on a panel of glass, at `at`.
///
/// ```
/// # use yoru::widgets::ColorPicker;
/// # fn demo(ui: &mut yoru_core::Ui) {
/// yoru_glass::glass_color_picker(ui, (20.0, 20.0), ColorPicker::new(220.0));
/// # }
/// ```
pub fn glass_color_picker(
    ui: &mut Ui,
    at: impl Into<Vec2>,
    picker: ColorPicker,
) -> ColorPickerHandle {
    let mut built = None;
    GlassPanel::new(Size::Auto, Size::Auto)
        .at(at)
        .build(ui, |ui| {
            let padded = StackLayout::vertical(Size::Auto, Size::Auto).padding(16.0);
            let style = ColorPickerStyle {
                radius: 12,
                input: field(Widget::ColorPicker),
                ..ColorPickerStyle::default()
            };
            ui.stack(padded, |ui| built = Some(picker.style(style).build(ui)));
        });
    built.expect("the panel builds what is in it at once")
}

/// For a `Spinner` on glass: `Spinner::new(32.0).style(glass_spinner_style())`.
pub fn glass_spinner_style() -> SpinnerStyle {
    SpinnerStyle {
        color: colors::accent(Widget::Spinner),
        ..SpinnerStyle::default()
    }
}

/// For the divider of a `Splitter` between two pieces of glass.
pub fn glass_splitter_style() -> SplitterStyle {
    SplitterStyle {
        divider: colors::highlight(Widget::Splitter, 35),
        hover: colors::accent(Widget::Splitter),
        ..SplitterStyle::default()
    }
}
