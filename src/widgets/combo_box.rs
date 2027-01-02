use crate::UiError;
use std::{cell::RefCell, rc::Rc, time::Duration};

use crate::widgets::theme::Widget;
use crate::{
    EventId, FrameHandle, Ui,
    input::{Key, KeyEvent, NamedKey},
    raw_elements::{
        frame::{Frame, Shadow},
        text::RawText,
    },
    utils::{Backdrop, Color, Cursor, Direction, Font, Size, Vec2},
    widgets::{
        DropdownStyle, TextInput, TextInputHandle, TextInputStyle, VirtualHandle, VirtualList,
        VirtualListStyle,
        common::{
            Callback, LINE_HEIGHT, Placement, after_layout, line_height, part, row_color, set_part,
            step,
        },
        dropdown::{LAYER, place},
    },
};

/// Look of a `ComboBox`. One made from a `DropdownStyle` looks like that `Dropdown`.
///
/// ```
/// # use yoru::{widgets::{ComboBox, ComboBoxStyle, DropdownStyle}, utils::Color};
/// # fn demo(ui: &mut yoru::Ui) {
/// let style = ComboBoxStyle {
///     visible_rows: 5,
///     radius: 0,
///     ..DropdownStyle::default().into()
/// };
/// ComboBox::new(["Ankara", "Berlin"], 240.0).style(style).build(ui);
/// # }
/// ```
#[derive(Clone, Copy)]
pub struct ComboBoxStyle {
    pub field: TextInputStyle,
    pub arrow: Color,
    pub arrow_size: Vec2,
    /// The list, and what follows is about it too.
    pub list: Color,
    pub border_color: Color,
    pub border_width: f32,
    pub radius: u32,
    /// Alpha 0 for no shadow.
    pub shadow: Color,
    pub text: Color,
    pub font_size: f32,
    pub font: Font,
    /// The option that Enter picks.
    pub hover: Color,
    pub selected: Color,
    pub selected_text: Color,
    pub row_height: f32,
    /// The room left and right of an option's text.
    pub padding: f32,
    /// How many options show before the list scrolls.
    pub visible_rows: usize,
}

impl Default for ComboBoxStyle {
    fn default() -> Self {
        DropdownStyle::of(Widget::ComboBox).into()
    }
}

impl From<DropdownStyle> for ComboBoxStyle {
    fn from(style: DropdownStyle) -> Self {
        let field = TextInputStyle::from(style);
        Self {
            field,
            arrow: style.placeholder,
            arrow_size: Vec2::new(10.0, 6.0),
            list: style.list,
            border_color: style.border_color,
            border_width: style.border_width,
            radius: style.radius,
            shadow: Color::rgba(0, 0, 0, 140),
            text: style.text,
            font_size: style.font_size,
            font: style.font,
            hover: style.hover,
            selected: style.selected,
            selected_text: style.selected_text,
            row_height: style.height,
            padding: field.padding,
            visible_rows: 8,
        }
    }
}

struct ComboOption {
    text: String,
    /// What is searched in.
    lower: String,
}

struct State {
    options: Vec<ComboOption>,
    selected: Option<usize>,
    placeholder: String,
    /// The options that fit what is typed.
    matches: Vec<usize>,
    /// The one of `matches` that Enter picks.
    active: Option<usize>,
    style: ComboBoxStyle,
    backdrop: Option<Backdrop>,
    open: Option<VirtualHandle>,
    /// Closes the open list on Escape.
    escape: Option<EventId>,
}

impl State {
    fn filter(&mut self, typed: &str) {
        let typed = typed.trim().to_lowercase();
        self.matches = (0..self.options.len())
            .filter(|&i| self.options[i].lower.contains(&typed))
            .collect();
        self.active = if typed.is_empty() {
            self.selected
        } else {
            (!self.matches.is_empty()).then_some(0)
        };
    }

    fn color(&self, row: usize) -> Color {
        if self.selected == self.matches.get(row).copied() {
            self.style.selected
        } else if self.active == Some(row) {
            self.style.hover
        } else {
            row_color(self.style.list, self.backdrop)
        }
    }
}

fn to_options<S: Into<String>>(options: impl IntoIterator<Item = S>) -> Vec<ComboOption> {
    let option = |text: String| ComboOption {
        lower: text.to_lowercase(),
        text,
    };
    options
        .into_iter()
        .map(|text| option(text.into()))
        .collect()
}

/// Reads and changes a built `ComboBox`.
#[derive(Clone)]
pub struct ComboBoxHandle {
    pub root: FrameHandle,
    input: TextInputHandle,
    arrow: FrameHandle,
    state: Rc<RefCell<State>>,
    on_change: Callback<usize>,
}

