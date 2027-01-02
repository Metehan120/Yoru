use crate::widgets::common::{Callback, LINE_HEIGHT, Placement, line_height, part, step};
use crate::widgets::motion::Motion;
use crate::widgets::theme::{Widget, WidgetColor};
use std::{cell::Cell, rc::Rc};

use crate::{
    FrameHandle, TextHandle, Ui,
    raw_elements::{frame::Frame, text},
    utils::{Color, Cursor, Font, Size, Vec2},
};

/// Colors and sizes of a `RadioGroup`.
#[derive(Clone, Copy)]
pub struct RadioStyle {
    pub empty: Color,
    pub edge: Color,
    /// The ring of the chosen option.
    pub selected_edge: Color,
    /// The dot inside the chosen option.
    pub dot: Color,
    pub text: Color,
    pub size: f32,
    pub dot_size: f32,
    pub edge_width: f32,
    pub font_size: f32,
    pub font: Font,
    /// Between a circle and its label.
    pub gap: f32,
    /// Between two options.
    pub spacing: f32,
}

impl Default for RadioStyle {
    fn default() -> Self {
        Self {
            empty: WidgetColor::Surface.of(Widget::Radio, Color::hex(0x22242C)),
            edge: WidgetColor::Border.of(Widget::Radio, Color::hex(0x3A3D49)),
            selected_edge: Widget::Radio.accent(),
            dot: Widget::Radio.accent(),
            text: Widget::Radio.text(),
            size: 20.0,
            dot_size: 10.0,
            edge_width: 2.0,
            font_size: 15.0,
            font: Font::Default,
            gap: 10.0,
            spacing: 8.0,
        }
    }
}

impl RadioStyle {
    fn row_height(&self) -> f32 {
        self.size.max(line_height(self.font_size))
    }

    /// The height of `count` options one under the other.
    fn height(&self, count: usize) -> f32 {
        let gaps = count.saturating_sub(1) as f32;
        count as f32 * self.row_height() + gaps * self.spacing
    }
}

/// The nodes of one option.
#[derive(Clone, Copy)]
struct Choice {
    row: FrameHandle,
    outer: FrameHandle,
    dot: FrameHandle,
    label: TextHandle,
}

/// Reads and changes a built `RadioGroup`.
#[derive(Clone)]
pub struct RadioGroupHandle {
    motion: Motion,
    pub root: FrameHandle,
    options: Rc<[Choice]>,
    selected: Rc<Cell<Option<usize>>>,
    style: Rc<Cell<RadioStyle>>,
    on_change: Callback<usize>,
}

handle_methods!(RadioGroupHandle);

impl RadioGroupHandle {
    pub fn selected(&self) -> Option<usize> {
        self.selected.get()
    }

    /// An index out of range selects nothing. Does not call `on_change`.
    pub fn set_selected(&self, ui: &mut Ui, selected: Option<usize>) {
        let selected = selected.filter(|&i| i < self.options.len());
        let changed = self.selected.replace(selected) != selected;
        self.apply(ui);
        if changed
            && let Some(option) = selected.and_then(|i| self.options.get(i))
            && let Some(at) = option.dot.get_mut(ui).map(|f| f.geometry.offset)
        {
            self.motion
                .grow(ui, option.dot, at, self.style.get().dot_size);
        }
    }

    /// Changes the label of one option. An index out of range does nothing.
    pub fn set_text(&self, ui: &mut Ui, index: usize, text: &str) {
        if let Some(option) = self.options.get(index) {
            if let Some(mut element) = option.label.get_mut(ui) {
                element.text = text.to_string().into();
            }
        }
    }

    pub fn set_style(&self, ui: &mut Ui, style: RadioStyle) {
        self.style.set(style);
        self.apply(ui);
    }

    /// ```
    /// # use yoru::widgets::{RadioGroup};
    /// # fn demo(ui: &mut yoru::Ui) {
    /// let size = RadioGroup::new(["Small", "Large"], 200.0).build(ui);
    /// size.set_on_change(|_, index| println!("size {index}"));
    /// # }
    /// ```
    pub fn set_on_change<F: FnMut(&mut Ui, usize) + 'static>(&self, mut f: F) {
        self.on_change.set(move |ui, &index| f(ui, index));
    }

    /// What a click on an option does, and an arrow key that goes to it.
    fn pick(&self, ui: &mut Ui, index: usize) {
        if self.selected.get() == Some(index) {
            return;
        }
        self.set_selected(ui, Some(index));
        self.on_change.call(ui, &index);
    }

    fn apply(&self, ui: &mut Ui) {
        let style = self.style.get();
        let selected = self.selected.get();
        let (row_h, line) = (style.row_height(), line_height(style.font_size));

        if let Some(mut f) = self.root.get_mut(ui) {
            f.geometry.height = Size::Px(style.height(self.options.len()));
        }
        for (i, option) in self.options.iter().enumerate() {
            let on = selected == Some(i);
            if let Some(mut f) = option.row.get_mut(ui) {
                f.geometry.height = Size::Px(row_h);
                f.geometry.offset = Vec2::new(0.0, i as f32 * (row_h + style.spacing));
            }
            if let Some(mut f) = option.outer.get_mut(ui) {
                f.style.color = style.empty;
                f.style.border = style.edge_width;
                f.style.border_color = if on { style.selected_edge } else { style.edge };
                f.geometry.width = Size::Px(style.size);
                f.geometry.height = Size::Px(style.size);
                f.geometry.offset = Vec2::new(0.0, (row_h - style.size) / 2.0);
            }
            if let Some(mut f) = option.dot.get_mut(ui) {
                f.visible = on;
                f.style.color = style.dot;
                f.geometry.width = Size::Px(style.dot_size);
                f.geometry.height = Size::Px(style.dot_size);
                f.geometry.offset = Vec2::new(
                    (style.size - style.dot_size) / 2.0,
                    (row_h - style.dot_size) / 2.0,
                );
            }
            if let Some(mut l) = option.label.get_mut(ui) {
                l.style.color = style.text;
                l.style.font_size = style.font_size;
                l.style.line_height = LINE_HEIGHT;
                l.style.font = style.font;
                l.geometry.height = Size::Px(line);
                l.geometry.offset = Vec2::new(style.size + style.gap, (row_h - line) / 2.0);
            }
        }
    }
}

