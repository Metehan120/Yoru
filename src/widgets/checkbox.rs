use crate::widgets::motion::Motion;
use std::{cell::Cell, rc::Rc};

use crate::widgets::theme::{Widget, WidgetColor};
use crate::{
    FrameHandle, TextHandle, Ui,
    raw_elements::{frame::Frame, text},
    utils::{Color, Cursor, Font, Size, TextAlign, Vec2},
    widgets::common::{Callback, LINE_HEIGHT, Placement, line_height, part},
};

/// Colors and sizes of a `Checkbox`.
#[derive(Clone, Copy)]
pub struct CheckboxStyle {
    pub empty: Color,
    pub edge: Color,
    pub checked: Color,
    pub checked_edge: Color,
    pub mark: Color,
    pub text: Color,
    pub box_size: f32,
    pub radius: u32,
    pub edge_width: f32,
    pub mark_size: f32,
    pub mark_radius: u32,
    pub font_size: f32,
    pub font: Font,
    pub gap: f32,
    pub align: TextAlign,
}

impl Default for CheckboxStyle {
    fn default() -> Self {
        Self {
            empty: WidgetColor::Surface.of(Widget::Checkbox, Color::hex(0x22242C)),
            edge: WidgetColor::Border.of(Widget::Checkbox, Color::hex(0x3A3D49)),
            checked: Widget::Checkbox.accent(),
            checked_edge: Widget::Checkbox.accent(),
            mark: Widget::Checkbox.on_accent(),
            text: Widget::Checkbox.text(),
            box_size: 20.0,
            radius: 5,
            edge_width: 2.0,
            mark_size: 10.0,
            mark_radius: 2,
            font_size: 15.0,
            font: Font::Default,
            gap: 10.0,
            align: TextAlign::Left,
        }
    }
}

/// Reads and changes a built `Checkbox`.
#[derive(Clone)]
pub struct CheckboxHandle {
    motion: Motion,
    pub root: FrameHandle,
    outer: FrameHandle,
    mark: FrameHandle,
    label: TextHandle,
    checked: Rc<Cell<bool>>,
    style: Rc<Cell<CheckboxStyle>>,
    on_change: Callback<bool>,
}

handle_methods!(CheckboxHandle);

impl CheckboxHandle {
    pub fn is_checked(&self) -> bool {
        self.checked.get()
    }

    /// Does not call `on_change`.
    pub fn set_checked(&self, ui: &mut Ui, checked: bool) {
        let changed = self.checked.replace(checked) != checked;
        let from = self.outer.get_mut(ui).map(|f| f.style.color);
        self.apply(ui);
        if !changed {
            return;
        }
        let style = self.style.get();
        if let Some(from) = from {
            let to = if checked { style.checked } else { style.empty };
            self.motion.fade_from(ui, self.outer, from, to);
        }
        if checked && let Some(at) = self.mark.get_mut(ui).map(|f| f.geometry.offset) {
            self.motion.grow(ui, self.mark, at, style.mark_size);
        }
    }

    pub fn set_text(&self, ui: &mut Ui, text: &str) {
        if let Some(mut element) = self.label.get_mut(ui) {
            element.text = text.to_string().into();
        }
    }

    pub fn set_style(&self, ui: &mut Ui, style: CheckboxStyle) {
        self.style.set(style);
        self.apply(ui);
    }

    pub fn change_cursor(&self, ui: &mut Ui, cursor: Cursor) {
        let _ = self.root.set_cursor(ui, cursor);
    }

