//! `GlassCheckbox` and `GlassRadioGroup`, whose marks pop in when chosen.

use crate::colors;
use crate::common::{Callback, Place};
use std::{cell::Cell, rc::Rc, time::Duration};
use yoru::widgets::Widget;

use yoru_core::{
    NodeId, TaskId, Ui,
    raw_elements::frame::Frame,
    utils::{Color, Cursor, Ease, Size, Vec2},
};

use crate::{GlassStyle, popup};

const ROW: f32 = 32.0;
const BOX: f32 = 24.0;
const DOT: f32 = 14.0;
const POP: Duration = Duration::from_millis(220);

/// The filled middle of a box or circle, `size` of the way to full.
#[derive(Clone)]
struct Mark {
    dot: NodeId,
    shown: Rc<Cell<f32>>,
    task: Rc<Cell<Option<TaskId>>>,
}

impl Mark {
    fn place(&self, ui: &mut Ui, shown: f32) {
        self.shown.set(shown);
        if let Some(mut dot) = ui.frame_mut(self.dot) {
            let size = (DOT * shown).max(0.0);
            dot.geometry.width = Size::Px(size);
            dot.geometry.height = Size::Px(size);
            dot.geometry.offset = Vec2::splat((BOX - size) / 2.0);
        }
    }

    fn set(&self, ui: &mut Ui, on: bool) {
        if let Some(task) = self.task.take() {
            ui.cancel(task);
        }
        let (from, to) = (self.shown.get(), if on { 1.0 } else { 0.0 });
        let mark = self.clone();
        let task = ui.animate(self.dot, POP, Ease::Back, move |ui, _, t| {
            mark.place(ui, from + (to - from) * t);
        });
        self.task.set(Some(task));
    }
}

/// A clickable row with a glass box, its mark and a label.
fn row(
    ui: &mut Ui,
    kind: Widget,
    text: String,
    width: f32,
    y: f32,
    on: bool,
    look: Option<GlassStyle>,
) -> (NodeId, Mark) {
    // a box for a checkbox, a circle for an option of a radio group
    let radius = if kind == Widget::Radio {
        (BOX / 2.0) as u32
    } else {
        8
    };
    let mut frame =
        Frame::new(Size::Px(width), Size::Px(ROW), Color::TRANSPARENT).at(Vec2::new(0.0, y));
    frame.cursor = Some(Cursor::Click);
    let id = ui.frame(frame);
    crate::colors::ringed(ui, id);

    let style = look.unwrap_or_else(|| GlassStyle {
        radius,
        shadow_blur: 8.0,
        ..GlassStyle::of(kind)
    });
    let mut dot_id = id;
    ui.child_of(id, |ui| {
        let mut glass = style
            .frame(Size::Px(BOX), Size::Px(BOX))
            .at(Vec2::new(0.0, (ROW - BOX) / 2.0));
        // blur hardly shows on a box this small, and would cost a layer of its own
        glass.backdrop = None;
        let glass = ui.frame(glass);
        ui.child_of(glass, |ui| {
            let dot = Frame::new(Size::Px(0.0), Size::Px(0.0), colors::accent(kind))
                .radius(radius.saturating_sub(3));
            dot_id = ui.frame(dot);
        });
        let mut label = popup::label(kind, text, width - BOX - 10.0, ROW);
        label.geometry.offset = Vec2::new(BOX + 10.0, label.geometry.offset.y());
        ui.text(label);
    });
    let mark = Mark {
        dot: dot_id,
        shown: Rc::default(),
        task: Rc::default(),
    };
    mark.place(ui, if on { 1.0 } else { 0.0 });
    (id, mark)
}

/// The label comes after the box of a row.
fn label_of(ui: &mut Ui, row: NodeId, text: &str) {
    if let Some(&label) = ui.children(row).get(1)
        && let Some(mut label) = ui.text_mut(label)
    {
        label.text = text.to_string().into();
    }
}

/// The glass of a row is its box.
fn restyle(ui: &mut Ui, row: NodeId, style: GlassStyle) {
    if let Some(&glass) = ui.children(row).first() {
        style.restyle(ui, glass);
    }
}

