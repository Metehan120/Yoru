use crate::widgets::motion::Motion;
use std::{cell::RefCell, rc::Rc};

use crate::widgets::TextInputStyle;
use crate::widgets::theme::{Widget, WidgetColor};
use crate::{
    FrameHandle, TextHandle, Ui,
    input::KeyEvent,
    raw_elements::{frame::Frame, text},
    utils::{Area, Backdrop, Color, Cursor, Direction, Font, Size, Vec2},
    widgets::common::{
        Callback, LINE_HEIGHT, Placement, Popup, Row, confirms, glass, line_height, row_color, step,
    },
};

/// Above everything an app is likely to stack.
pub(crate) const LAYER: u16 = 256;
/// How many options show before the list scrolls.
const VISIBLE: usize = 8;
const PADDING: f32 = 12.0;
const CHEVRON: f32 = 10.0;

/// Colors and sizes of a `Dropdown` and its list.
#[derive(Clone, Copy)]
pub struct DropdownStyle {
    pub background: Color,
    pub hover: Color,
    pub list: Color,
    pub selected: Color,
    /// The text of the selected row.
    pub selected_text: Color,
    pub text: Color,
    pub placeholder: Color,
    pub border_color: Color,
    pub border_width: f32,
    pub radius: u32,
    pub font_size: f32,
    pub font: Font,
    pub height: f32,
}

impl Default for DropdownStyle {
    fn default() -> Self {
        Self::of(Widget::Dropdown)
    }
}

impl DropdownStyle {
    /// The default with the colors of another widget, which looks like this one.
    pub(crate) fn of(widget: Widget) -> Self {
        Self {
            background: WidgetColor::Surface.of(widget, Color::hex(0x22242C)),
            hover: WidgetColor::SurfaceHover.of(widget, Color::hex(0x2E313B)),
            list: WidgetColor::Card.of(widget, Color::hex(0x1B1D24)),
            selected: widget.accent(),
            selected_text: widget.on_accent(),
            text: widget.text(),
            placeholder: WidgetColor::Faint.of(widget, Color::hex(0x9A9DAA)),
            border_color: WidgetColor::Border.of(widget, Color::hex(0x3A3D48)),
            border_width: 1.0,
            radius: 8,
            font_size: 15.0,
            font: Font::Default,
            height: 36.0,
        }
    }
}

/// A field that looks like the button of a `Dropdown`.
impl From<DropdownStyle> for TextInputStyle {
    fn from(style: DropdownStyle) -> Self {
        Self {
            background: style.background,
            text: style.text,
            placeholder: style.placeholder,
            caret: style.text,
            selection: style.selected.alpha(90),
            focus: style.selected,
            border_color: style.border_color,
            border_width: style.border_width,
            radius: style.radius,
            height: style.height,
            padding: PADDING,
            font_size: style.font_size,
            font: style.font,
            ..Self::default()
        }
    }
}

struct State {
    motion: Motion,
    options: Vec<String>,
    selected: Option<usize>,
    placeholder: String,
    width: f32,
    style: DropdownStyle,
    backdrop: Option<Backdrop>,
    open: Option<Popup>,
}

/// Reads and changes a built `Dropdown`.
#[derive(Clone)]
pub struct DropdownHandle {
    pub root: FrameHandle,
    label: TextHandle,
    chevron: FrameHandle,
    state: Rc<RefCell<State>>,
    on_change: Callback<usize>,
}

handle_methods!(DropdownHandle);

impl DropdownHandle {
    pub fn selected(&self) -> Option<usize> {
        self.state.borrow().selected
    }

    /// An index out of range selects nothing. Does not call `on_change`.
    pub fn set_selected(&self, ui: &mut Ui, selected: Option<usize>) {
        {
            let mut state = self.state.borrow_mut();
            state.selected = selected.filter(|&i| i < state.options.len());
        }
        self.show_selected(ui);
    }

    /// Replaces the options, closes the list and clears the selection.
    pub fn set_options<S: Into<String>>(&self, ui: &mut Ui, options: impl IntoIterator<Item = S>) {
        self.close(ui);
        {
            let mut state = self.state.borrow_mut();
            state.options = options.into_iter().map(Into::into).collect();
            state.selected = None;
        }
        self.show_selected(ui);
    }

    /// What it shows while nothing is selected.
    pub fn set_placeholder(&self, ui: &mut Ui, placeholder: &str) {
        self.state.borrow_mut().placeholder = placeholder.to_string();
        self.show_selected(ui);
    }