handle_methods!(ComboBoxHandle);

impl ComboBoxHandle {
    /// Gives it the focus, which opens the list.
    pub fn focus(&self, ui: &mut Ui) -> Result<(), UiError> {
        self.input.focus(ui)
    }

    pub fn is_open(&self) -> bool {
        self.state.borrow().open.is_some()
    }

    /// The number of the selected option among all of them.
    pub fn selected(&self) -> Option<usize> {
        self.state.borrow().selected
    }

    /// An index out of range selects nothing. Does not call `on_change`.
    pub fn set_selected(&self, ui: &mut Ui, selected: Option<usize>) {
        let mut state = self.state.borrow_mut();
        state.selected = selected.filter(|&i| i < state.options.len());
        drop(state);
        self.close(ui);
        self.rest(ui);
    }

    /// Replaces the options, closes the list and clears the selection.
    pub fn set_options<S: Into<String>>(&self, ui: &mut Ui, options: impl IntoIterator<Item = S>) {
        self.state.borrow_mut().options = to_options(options);
        self.set_selected(ui, None);
    }

    pub fn set_on_change<F: FnMut(&mut Ui, usize) + 'static>(&self, mut f: F) {
        self.on_change.set(move |ui, &index| f(ui, index));
    }

    /// What it shows while nothing is selected.
    pub fn set_placeholder(&self, ui: &mut Ui, placeholder: &str) {
        self.state.borrow_mut().placeholder = placeholder.to_string();
        // with a selection that is there while it is typed in
        if self.selected().is_none() {
            self.input.set_placeholder(ui, placeholder);
        }
    }

    /// Restyles the field and the list, which is closed if it is open.
    pub fn set_style(&self, ui: &mut Ui, style: impl Into<ComboBoxStyle>) {
        self.close(ui);
        let style = style.into();
        self.state.borrow_mut().style = style;
        self.input.set_style(ui, style.field);
        self.place_arrow(ui);
    }

    /// Closes the list if it is open.
    pub fn set_width(&self, ui: &mut Ui, width: f32) {
        self.close(ui);
        self.input.set_width(ui, width);
        self.place_arrow(ui);
    }

    fn place_arrow(&self, ui: &mut Ui) {
        let style = self.state.borrow().style;
        let (size, padding) = (style.arrow_size, style.field.padding);
        self.input.set_trailing(ui, size.x() + padding);
        let at = Vec2::new(
            self.input.width() - padding - size.x(),
            (style.field.height - size.y()) / 2.0,
        );
        set_part(ui, self.arrow, at, size, style.arrow);
    }

    /// Shows the selected option, as it does without the focus.
    fn rest(&self, ui: &mut Ui) {
        let state = self.state.borrow();
        let text = state.selected.map_or("", |i| &state.options[i].text);
        self.input.set_placeholder(ui, &state.placeholder);
        self.input.set_text(ui, text);
    }

    pub(super) fn focused(&self, ui: &mut Ui, focused: bool) {
        if !focused {
            self.rest(ui);
            // not now, or the click on an option that took the focus would find no list
            let handle = self.clone();
            ui.timeout(Duration::ZERO, move |ui| {
                if ui.focused() != Some(handle.root.id) {
                    handle.close(ui);
                }
            });
            return;
        }
        // the field is free to type in, with the selected option behind it
        let state = self.state.borrow();
        if let Some(i) = state.selected {
            self.input.set_placeholder(ui, &state.options[i].text);
        }
        drop(state);
        self.input.set_text(ui, "");
        self.search(ui, "");
    }

    /// Shows the options that fit, under the field.
    fn search(&self, ui: &mut Ui, typed: &str) {
        let mut state = self.state.borrow_mut();
        state.filter(typed);
        let count = state.matches.len();
        let (style, backdrop) = (state.style, state.backdrop);
        let (open, active) = (state.open.clone(), state.active);
        drop(state);
        let Some(field) = self.root.area(ui).filter(|_| count > 0) else {
            self.close(ui);
            return;
        };

        // a layout can have made it another width, and before one it has none
        let width = if field.size.x() > 0.0 {
            field.size.x()
        } else {
            self.input.width()
        };
        let size = Vec2::new(
            width,
            style.row_height * count.min(style.visible_rows.max(1)) as f32,
        );
        let at = place(field.pos, field.size.y(), size, ui.window_size());
        let list = match open.filter(|list| !list.list.is_stale(ui)) {
            Some(list) => {
                if let Some(mut frame) = list.list.get_mut(ui) {
                    frame.geometry.offset = at;
                    frame.geometry.height = Size::Px(size.y());
                }
                list.set_count(ui, count);
                list
            }
            None => {
                let list = self.build_list(ui, at, size, count, style, backdrop);
                let handle = self.clone();
                let escape = ui.on_escape(move |ui| {
                    // a field that is left closes its list
                    if ui.focused() == Some(handle.root.id) {
                        ui.blur();
                    }
                    handle.close(ui);
                });
                let mut state = self.state.borrow_mut();
                (state.open, state.escape) = (Some(list.clone()), Some(escape));
                drop(state);
                list
            }
        };
        list.list.set_scroll(ui, Vec2::ZERO);
        if let Some(row) = active {
            list.scroll_to_row(ui, row);
        }
    }

    /// The list goes in a root of its own, so no parent clips it.
    fn build_list(
        &self,
        ui: &mut Ui,
        at: Vec2,
        size: Vec2,
        count: usize,
        style: ComboBoxStyle,
        backdrop: Option<Backdrop>,
    ) -> VirtualHandle {
        let ui = &mut ui.at_root();
        let handle = self.clone();
        let mut list = VirtualList::new(size.x(), size.y())
            .at(at)
            .count(count)
            .style(VirtualListStyle {
                background: style.list,
                radius: style.radius,
                gap: 0.0,
                ..VirtualListStyle::default()
            })
            .round_clip(true)
            .row(move |ui, row, _| handle.add_row(ui, row));
        if let Some(backdrop) = backdrop {
            list = list.backdrop(backdrop);
        }
        let list = list.build(ui);
        if let Some(mut frame) = list.list.get_mut(ui) {
            frame.geometry.layer = LAYER;
            frame.style.border = style.border_width;
            frame.style.border_color = style.border_color;
            frame.style.shadow = Some(Shadow {
                offset: Vec2::new(0.0, 8.0),
                blur: 18.0,
                color: style.shadow,
            });
        }
        // it is not inside of the field, so it has to follow when that is removed or hidden
        let handle = self.clone();
        list.list.on_update(ui, move |ui, _| {
            if !handle.root.is_shown(ui) {
                handle.close(ui);
            }
        });
        // and when that moves, by scrolling or with the window
        let (handle, id) = (self.clone(), list.list);
        after_layout(ui, id, move |ui| {
            let (Some(field), Some(list)) = (handle.root.area(ui), id.area(ui)) else {
                return;
            };
            let to = place(field.pos, field.size.y(), list.size, ui.window_size());
            if let Some(mut frame) = id.get_mut(ui)
                && frame.geometry.offset != to
            {
                frame.geometry.offset = to;
            }
        });
        list
    }

    fn add_row(&self, ui: &mut Ui, row: usize) {
        let state = self.state.borrow();
        let Some(&option) = state.matches.get(row) else {
            return;
        };
        let style = state.style;
        let mut frame = Frame::new(Size::Fill, Size::Px(style.row_height), state.color(row));
        frame.cursor = Some(Cursor::Click);
        let handle = self.clone();
        frame.add_on_hover(move |ui, _| handle.activate(ui, row));
        let handle = self.clone();
        frame.set_on_click(move |ui, _| handle.pick(ui, row));
        let frame = ui.frame(frame);
        frame.add(ui, |ui| {
            let text = state.options[option].text.clone();
            let color = if state.selected == Some(option) {
                style.selected_text
            } else {
                style.text
            };
            let height = line_height(style.font_size);
            let width = (self.input.width() - 2.0 * style.padding).max(0.0);
            let label = RawText::new(
                text,
                Size::Px(width),
                Size::Px(height),
                style.font_size,
                color,
            );
            let at = Vec2::new(style.padding, (style.row_height - height) / 2.0);
            ui.text(label.font(style.font).line_height(LINE_HEIGHT).at(at));
        });
    }

    /// Moves the highlight.
    fn activate(&self, ui: &mut Ui, row: usize) {
        let mut state = self.state.borrow_mut();
        state.active = Some(row);
        for (i, id) in state.open.iter().flat_map(VirtualHandle::built) {
            if let Some(&id) = id.children(ui).first()
                && let Some(mut frame) = ui.frame_mut(id)
            {
                frame.style.color = state.color(i);
            }
        }
    }

    fn key(&self, ui: &mut Ui, event: &KeyEvent) {
        let arrows = [NamedKey::ArrowUp, NamedKey::ArrowDown].map(Key::Named);
        let state = self.state.borrow();
        let Some(list) = state.open.clone() else {
            return;
        };
        let to = step(event, state.active, state.matches.len(), |_| true);
        drop(state);
        if let Some(row) = to.filter(|_| arrows.contains(&event.logical_key)) {
            self.activate(ui, row);
            list.scroll_to_row(ui, row);
        }
    }

    fn pick(&self, ui: &mut Ui, row: usize) {
        let mut state = self.state.borrow_mut();
        let Some(&option) = state.matches.get(row) else {
            return;
        };
        let changed = state.selected.replace(option) != Some(option);
        drop(state);
        if ui.focused() == Some(self.root.id) {
            ui.blur();
        }
        self.close(ui);
        self.rest(ui);
        if changed {
            self.on_change.call(ui, &option);
        }
    }

    fn close(&self, ui: &mut Ui) {
        let mut state = self.state.borrow_mut();
        let (open, escape) = (state.open.take(), state.escape.take());
        drop(state);
        if let Some(escape) = escape {
            let _ = ui.remove_event(escape);
        }
        if let Some(list) = open {
            let _ = list.list.remove(ui);
        }
    }
}