/// Reads and changes a built `GlassCheckbox`.
#[derive(Clone)]
pub struct GlassCheckboxHandle {
    pub root: NodeId,
    mark: Option<Mark>,
    checked: Rc<Cell<bool>>,
    on_change: Callback<bool>,
}

impl GlassCheckboxHandle {
    /// The look of the box.
    pub fn set_style(&self, ui: &mut Ui, style: GlassStyle) {
        restyle(ui, self.root, style);
    }

    pub fn is_checked(&self) -> bool {
        self.checked.get()
    }

    pub fn set_text(&self, ui: &mut Ui, text: &str) {
        label_of(ui, self.root, text);
    }

    pub fn set_on_change(&self, f: impl FnMut(&mut Ui, bool) + 'static) {
        self.on_change.set(f);
    }

    /// Does not call `on_change`.
    pub fn set_checked(&self, ui: &mut Ui, checked: bool) {
        if self.checked.replace(checked) != checked
            && let Some(mark) = &self.mark
        {
            mark.set(ui, checked);
        }
    }
}

/// A box to tick, with a label.
///
/// ```
/// # use yoru_glass::GlassCheckbox;
/// # fn demo(ui: &mut yoru_core::Ui) {
/// GlassCheckbox::new("Sound", 160.0)
///     .on_change(|_, on| println!("{on}"))
///     .build(ui);
/// # }
/// ```
pub struct GlassCheckbox {
    label: String,
    width: f32,
    checked: bool,
    place: Place,
    style: Option<GlassStyle>,
    on_change: Option<Box<dyn FnMut(&mut Ui, bool)>>,
}

impl GlassCheckbox {
    pub fn new(label: impl Into<String>, width: f32) -> Self {
        Self {
            label: label.into(),
            width,
            checked: false,
            place: Place::default(),
            style: None,
            on_change: None,
        }
    }

    style_builder!(
        /// The look of the box.
    );

    pub fn checked(mut self, checked: bool) -> Self {
        self.checked = checked;
        self
    }

    placement_builders!();

    pub fn on_change(mut self, f: impl FnMut(&mut Ui, bool) + 'static) -> Self {
        self.on_change = Some(Box::new(f));
        self
    }

    pub fn build(self, ui: &mut Ui) -> GlassCheckboxHandle {
        let (root, mark) = row(
            ui,
            Widget::Checkbox,
            self.label,
            self.width,
            0.0,
            self.checked,
            self.style,
        );
        self.place.apply(ui, root);
        let handle = GlassCheckboxHandle {
            root,
            mark: Some(mark),
            checked: Rc::new(Cell::new(self.checked)),
            on_change: Callback::new(self.on_change),
        };
        let inner = handle.clone();
        if let Some(mut frame) = ui.frame_mut(root) {
            frame.set_on_click(move |ui, _| {
                let checked = !inner.is_checked();
                inner.set_checked(ui, checked);
                inner.on_change.call(ui, checked);
            });
        }
        handle
    }
}

/// Reads and changes a built `GlassRadioGroup`.
#[derive(Clone)]
pub struct GlassRadioGroupHandle {
    pub root: NodeId,
    pub(crate) rows: Rc<[NodeId]>,
    marks: Rc<[Mark]>,
    selected: Rc<Cell<Option<usize>>>,
    on_change: Callback<usize>,
}

impl GlassRadioGroupHandle {
    pub fn selected(&self) -> Option<usize> {
        self.selected.get()
    }

    /// The look of the circles.
    pub fn set_style(&self, ui: &mut Ui, style: GlassStyle) {
        for &row in self.rows.iter() {
            restyle(ui, row, style);
        }
    }

    /// Renames one option. One that is not there is ignored.
    pub fn set_text(&self, ui: &mut Ui, index: usize, text: &str) {
        if let Some(&row) = self.rows.get(index) {
            label_of(ui, row, text);
        }
    }

    pub fn set_on_change(&self, f: impl FnMut(&mut Ui, usize) + 'static) {
        self.on_change.set(f);
    }

    fn pick(&self, ui: &mut Ui, index: usize) {
        if self.selected() != Some(index) {
            self.set_selected(ui, Some(index));
            self.on_change.call(ui, index);
        }
    }