    /// ```
    /// # use yoru::{widgets::Checkbox};
    /// # fn demo(ui: &mut yoru::Ui) {
    /// let agree = Checkbox::new("I agree", 200.0).build(ui);
    /// agree.set_on_change(|_, checked| println!("{checked}"));
    /// # }
    /// ```
    pub fn set_on_change<F: FnMut(&mut Ui, bool) + 'static>(&self, mut f: F) {
        self.on_change.set(move |ui, &value| f(ui, value));
    }

    fn apply(&self, ui: &mut Ui) {
        let style = self.style.get();
        let checked = self.checked.get();
        let line = line_height(style.font_size);
        let row_h = style.box_size.max(line);
        let (color, edge) = if checked {
            (style.checked, style.checked_edge)
        } else {
            (style.empty, style.edge)
        };

        if let Some(mut f) = self.root.get_mut(ui) {
            f.geometry.height = Size::Px(row_h);
        }
        if let Some(mut f) = self.outer.get_mut(ui) {
            f.style.color = color;
            f.style.border_color = edge;
            f.style.border = style.edge_width;
            f.style.radius = style.radius.into();
            f.geometry.width = Size::Px(style.box_size);
            f.geometry.height = Size::Px(style.box_size);
            f.geometry.offset = Vec2::new(0.0, (row_h - style.box_size) / 2.0);
        }
        if let Some(mut f) = self.mark.get_mut(ui) {
            f.visible = checked;
            f.style.color = style.mark;
            f.style.radius = style.mark_radius.into();
            f.geometry.width = Size::Px(style.mark_size);
            f.geometry.height = Size::Px(style.mark_size);
            f.geometry.offset = Vec2::new(
                (style.box_size - style.mark_size) / 2.0,
                (row_h - style.mark_size) / 2.0,
            );
        }
        if let Some(mut l) = self.label.get_mut(ui) {
            l.style.color = style.text;
            l.style.font_size = style.font_size;
            l.style.line_height = LINE_HEIGHT;
            l.style.font = style.font;
            l.align = style.align;
            l.geometry.height = Size::Px(line);
            l.geometry.offset = Vec2::new(style.box_size + style.gap, (row_h - line) / 2.0);
        }
    }
}

/// A box with a label that is ticked or unticked by clicking.
///
/// ```
/// # use yoru::{widgets::Checkbox};
/// # fn demo(ui: &mut yoru::Ui) {
/// let done = Checkbox::new("Buy milk", 240.0)
///     .checked(true)
///     .on_change(|_, checked| println!("checked: {checked}"))
///     .build(ui);
///
/// done.set_checked(ui, false);
/// assert!(!done.is_checked());
/// # }
/// ```
pub struct Checkbox {
    motion: Motion,
    label: String,
    width: f32,
    checked: bool,
    style: CheckboxStyle,
    on_change: Option<Box<dyn FnMut(&mut Ui, bool)>>,
    placement: Placement,
}

impl Checkbox {
    pub fn new(label: &str, width: f32) -> Self {
        Self {
            label: label.to_string(),
            width,
            checked: false,
            motion: Motion::default(),
            placement: Placement::new(Some(Cursor::Click)),
            style: CheckboxStyle::default(),
            on_change: None,
        }
    }

    pub fn checked(mut self, checked: bool) -> Self {
        self.checked = checked;
        self
    }

    placement_builders!();

    animated_builder!(motion);

    pub fn style(mut self, style: CheckboxStyle) -> Self {
        self.style = style;
        self
    }

    /// Called when a click changes it, with the new state.
    ///
    /// ```
    /// # use yoru::{widgets::Checkbox};
    /// # fn demo(ui: &mut yoru::Ui) {
    /// Checkbox::new("Autosave", 200.0)
    ///     .on_change(|_, checked| println!("autosave: {checked}"))
    ///     .build(ui);
    /// # }
    /// ```
    pub fn on_change<F: FnMut(&mut Ui, bool) + 'static>(mut self, f: F) -> Self {
        self.on_change = Some(Box::new(f));
        self
    }

    fn frame(&self) -> Frame {
        let row_h = self.style.box_size.max(line_height(self.style.font_size));
        self.placement
            .frame(Size::Px(self.width), Size::Px(row_h), Color::TRANSPARENT)
    }

    pub fn build(self, ui: &mut Ui) -> CheckboxHandle {
        let root = ui.frame(self.frame());
        let Checkbox {
            label,
            checked,
            style,
            on_change,
            motion,
            ..
        } = self;

        let mut parts = None;
        root.add(ui, |ui| {
            let outer = ui.frame(part(style.empty));
            let mark = ui.frame(part(style.mark));
            let text = ui.text(text::RawText::new(
                label,
                Size::Fill,
                Size::Px(0.0),
                style.font_size,
                style.text,
            ));
            parts = Some((outer, mark, text));
        });
        let (outer, mark, text) = parts.expect("child_of runs its closure");

        let handle = CheckboxHandle {
            root: root,
            outer,
            mark,
            label: text,
            motion,
            checked: Rc::new(Cell::new(checked)),
            style: Rc::new(Cell::new(style)),
            on_change: Callback::default(),
        };
        if let Some(mut f) = on_change {
            handle.on_change.set(move |ui, &value| f(ui, value));
        }
        handle.apply(ui);

        let inner = handle.clone();
        if let Some(mut element) = root.get_mut(ui) {
            element.set_on_click(move |ui, _| {
                inner.set_checked(ui, !inner.checked.get());
                inner.on_change.call(ui, &inner.checked.get());
            });
        }
        handle
    }
}
