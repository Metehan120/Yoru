use crate::colors;
use std::{cell::Cell, rc::Rc};
use yoru::widgets::Widget;

use yoru::widgets::{TextInput, TextInputHandle};
use yoru_core::{
    NodeId, Ui,
    raw_elements::frame::Frame,
    utils::{Color, Cursor, Direction, Size, Vec2},
};

use crate::{
    dropdown::below,
    popup::{self, Popup},
    wrapped::{field, unhook},
};

const HEIGHT: f32 = 40.0;

type OnChange = Rc<Cell<Option<Box<dyn FnMut(&mut Ui, usize)>>>>;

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
    pub root: NodeId,
    input: TextInputHandle,
    width: f32,
    options: Rc<[String]>,
    selected: Rc<Cell<Option<usize>>>,
    pub(crate) popup: Popup,
    on_change: OnChange,
}

impl GlassComboBoxHandle {
    pub fn selected(&self) -> Option<usize> {
        self.selected.get()
    }

    /// Does not call `on_change`.
    pub fn select(&self, ui: &mut Ui, index: Option<usize>) {
        let index = index.filter(|&i| i < self.options.len());
        self.selected.set(index);
        let text = index.map_or("", |i| &self.options[i]);
        self.input.set_text(ui, text);
    }

    /// Lists the options that fit `typed`, or closes the list if none does.
    pub(crate) fn show(&self, ui: &mut Ui, typed: &str) {
        let found = matching(&self.options, typed);
        let Some(area) = ui.area(self.root).filter(|_| !found.is_empty()) else {
            self.popup.close(ui);
            return;
        };
        let rows: Vec<String> = found.iter().map(|&i| self.options[i].clone()).collect();
        let size = Vec2::new(self.width, popup::height(rows.len()));
        let at = below(area.pos, HEIGHT, size, ui.window_size());
        let chosen = self
            .selected()
            .and_then(|selected| found.iter().position(|&i| i == selected));
        let handle = self.clone();
        self.popup.open(
            ui,
            Widget::ComboBox,
            at,
            self.width,
            &rows,
            chosen,
            move |ui, row| {
                let index = found[row];
                let changed = handle.selected() != Some(index);
                handle.select(ui, Some(index));
                if changed && let Some(mut f) = handle.on_change.take() {
                    f(ui, index);
                    handle.on_change.set(Some(f));
                }
            },
        );
    }
}

/// A glass field with a list under it that shows the options fitting what is typed. The arrow opens
/// all of them.
///
/// ```
/// # use yoru_glass::GlassComboBox;
/// # fn demo(ui: &mut yoru_core::Ui) {
/// GlassComboBox::new(["Apple", "Banana"], 240.0).build(ui);
/// # }
/// ```
pub struct GlassComboBox {
    options: Vec<String>,
    width: f32,
    at: Vec2,
    placeholder: String,
    on_change: Option<Box<dyn FnMut(&mut Ui, usize)>>,
}

impl GlassComboBox {
    pub fn new<S: Into<String>>(options: impl IntoIterator<Item = S>, width: f32) -> Self {
        Self {
            options: options.into_iter().map(Into::into).collect(),
            width,
            at: Vec2::ZERO,
            placeholder: String::new(),
            on_change: None,
        }
    }

    pub fn placeholder(mut self, placeholder: impl Into<String>) -> Self {
        self.placeholder = placeholder.into();
        self
    }

    pub fn at(mut self, offset: impl Into<Vec2>) -> Self {
        self.at = offset.into();
        self
    }

    pub fn on_change(mut self, f: impl FnMut(&mut Ui, usize) + 'static) -> Self {
        self.on_change = Some(Box::new(f));
        self
    }

    pub fn build(self, ui: &mut Ui) -> GlassComboBoxHandle {
        let area =
            Frame::new(Size::Px(self.width), Size::Px(HEIGHT), Color::TRANSPARENT).at(self.at);
        let root = ui.frame(area);
        crate::colors::ringed(ui, root);
        let (mut input, mut arrow) = (None, root);
        ui.child_of(root, |ui| {
            let built = TextInput::new(self.width)
                .placeholder(&self.placeholder)
                .style(field(Widget::ComboBox))
                .backdrop(crate::GlassStyle::default().backdrop)
                .build(ui);
            input = Some(built);

            let mut hit = Frame::new(Size::Px(HEIGHT), Size::Px(HEIGHT), Color::TRANSPARENT)
                .at(Vec2::new(self.width - HEIGHT, 0.0));
            hit.geometry.layer = 1;
            hit.cursor = Some(Cursor::Click);
            arrow = ui.frame(hit);
            ui.child_of(arrow, |ui| {
                ui.frame(
                    Frame::new(
                        Size::Px(11.0),
                        Size::Px(7.0),
                        colors::text(Widget::ComboBox),
                    )
                    .triangle(Direction::Down)
                    .at(Vec2::new(12.0, (HEIGHT - 7.0) / 2.0)),
                );
            });
        });
        let input = input.expect("the field is built with its parent");

        let handle = GlassComboBoxHandle {
            root,
            input: input.clone(),
            width: self.width,
            options: self.options.into(),
            selected: Rc::default(),
            popup: Popup::default(),
            on_change: Rc::new(Cell::new(self.on_change)),
        };
        let typing = handle.clone();
        input.set_on_change(move |ui, typed| typing.show(ui, typed));
        unhook(ui, handle.root, input, |_| {});
        let all = handle.clone();
        if let Some(mut frame) = ui.frame_mut(arrow) {
            frame.set_on_click(move |ui, _| all.show(ui, ""));
        }
        handle
    }
}