/// A `Dropdown` to type in, which shows only the options that have what was typed in them. It
/// builds the rows that can be seen, so there can be thousands.
///
/// It opens when it gets the focus. The arrow keys move in the list, Enter picks, and Escape or a
/// click somewhere else leaves everything as it was.
///
/// ```
/// # use yoru::widgets::ComboBox;
/// # fn demo(ui: &mut yoru::Ui) {
/// let cities = ["Ankara", "Berlin", "Istanbul", "Tokyo"];
/// ComboBox::new(cities, 240.0)
///     .placeholder("City")
///     .on_change(move |_, index| println!("{}", cities[index]))
///     .build(ui);
/// # }
/// ```
pub struct ComboBox {
    options: Vec<ComboOption>,
    selected: Option<usize>,
    placeholder: String,
    width: f32,
    style: ComboBoxStyle,
    placement: Placement,
    on_change: Callback<usize>,
}

impl ComboBox {
    pub fn new<S: Into<String>>(options: impl IntoIterator<Item = S>, width: f32) -> Self {
        Self {
            options: to_options(options),
            selected: None,
            placeholder: "Search…".to_string(),
            width,
            style: ComboBoxStyle::default(),
            placement: Placement::new(Some(Cursor::Select)),
            on_change: Callback::default(),
        }
    }

