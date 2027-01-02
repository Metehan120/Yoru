use crate::common::{Callback, Place};
use std::{
    cell::{Cell, RefCell},
    rc::Rc,
};
use yoru::__private::Motion;
use yoru::widgets::Widget;

use yoru_core::{
    FrameHandle, TextHandle, Ui,
    raw_elements::frame::Frame,
    utils::{Cursor, Direction, Size, Vec2},
};

use crate::{
    GlassStyle,
    popup::{self, Popup, Row},
};

const HEIGHT: f32 = 40.0;
const GAP: f32 = 6.0;

/// Below the button, or above it when only that fits, and inside the window.
pub(crate) fn below(anchor: Vec2, button: f32, list: Vec2, window: Vec2) -> Vec2 {
    let under = anchor.y() + button + GAP;
    let over = anchor.y() - list.y() - GAP;
    let y = if under + list.y() > window.y() && over >= 0.0 {
        over
    } else {
        under
    };
    popup::inside(Vec2::new(anchor.x(), y), list, window)
}

/// Reads and changes a built `GlassDropdown`.
#[derive(Clone)]
pub struct GlassDropdownHandle {
    motion: Motion,
    /// The frame of the whole widget.
    pub root: FrameHandle,
    arrow: FrameHandle,
    style: Rc<Cell<GlassStyle>>,
    list_style: Rc<Cell<Option<GlassStyle>>>,
    label: TextHandle,
    width: f32,
    options: Rc<RefCell<Vec<String>>>,
    placeholder: Rc<RefCell<String>>,
    selected: Rc<Cell<Option<usize>>>,
    pub(crate) popup: Popup,
    on_change: Callback<usize>,
}

impl GlassDropdownHandle {
    /// The index of the chosen option, or `None` while none is.
    pub fn selected(&self) -> Option<usize> {
        self.selected.get()
    }

    /// Replaces what `on_change` runs.
    pub fn set_on_change(&self, f: impl FnMut(&mut Ui, usize) + 'static) {
        self.on_change.set(f);
    }

    /// Replaces the options, after which none is selected. An open list is closed.
    pub fn set_options<S: Into<String>>(&self, ui: &mut Ui, options: impl IntoIterator<Item = S>) {
        self.close(ui);
        *self.options.borrow_mut() = options.into_iter().map(Into::into).collect();
        self.set_selected(ui, None);
    }

    /// What it shows while nothing is selected.
    pub fn set_placeholder(&self, ui: &mut Ui, placeholder: &str) {
        *self.placeholder.borrow_mut() = placeholder.to_string();
        self.set_selected(ui, self.selected());
    }

    /// Does not call `on_change`. An option that is not there selects none.
    pub fn set_selected(&self, ui: &mut Ui, index: Option<usize>) {
        let options = self.options.borrow();
        let index = index.filter(|&i| i < options.len());
        self.selected.set(index);
        if let Some(mut label) = self.label.get_mut(ui) {
            let (text, color) = match index {
                Some(index) => (
                    options[index].clone(),
                    self.style.get().text_or(Widget::Dropdown),
                ),
                None => (
                    self.placeholder.borrow().clone(),
                    self.style.get().faint_or(Widget::Dropdown, 150),
                ),
            };
            label.text = text.into();
            label.style.color = color;
        }
    }

    /// The look of the button.
    pub fn set_style(&self, ui: &mut Ui, style: GlassStyle) {
        self.style.set(style);
        style.restyle(ui, self.root);
        if let Some(mut arrow) = self.arrow.get_mut(ui) {
            arrow.style.color = style.text_or(Widget::Dropdown);
        }
        self.set_selected(ui, self.selected());
    }

    /// The look of the list, from the next time it opens.
    pub fn set_list_style(&self, style: GlassStyle) {
        self.list_style.set(Some(style));
    }

    /// Whether the list is open.
    pub fn is_open(&self) -> bool {
        self.popup.is_open()
    }

    /// Closes the list.
    pub fn close(&self, ui: &mut Ui) {
        self.popup.close(ui);
    }

    /// Opens the list. It does nothing without options.
    pub fn open(&self, ui: &mut Ui) {
        let Some(button) = self.root.area(ui) else {
            return;
        };
        let options = self.options.borrow();
        if options.is_empty() {
            return;
        }
        let rows: Vec<Row> = options.iter().map(|option| Row::item(option)).collect();
        let size = Vec2::new(self.width, popup::height(&rows));
        let at = below(button.pos, HEIGHT, size, ui.window_size());
        let handle = self.clone();
        self.popup.open(
            ui,
            Widget::Dropdown,
            at,
            self.width,
            &rows,
            self.selected(),
            self.list_style.get(),
            self.motion,
            move |ui, index| {
                if handle.selected() == Some(index) {
                    return;
                }
                handle.set_selected(ui, Some(index));
                handle.on_change.call(ui, index);
            },
        );
        self.popup.focus(ui);
    }
}