    /// Restyles the button and the list, which is closed if it is open.
    pub fn set_style(&self, ui: &mut Ui, style: DropdownStyle) {
        self.close(ui);
        self.state.borrow_mut().style = style;
        self.apply(ui);
    }

    pub fn change_cursor(&self, ui: &mut Ui, cursor: Cursor) {
        let _ = self.root.set_cursor(ui, cursor);
    }

    /// Replaces the handler:
    ///
    /// ```
    /// # use yoru::{widgets::Dropdown};
    /// # fn demo(ui: &mut yoru::Ui) {
    /// let priority = Dropdown::new(["Low", "High"], 200.0).build(ui);
    /// priority.set_on_change(|_, index| println!("priority {index}"));
    /// # }
    /// ```
    pub fn set_on_change<F: FnMut(&mut Ui, usize) + 'static>(&self, mut f: F) {
        self.on_change.set(move |ui, &index| f(ui, index));
    }

    pub fn is_open(&self) -> bool {
        self.state.borrow().open.is_some()
    }

    /// Shows the list, unless there are no options. A click outside or Escape closes it. The list
    /// has the focus while it is open: the arrow keys, Home and End move in it, and Enter or Space
    /// picks.
    pub fn open(&self, ui: &mut Ui) {
        if self.is_open() || self.state.borrow().options.is_empty() {
            return;
        }
        let Some(button) = self.root.area(ui) else {
            return;
        };
        let mut popup = self.build_list(ui, button);
        popup.active = self.selected();
        let list = popup.list;
        self.state.borrow_mut().open = Some(popup);
        let _ = list.focus(ui);
    }

    pub fn close(&self, ui: &mut Ui) {
        let open = self.state.borrow_mut().open.take();
        if let Some(popup) = open {
            popup.close(ui);
        }
    }

    /// A key while the list is open.
    fn key(&self, ui: &mut Ui, event: &KeyEvent) {
        let mut state = self.state.borrow_mut();
        let (row, count) = (state.style.height, state.options.len());
        let Some(popup) = &mut state.open else {
            return;
        };
        if let Some(to) = popup.step(ui, event) {
            // a list that cannot scroll would only be shifted
            if count > VISIBLE {
                let top = to as f32 * row;
                let room = (VISIBLE - 1) as f32 * row;
                let scroll = popup.list.scroll(ui).map_or(0.0, |s| s.y());
                popup
                    .list
                    .set_scroll(ui, Vec2::new(0.0, scroll.clamp(top - room, top)));
            }
        } else if let Some(index) = popup.active.filter(|_| confirms(event)) {
            drop(state);
            self.pick(ui, index);
        }
    }

    fn pick(&self, ui: &mut Ui, index: usize) {
        self.close(ui);
        if self.selected() != Some(index) {
            self.set_selected(ui, Some(index));
            self.on_change.call(ui, &index);
        }
    }

    /// Gives the button its style. The list takes it when it opens.
    fn apply(&self, ui: &mut Ui) {
        let (style, width) = {
            let state = self.state.borrow();
            (state.style, state.width)
        };
        if let Some(mut f) = self.root.get_mut(ui) {
            f.geometry.height = Size::Px(style.height);
            f.style.color = style.background;
            f.style.radius = style.radius.into();
            f.style.border = style.border_width;
            f.style.border_color = style.border_color;
            let motion = self.state.borrow().motion;
            motion.hover(&mut f, self.root, style.background, style.hover);
        }
        if let Some(mut l) = self.label.get_mut(ui) {
            let line = line_height(style.font_size);
            l.style.font_size = style.font_size;
            l.style.font = style.font;
            l.geometry.height = Size::Px(line);
            l.geometry.offset = Vec2::new(PADDING, (style.height - line) / 2.0);
        }
        if let Some(mut f) = self.chevron.get_mut(ui) {
            f.style.color = style.placeholder;
            f.geometry.offset = Vec2::new(
                width - PADDING - CHEVRON,
                (style.height - CHEVRON * 0.6) / 2.0,
            );
        }
        self.show_selected(ui);
    }

    fn show_selected(&self, ui: &mut Ui) {
        let state = self.state.borrow();
        let (label, color) = match state.selected {
            Some(i) => (&state.options[i], state.style.text),
            None => (&state.placeholder, state.style.placeholder),
        };
        if let Some(mut l) = self.label.get_mut(ui) {
            l.text = label.clone().into();
            l.style.color = color;
        }
    }

    /// The list goes in a root of its own, so no parent clips it, over a backdrop that closes it
    /// and keeps the input from what is behind.
    ///
    /// It is as wide as the button is, which a layout may have made different from the width the
    /// dropdown was created with, and falls back to that before anything is laid out.
    fn build_list(&self, ui: &mut Ui, button: Area) -> Popup {
        let state = self.state.borrow();
        let style = state.style;
        let width = if button.size.x() > 0.0 {
            button.size.x()
        } else {
            state.width
        };
        let row = style.height;
        let height = row * state.options.len().min(VISIBLE) as f32;
        let at = place(
            button.pos,
            if button.size.y() > 0.0 {
                button.size.y()
            } else {
                row
            },
            Vec2::new(width, height),
            ui.window_size(),
        );

        let mut backdrop = Frame::new(Size::Fill, Size::Fill, Color::TRANSPARENT).block_input(true);
        backdrop.geometry.layer = LAYER;
        let handle = self.clone();
        backdrop.set_on_click(move |ui, _| handle.close(ui));

        let ui = &mut ui.at_root();
        let backdrop = ui.frame(backdrop);
        let mut list = backdrop;
        let mut rows = Vec::with_capacity(state.options.len());
        backdrop.add(ui, |ui| {
            let mut frame = Frame::new(Size::Px(width), Size::Px(height), style.list)
                .at(at)
                .radius(style.radius)
                .border(style.border_width, style.border_color)
                .shadow(Vec2::new(0.0, 8.0), 18.0, Color::rgba(0, 0, 0, 140))
                .scrollable(state.options.len() > VISIBLE)
                .round_clip(true)
                .block_input(true);
            frame = glass(frame, state.backdrop);
            // Escape is for closing it
            frame.escape = false;
            let handle = self.clone();
            frame.set_on_key(move |ui, _, event| handle.key(ui, event));
            list = ui.frame(frame);
            state.motion.slide(ui, list, at, Vec2::new(0.0, -8.0));
            list.add(ui, |ui| {
                for (i, option) in state.options.iter().enumerate() {
                    let selected = state.selected == Some(i);
                    // the selected row keeps its color under the pointer, its text is for that one
                    let (rest, active) = if selected {
                        (style.selected, style.selected)
                    } else {
                        (row_color(style.list, state.backdrop), style.hover)
                    };
                    let mut item = Frame::new(Size::Px(width), Size::Px(row), rest)
                        .at(Vec2::new(0.0, i as f32 * row))
                        .radius(style.radius);
                    item.cursor = Some(Cursor::Click);
                    let handle = self.clone();
                    item.set_on_hover(move |ui, _| {
                        if let Some(popup) = &mut handle.state.borrow_mut().open {
                            popup.activate(ui, Some(i));
                        }
                    });
                    let handle = self.clone();
                    item.set_on_leave(move |ui, _| {
                        if let Some(popup) = &mut handle.state.borrow_mut().open {
                            popup.leave(ui, i);
                        }
                    });
                    let handle = self.clone();
                    item.set_on_click(move |ui, _| handle.pick(ui, i));
                    let item = ui.frame(item);
                    rows.push(Row {
                        id: item,
                        rest,
                        active,
                        enabled: true,
                    });
                    item.add(ui, |ui| {
                        let mut label = line(option.clone(), width - 2.0 * PADDING, &style);
                        if selected {
                            label.style.color = style.selected_text;
                        }
                        ui.text(label);
                    });
                }
            });
            // a selection further down is brought to the middle, and layout stops at the ends. It
            // does not for a list that cannot scroll, which would only be shifted
            if let Some(i) = state.selected.filter(|_| state.options.len() > VISIBLE) {
                let above = (VISIBLE / 2) as f32;
                list.set_scroll(ui, Vec2::new(0.0, (i as f32 - above) * row));
            }
        });
        let handle = self.clone();
        Popup::new(ui, backdrop, list, rows, move |ui| handle.close(ui))
    }
}