    placement_builders!();
    backdrop_builder!("the field and the list", placement.backdrop);

    pub fn selected(mut self, index: usize) -> Self {
        self.selected = Some(index);
        self
    }

    /// What it shows while nothing is selected.
    pub fn placeholder(mut self, placeholder: impl Into<String>) -> Self {
        self.placeholder = placeholder.into();
        self
    }

    /// A `ComboBoxStyle`, or a `DropdownStyle` to look like a `Dropdown`.
    pub fn style(mut self, style: impl Into<ComboBoxStyle>) -> Self {
        self.style = style.into();
        self
    }

    /// Called with the number of the option among all of them when another one is picked.
    pub fn on_change<F: FnMut(&mut Ui, usize) + 'static>(self, mut f: F) -> Self {
        self.on_change.set(move |ui, &index| f(ui, index));
        self
    }

    pub fn build(self, ui: &mut Ui) -> ComboBoxHandle {
        let style = self.style;
        let backdrop = self.placement.backdrop;
        let input = TextInput::new(self.width)
            .style(style.field)
            .placed(self.placement)
            .build(ui);
        let mut arrow = input.root;
        input.root.add(ui, |ui| {
            arrow = ui.frame(part(style.arrow).triangle(Direction::Down));
        });

        let handle = ComboBoxHandle {
            root: input.root,
            input: input.without_callbacks(),
            arrow,
            state: Rc::new(RefCell::new(State {
                selected: None,
                options: self.options,
                placeholder: self.placeholder,
                matches: Vec::new(),
                active: None,
                style,
                backdrop,
                open: None,
                escape: None,
            })),
            on_change: self.on_change,
        };
        handle.place_arrow(ui);
        handle.set_selected(ui, self.selected);

        let inner = handle.clone();
        input
            .on_focus
            .set(move |ui, &focused| inner.focused(ui, focused));
        let inner = handle.clone();
        input.on_key.set(move |ui, event| inner.key(ui, event));
        let inner = handle.clone();
        input.set_on_change(move |ui, text| inner.search(ui, text));
        let inner = handle.clone();
        input.set_on_submit(move |ui, _| {
            let active = inner.state.borrow().active;
            if let Some(row) = active {
                inner.pick(ui, row);
            }
        });
        handle
    }
}