/// Round options, one under the other, of which one is chosen by clicking it. Up, Down,
/// Home and End choose too while it has the focus, from Tab or, with `.focus_on_click(true)`, a
/// click.
///
/// ```
/// # use yoru::widgets::{RadioGroup};
/// # fn demo(ui: &mut yoru::Ui) {
/// let size = RadioGroup::new(["Small", "Medium", "Large"], 200.0)
///     .selected(1)
///     .on_change(|_, index| println!("picked {index}"))
///     .build(ui);
///
/// size.set_selected(ui, Some(2));
/// assert_eq!(size.selected(), Some(2));
/// # }
/// ```
pub struct RadioGroup {
    motion: Motion,
    labels: Vec<String>,
    width: f32,
    selected: Option<usize>,
    style: RadioStyle,
    on_change: Option<Box<dyn FnMut(&mut Ui, usize)>>,
    placement: Placement,
}

impl RadioGroup {
    pub fn new<S: Into<String>>(options: impl IntoIterator<Item = S>, width: f32) -> Self {
        Self {
            labels: options.into_iter().map(Into::into).collect(),
            width,
            selected: None,
            motion: Motion::default(),
            style: RadioStyle::default(),
            on_change: None,
            // the options have the hand, the room between them has none
            placement: Placement::new(None),
        }
    }

    pub fn selected(mut self, index: usize) -> Self {
        self.selected = Some(index);
        self
    }

    placement_builders!();

    animated_builder!(motion);

    pub fn style(mut self, style: RadioStyle) -> Self {
        self.style = style;
        self
    }

    /// Called with the index when the user chooses another option.
    ///
    /// ```
    /// # use yoru::widgets::{RadioGroup};
    /// # fn demo(ui: &mut yoru::Ui) {
    /// let themes = ["Dark", "Light"];
    /// RadioGroup::new(themes, 200.0)
    ///     .on_change(move |_, index| println!("{}", themes[index]))
    ///     .build(ui);
    /// # }
    /// ```
    pub fn on_change<F: FnMut(&mut Ui, usize) + 'static>(mut self, f: F) -> Self {
        self.on_change = Some(Box::new(f));
        self
    }

    pub fn build(self, ui: &mut Ui) -> RadioGroupHandle {
        let style = self.style;
        let keys = self.placement.takes_keys();
        let click_focuses = keys && self.placement.focus_on_click;
        let mut group = self.placement.frame(
            Size::Px(self.width),
            Size::Px(style.height(self.labels.len())),
            Color::TRANSPARENT,
        );
        // it is a target for its keys, and the room between the options stays open
        group.block_under = false;
        let root = ui.frame(group);

        let mut options = Vec::with_capacity(self.labels.len());
        root.add(ui, |ui| {
            for label in self.labels {
                let mut row = Frame::new(
                    Size::Px(self.width),
                    Size::Px(style.row_height()),
                    Color::TRANSPARENT,
                );
                row.cursor = Some(Cursor::Click);
                let row = ui.frame(row);
                let mut parts = None;
                row.add(ui, |ui| {
                    let outer = ui.frame(part(style.empty).circle());
                    let dot = ui.frame(part(style.dot).circle());
                    let text = ui.text(text::RawText::new(
                        label,
                        Size::Fill,
                        Size::Px(0.0),
                        style.font_size,
                        style.text,
                    ));
                    parts = Some((outer, dot, text));
                });
                let (outer, dot, text) = parts.expect("child_of runs its closure");
                options.push(Choice {
                    row,
                    outer,
                    dot,
                    label: text,
                });
            }
        });

        let handle = RadioGroupHandle {
            root: root,
            selected: Rc::new(Cell::new(self.selected.filter(|&i| i < options.len()))),
            options: options.into(),
            motion: self.motion,
            style: Rc::new(Cell::new(style)),
            on_change: Callback::default(),
        };
        if let Some(mut f) = self.on_change {
            handle.on_change.set(move |ui, &index| f(ui, index));
        }
        handle.apply(ui);

        for (i, option) in handle.options.iter().enumerate() {
            let inner = handle.clone();
            if let Some(mut element) = option.row.get_mut(ui) {
                element.set_on_click(move |ui, _| {
                    // the option is what was clicked, but the group is what takes the keys
                    if click_focuses {
                        let _ = inner.root.focus(ui);
                    }
                    inner.pick(ui, i);
                });
            }
            // as in a browser, Tab stops at the group and the arrows move in it
            if keys {
                let _ = option.row.set_tab_stop(ui, false);
            }
        }
        if keys {
            let inner = handle.clone();
            if let Some(mut element) = root.get_mut(ui) {
                element.set_on_key(move |ui, _, event| {
                    let count = inner.options.len();
                    if let Some(to) = step(event, inner.selected(), count, |_| true) {
                        inner.pick(ui, to);
                    }
                });
            }
        }
        handle
    }
}
