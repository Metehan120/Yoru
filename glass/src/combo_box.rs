use crate::common::{Callback, Place};
use std::{
    cell::{Cell, OnceCell, RefCell},
    rc::Rc,
    time::Duration,
};
use yoru::__private::Motion;
use yoru::widgets::Widget;
use yoru_core::UiError;

use yoru::widgets::{TextInput, TextInputHandle};
use yoru_core::{
    FrameHandle, Ui,
    input::{ElementState, Key, NamedKey},
    raw_elements::frame::Frame,
    utils::{Color, Cursor, Direction, Size, Vec2},
};

use crate::{
    GlassStyle,
    dropdown::below,
    popup::{self, Popup, Row},
    wrapped::{field, field_glass, restyle_field, unhook},
};

const HEIGHT: f32 = 40.0;

/// The options that have `typed` in them, whatever the case.
pub(crate) fn matching(options: &[String], typed: &str) -> Vec<usize> {
    let typed = typed.to_lowercase();
    (0..options.len())
        .filter(|&i| options[i].to_lowercase().contains(&typed))
        .collect()
}

/// Reads and changes a built `GlassComboBox`.
#[derive(Clone)]
pub struct GlassComboBoxHandle {
    motion: Motion,
    /// The frame of the whole widget.
    pub root: FrameHandle,
    pub(crate) input: TextInputHandle,
    arrow: FrameHandle,
    list_style: Rc<Cell<Option<GlassStyle>>>,
    width: Rc<Cell<f32>>,
    options: Rc<RefCell<Vec<String>>>,
    selected: Rc<Cell<Option<usize>>>,
    pub(crate) popup: Popup,
    on_change: Callback<usize>,
}

impl GlassComboBoxHandle {
    /// The index of the chosen option, or `None` while none is.
    pub fn selected(&self) -> Option<usize> {
        self.selected.get()
    }

    /// Does not call `on_change`.
    pub fn set_on_change(&self, f: impl FnMut(&mut Ui, usize) + 'static) {
        self.on_change.set(f);
    }

    /// Does not call `on_change`. An option that is not there selects none.
    pub fn set_selected(&self, ui: &mut Ui, index: Option<usize>) {
        let options = self.options.borrow();
        let index = index.filter(|&i| i < options.len());
        self.selected.set(index);
        let text = index.map_or("", |i| &options[i]);
        self.input.set_text(ui, text);
    }

    /// Replaces the options, after which none is selected. An open list is closed.
    pub fn set_options<S: Into<String>>(&self, ui: &mut Ui, options: impl IntoIterator<Item = S>) {
        self.popup.close(ui);
        *self.options.borrow_mut() = options.into_iter().map(Into::into).collect();
        self.set_selected(ui, None);
    }

    /// The look of the field.
    pub fn set_style(&self, ui: &mut Ui, style: GlassStyle) {
        restyle_field(ui, Widget::ComboBox, &self.input, style);
        for &mark in ui.children(self.arrow.id).to_vec().iter() {
            if let Some(mut mark) = ui.frame_mut(mark) {
                mark.style.color = style.text_or(Widget::ComboBox);
            }
        }
    }

    /// The look of the list, from the next time it opens.
    pub fn set_list_style(&self, style: GlassStyle) {
        self.list_style.set(Some(style));
    }

    /// Changes what the empty field says.
    pub fn set_placeholder(&self, ui: &mut Ui, placeholder: &str) {
        self.input.set_placeholder(ui, placeholder);
    }

    /// Closes the list if it is open.
    pub fn set_width(&self, ui: &mut Ui, width: f32) {
        self.popup.close(ui);
        self.width.set(width);
        if let Some(mut root) = self.root.get_mut(ui) {
            root.geometry.width = Size::Px(width);
        }
        self.input.set_width(ui, width);
        if let Some(mut arrow) = self.arrow.get_mut(ui) {
            arrow.geometry.offset = Vec2::new(width - HEIGHT, 0.0);
        }
    }

    /// Gives the field the focus.
    pub fn focus(&self, ui: &mut Ui) -> Result<(), UiError> {
        self.input.focus(ui)
    }

    /// Whether the list is open.
    pub fn is_open(&self) -> bool {
        self.popup.is_open()
    }

    /// Closes the list.
    pub fn close(&self, ui: &mut Ui) {
        self.popup.close(ui);
    }

    /// Lists the options that fit `typed`, or closes the list if none does.
    pub(crate) fn show(&self, ui: &mut Ui, typed: &str) {
        let options = self.options.borrow();
        let found = matching(&options, typed);
        let Some(area) = self.root.area(ui).filter(|_| !found.is_empty()) else {
            self.popup.close(ui);
            return;
        };
        let rows: Vec<Row> = found.iter().map(|&i| Row::item(&options[i])).collect();
        let size = Vec2::new(self.width.get(), popup::height(&rows));
        let at = below(area.pos, HEIGHT, size, ui.window_size());
        let chosen = self
            .selected()
            .and_then(|selected| found.iter().position(|&i| i == selected));
        let handle = self.clone();
        self.popup.open(
            ui,
            Widget::ComboBox,
            at,
            self.width.get(),
            &rows,
            chosen,
            self.list_style.get(),
            self.motion,
            move |ui, row| {
                let index = found[row];
                let changed = handle.selected() != Some(index);
                handle.set_selected(ui, Some(index));
                if changed {
                    handle.on_change.call(ui, index);
                }
            },
        );
        // Enter takes the first of what was typed for
        if !typed.is_empty() {
            self.popup.activate(ui, Some(0));
        }
    }
}