/// A line of text centered in a row of the style's height.
fn line(text: String, width: f32, style: &DropdownStyle) -> text::RawText {
    let height = line_height(style.font_size);
    text::RawText::new(
        text,
        Size::Px(width.max(0.0)),
        Size::Px(height),
        style.font_size,
        style.text,
    )
    .font(style.font)
    .line_height(LINE_HEIGHT)
    .at(Vec2::new(PADDING, (style.height - height) / 2.0))
}

/// Below the button, or above it when only that fits, and inside the window.
pub(crate) fn place(anchor: Vec2, button: f32, list: Vec2, window: Vec2) -> Vec2 {
    let below = anchor.y() + button + 4.0;
    let above = anchor.y() - list.y() - 4.0;
    let y = if below + list.y() > window.y() && above >= 0.0 {
        above
    } else {
        below
    };
    Vec2::new(anchor.x().min(window.x() - list.x()).max(0.0), y)
}

/// A button that opens a list to pick one option from. Long lists scroll. Enter,
/// Space and the arrow keys open it too while it has the focus, from Tab or, with
/// `.focus_on_click(true)`, a click.
///
/// ```
/// # use yoru::{widgets::Dropdown};
/// # fn demo(ui: &mut yoru::Ui) {
/// Dropdown::new(["Low", "Medium", "High"], 200.0)
///     .selected(1)
///     .on_change(|_, index| println!("picked {index}"))
///     .build(ui);
/// # }
/// ```
pub struct Dropdown {
    motion: Motion,
    options: Vec<String>,
    selected: Option<usize>,
    placeholder: String,
    width: f32,
    style: DropdownStyle,
    on_change: Option<Box<dyn FnMut(&mut Ui, usize)>>,
    placement: Placement,
}