    /// Does not call `on_change`. An option that is not there selects nothing.
    pub fn set_selected(&self, ui: &mut Ui, index: Option<usize>) {
        let index = index.filter(|&i| i < self.marks.len());
        let old = self.selected.replace(index);
        if old != index {
            if let Some(mark) = old.and_then(|old| self.marks.get(old)) {
                mark.set(ui, false);
            }
            if let Some(mark) = index.and_then(|index| self.marks.get(index)) {
                mark.set(ui, true);
            }
        }
    }
}

/// Options of which one is chosen, one under the other.
///
/// ```
/// # use yoru_glass::GlassRadioGroup;
/// # fn demo(ui: &mut yoru_core::Ui) {
/// GlassRadioGroup::new(["Small", "Large"], 160.0)
///     .on_change(|_, index| println!("{index}"))
///     .build(ui);
/// # }
/// ```
pub struct GlassRadioGroup {
    options: Vec<String>,
    width: f32,
    selected: usize,
    place: Place,
    style: Option<GlassStyle>,
    on_change: Option<Box<dyn FnMut(&mut Ui, usize)>>,
}

impl GlassRadioGroup {
    pub fn new<S: Into<String>>(options: impl IntoIterator<Item = S>, width: f32) -> Self {
        Self {
            options: options.into_iter().map(Into::into).collect(),
            width,
            selected: 0,
            place: Place::default(),
            style: None,
            on_change: None,
        }
    }

    style_builder!(
        /// The look of the circles.
    );

    pub fn selected(mut self, index: usize) -> Self {
        self.selected = index;
        self
    }

    placement_builders!();

    pub fn on_change(mut self, f: impl FnMut(&mut Ui, usize) + 'static) -> Self {
        self.on_change = Some(Box::new(f));
        self
    }

    pub fn build(self, ui: &mut Ui) -> GlassRadioGroupHandle {
        let count = self.options.len();
        let selected = self.selected.min(count.saturating_sub(1));
        let mut area = Frame::new(
            Size::Px(self.width),
            Size::Px(count as f32 * ROW),
            Color::TRANSPARENT,
        );
        // it is a target for its keys, and the room between the options stays open
        area.block_under = false;
        let root = ui.frame(area);
        crate::colors::ringed(ui, root);
        self.place.apply(ui, root);
        let (mut rows, mut marks) = (Vec::new(), Vec::new());
        ui.child_of(root, |ui| {
            for (index, text) in self.options.into_iter().enumerate() {
                let y = index as f32 * ROW;
                let on = index == selected;
                let (id, mark) = row(ui, Widget::Radio, text, self.width, y, on, self.style);
                rows.push(id);
                marks.push(mark);
            }
        });
        let handle = GlassRadioGroupHandle {
            root,
            rows: rows.into(),
            marks: marks.into(),
            selected: Rc::new(Cell::new((count > 0).then_some(selected))),
            on_change: Callback::new(self.on_change),
        };
        // keys given by the app take the place of its own
        let keys = self.place.on_key.is_none();
        let click_focuses = keys && self.place.focus_on_click;
        for (index, &id) in handle.rows.iter().enumerate() {
            let inner = handle.clone();
            if let Some(mut frame) = ui.frame_mut(id) {
                frame.set_on_click(move |ui, _| {
                    // the option is what was clicked, but the group is what takes the keys
                    if click_focuses {
                        ui.focus(inner.root);
                    }
                    inner.pick(ui, index);
                });
            }
            // as in a browser, Tab stops at the group and the arrows move in it
            if keys {
                ui.set_tab_stop(id, false);
            }
        }
        if keys {
            let inner = handle.clone();
            if let Some(mut frame) = ui.frame_mut(root) {
                frame.set_on_key(move |ui, _, event| {
                    let count = inner.rows.len();
                    if let Some(to) = popup::step(event, inner.selected(), count, |_| true) {
                        inner.pick(ui, to);
                    }
                });
            }
        }
        handle
    }
}

handle_methods!(GlassCheckboxHandle);
handle_methods!(GlassRadioGroupHandle);