/// A glass button that opens a list to pick one option from.
///
/// ```
/// # use yoru_glass::GlassDropdown;
/// # fn demo(ui: &mut yoru_core::Ui) {
/// GlassDropdown::new(["Low", "Medium", "High"], 200.0)
///     .selected(1)
///     .on_change(|_, index| println!("{index}"))
///     .build(ui);
/// # }
/// ```
pub struct GlassDropdown {
    motion: Motion,
    options: Vec<String>,
    selected: Option<usize>,
    placeholder: String,
    width: f32,
    place: Place,
    style: Option<GlassStyle>,
    list_style: Option<GlassStyle>,
    on_change: Option<Box<dyn FnMut(&mut Ui, usize)>>,
}

impl GlassDropdown {
    animated_builder!();

    /// A button `width` wide that opens a list of `options`.
    pub fn new<S: Into<String>>(options: impl IntoIterator<Item = S>, width: f32) -> Self {
        Self {
            motion: Motion::default(),
            options: options.into_iter().map(Into::into).collect(),
            selected: None,
            placeholder: String::new(),
            width,
            place: Place::default(),
            style: None,
            list_style: None,
            on_change: None,
        }
    }

    style_builder!(
        /// The look of the button. The list has its own, see `list_style`.
    );

    /// The look of the list.
    pub fn list_style(mut self, style: GlassStyle) -> Self {
        self.list_style = Some(style);
        self
    }

    /// The option that starts chosen, by index.
    pub fn selected(mut self, index: usize) -> Self {
        self.selected = Some(index);
        self
    }

    /// What it shows while nothing is selected.
    pub fn placeholder(mut self, placeholder: impl Into<String>) -> Self {
        self.placeholder = placeholder.into();
        self
    }

    placement_builders!();

    /// Runs with the index of the option the user chooses.
    pub fn on_change(mut self, f: impl FnMut(&mut Ui, usize) + 'static) -> Self {
        self.on_change = Some(Box::new(f));
        self
    }

    /// Adds the dropdown to `ui`.
    pub fn build(self, ui: &mut Ui) -> GlassDropdownHandle {
        let style = self.style.unwrap_or_else(|| GlassStyle {
            radius: (HEIGHT / 2.0) as u32,
            shadow_blur: 12.0,
            ..GlassStyle::of(Widget::Dropdown)
        });
        let mut button = style.frame(Size::Px(self.width), Size::Px(HEIGHT));
        button.cursor = Some(Cursor::Click);
        let root = ui.frame(button);
        crate::colors::ringed(ui, root.into());
        self.place.apply(ui, root);

        let mut label = None;
        let mut arrow = root;
        root.add(ui, |ui| {
            label = Some(ui.text(popup::label(
                Widget::Dropdown,
                String::new(),
                self.width - 52.0,
                HEIGHT,
            )));
            arrow = ui.frame(
                Frame::new(
                    Size::Px(11.0),
                    Size::Px(7.0),
                    style.text_or(Widget::Dropdown),
                )
                .triangle(Direction::Down)
                .at(Vec2::new(self.width - 28.0, (HEIGHT - 7.0) / 2.0)),
            );
        });

        let handle = GlassDropdownHandle {
            motion: self.motion,
            root: root,
            arrow,
            style: Rc::new(Cell::new(style)),
            list_style: Rc::new(Cell::new(self.list_style)),
            label: label.expect("child_of runs its closure"),
            width: self.width,
            options: Rc::new(RefCell::new(self.options)),
            placeholder: Rc::new(RefCell::new(self.placeholder)),
            selected: Rc::default(),
            popup: Popup::default(),
            on_change: Callback::new(self.on_change),
        };
        handle.set_selected(ui, self.selected);

        // keys given by the app take the place of its own
        if self.place.on_key.is_none() {
            let inner = handle.clone();
            if let Some(mut element) = root.get_mut(ui) {
                element.set_on_key(move |ui, _, event| {
                    if popup::step(event, None, 1, |_| true).is_some() {
                        inner.open(ui);
                    }
                });
            }
        }

        let inner = handle.clone();
        if let Some(mut element) = root.get_mut(ui) {
            element.set_on_click(move |ui, _| inner.open(ui));
        }
        handle
    }
}

handle_methods!(GlassDropdownHandle);