impl Dropdown {
    pub fn new<S: Into<String>>(options: impl IntoIterator<Item = S>, width: f32) -> Self {
        Self {
            options: options.into_iter().map(Into::into).collect(),
            selected: None,
            placeholder: "Select…".to_string(),
            motion: Motion::default(),
            width,
            style: DropdownStyle::default(),
            on_change: None,
            placement: Placement::new(Some(Cursor::Click)),
        }
    }

    placement_builders!();

    pub fn selected(mut self, index: usize) -> Self {
        self.selected = Some(index);
        self
    }

    pub fn placeholder(mut self, placeholder: impl Into<String>) -> Self {
        self.placeholder = placeholder.into();
        self
    }

    animated_builder!(motion);

    backdrop_builder!("the button and the list", placement.backdrop);

    pub fn style(mut self, style: DropdownStyle) -> Self {
        self.style = style;
        self
    }

    /// Called with the index when another option is picked.
    ///
    /// ```
    /// # use yoru::{widgets::Dropdown};
    /// # fn demo(ui: &mut yoru::Ui) {
    /// let sizes = ["Small", "Large"];
    /// Dropdown::new(sizes, 200.0)
    ///     .on_change(move |_, index| println!("{}", sizes[index]))
    ///     .build(ui);
    /// # }
    /// ```
    pub fn on_change<F: FnMut(&mut Ui, usize) + 'static>(mut self, f: F) -> Self {
        self.on_change = Some(Box::new(f));
        self
    }

    pub fn build(self, ui: &mut Ui) -> DropdownHandle {
        let (style, width) = (self.style, self.width);
        let keys = self.placement.takes_keys();
        let root = ui.frame(self.placement.frame(
            Size::Px(width),
            Size::Px(style.height),
            style.background,
        ));

        let mut parts = None;
        root.add(ui, |ui| {
            let label = ui.text(line(String::new(), width - 3.0 * PADDING - CHEVRON, &style));
            let size = (Size::Px(CHEVRON), Size::Px(CHEVRON * 0.6));
            let chevron =
                ui.frame(Frame::new(size.0, size.1, style.placeholder).triangle(Direction::Down));
            parts = Some((label, chevron));
        });
        let (label, chevron) = parts.expect("child_of runs its closure");

        let handle = DropdownHandle {
            root: root,
            label,
            chevron,
            state: Rc::new(RefCell::new(State {
                selected: self.selected.filter(|&i| i < self.options.len()),
                options: self.options,
                placeholder: self.placeholder,
                width,
                style,
                backdrop: self.placement.backdrop,
                open: None,
                motion: self.motion,
            })),
            on_change: Callback::default(),
        };
        if let Some(mut f) = self.on_change {
            handle.on_change.set(move |ui, &index| f(ui, index));
        }
        handle.apply(ui);

        let inner = handle.clone();
        if let Some(mut frame) = root.get_mut(ui) {
            frame.set_on_click(move |ui, _| inner.open(ui));
            if keys {
                let inner = handle.clone();
                frame.set_on_key(move |ui, _, event| {
                    if confirms(event) || step(event, None, 1, |_| true).is_some() {
                        inner.open(ui);
                    }
                });
            }
        }
        handle
    }
}