/// A glass field with a list under it that shows the options fitting what is typed. A click on the
/// field or the arrow opens all of them.
///
/// ```
/// # use yoru_glass::GlassComboBox;
/// # fn demo(ui: &mut yoru_core::Ui) {
/// GlassComboBox::new(["Apple", "Banana"], 240.0).build(ui);
/// # }
/// ```
pub struct GlassComboBox {
    motion: Motion,
    options: Vec<String>,
    width: f32,
    selected: Option<usize>,
    place: Place,
    style: Option<GlassStyle>,
    list_style: Option<GlassStyle>,
    placeholder: String,
    on_change: Option<Box<dyn FnMut(&mut Ui, usize)>>,
}

impl GlassComboBox {
    animated_builder!();

    /// A field `width` wide that shows the options fitting what is typed.
    pub fn new<S: Into<String>>(options: impl IntoIterator<Item = S>, width: f32) -> Self {
        Self {
            motion: Motion::default(),
            options: options.into_iter().map(Into::into).collect(),
            width,
            selected: None,
            place: Place::default(),
            style: None,
            list_style: None,
            placeholder: String::new(),
            on_change: None,
        }
    }

    style_builder!(
        /// The look of the field. The list has its own, see `list_style`.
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

    /// What the empty field says.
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

    /// Adds the combo box to `ui`.
    pub fn build(self, ui: &mut Ui) -> GlassComboBoxHandle {
        let area = Frame::new(Size::Px(self.width), Size::Px(HEIGHT), Color::TRANSPARENT);
        let root = ui.frame(area);
        crate::colors::ringed(ui, root.into());
        self.place.outer(ui, root);
        let (mut input, mut arrow) = (None, root);
        // the field is built before what its keys reach
        let opens: Rc<OnceCell<GlassComboBoxHandle>> = Rc::default();
        let glass = self.style.unwrap_or_else(|| field_glass(Widget::ComboBox));
        root.add(ui, |ui| {
            let (opener, raw) = (opens.clone(), self.place.on_key.clone());
            let built = self
                .place
                .field(TextInput::new(self.width))
                .placeholder(&self.placeholder)
                .style(field(Widget::ComboBox, &glass))
                .backdrop(glass.backdrop)
                .on_key(move |ui, id, event| {
                    if let Some(f) = &raw {
                        (f.borrow_mut())(ui, id, event);
                    }
                    let Some(handle) = opener.get() else {
                        return;
                    };
                    if handle.popup.is_open() {
                        // Home, End and Space are for the text
                        if let Key::Named(
                            NamedKey::ArrowUp | NamedKey::ArrowDown | NamedKey::Enter,
                        ) = event.logical_key
                        {
                            handle.popup.key(ui, event, false);
                        }
                    } else if event.state == ElementState::Pressed
                        && event.logical_key == Key::Named(NamedKey::ArrowDown)
                    {
                        handle.show(ui, "");
                    }
                })
                .build(ui);
            input = Some(built);

            let mut hit = Frame::new(Size::Px(HEIGHT), Size::Px(HEIGHT), Color::TRANSPARENT)
                .at(Vec2::new(self.width - HEIGHT, 0.0));
            hit.geometry.layer = 1;
            hit.cursor = Some(Cursor::Click);
            arrow = ui.frame(hit);
            arrow.add(ui, |ui| {
                ui.frame(
                    Frame::new(
                        Size::Px(11.0),
                        Size::Px(7.0),
                        glass.text_or(Widget::ComboBox),
                    )
                    .triangle(Direction::Down)
                    .at(Vec2::new(12.0, (HEIGHT - 7.0) / 2.0)),
                );
            });
        });
        let input = input.expect("the field is built with its parent");

        let handle = GlassComboBoxHandle {
            motion: self.motion,
            root: root,
            input: input.clone(),
            arrow: arrow,
            list_style: Rc::new(Cell::new(self.list_style)),
            width: Rc::new(Cell::new(self.width)),
            options: Rc::new(RefCell::new(self.options)),
            selected: Rc::default(),
            popup: Popup::default(),
            on_change: Callback::new(self.on_change),
        };
        handle.set_selected(ui, self.selected);
        let _ = opens.set(handle.clone());
        let leaving = handle.clone();
        input.set_on_focus(move |ui, focused| {
            if !focused {
                // what was typed and not picked goes back to the selection
                leaving.set_selected(ui, leaving.selected());
                // not now, or the click on an option that took the focus would find no list
                let handle = leaving.clone();
                ui.timeout(Duration::ZERO, move |ui| {
                    if ui.focused() != Some(handle.input.root.id) {
                        handle.close(ui);
                    }
                });
            }
        });
        let typing = handle.clone();
        input.set_on_change(move |ui, typed| typing.show(ui, typed));
        let all = handle.clone();
        if let Some(mut field) = input.root.get_mut(ui) {
            field.set_on_click(move |ui, _| all.show(ui, ""));
        }
        unhook(ui, handle.root.id, input, |_| {});
        let all = handle.clone();
        if let Some(mut element) = arrow.get_mut(ui) {
            element.set_on_click(move |ui, _| {
                // or it would close as for a field that was left
                let _ = all.focus(ui);
                all.show(ui, "");
            });
        }
        handle
    }
}

handle_methods!(GlassComboBoxHandle);
