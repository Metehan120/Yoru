use crate::colors;
use std::{cell::Cell, rc::Rc};
use yoru::widgets::Widget;

use yoru_core::{
    NodeId, Ui,
    raw_elements::frame::Frame,
    utils::{Cursor, Direction, Size, Vec2},
};

use crate::{
    GlassStyle,
    popup::{self, Popup},
};

const HEIGHT: f32 = 40.0;
const GAP: f32 = 6.0;

type OnChange = Rc<Cell<Option<Box<dyn FnMut(&mut Ui, usize)>>>>;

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
    pub root: NodeId,
    label: NodeId,
    width: f32,
    options: Rc<[String]>,
    selected: Rc<Cell<Option<usize>>>,
    pub(crate) popup: Popup,
    on_change: OnChange,
}

impl GlassDropdownHandle {
    pub fn selected(&self) -> Option<usize> {
        self.selected.get()
    }

    /// Does not call `on_change`. An option that is not there selects none.
    pub fn select(&self, ui: &mut Ui, index: Option<usize>) {
        let index = index.filter(|&i| i < self.options.len());
        self.selected.set(index);
        if let (Some(index), Some(mut label)) = (index, ui.text_mut(self.label)) {
            label.text = self.options[index].clone().into();
        } else if let Some(mut label) = ui.text_mut(self.label) {
            label.text = String::new().into();
        }
    }

    pub fn is_open(&self) -> bool {
        self.popup.is_open()
    }

    pub fn close(&self, ui: &mut Ui) {
        self.popup.close(ui);
    }

    pub fn open(&self, ui: &mut Ui) {
        let Some(button) = ui.area(self.root) else {
            return;
        };
        let size = Vec2::new(self.width, popup::height(self.options.len()));
        let at = below(button.pos, HEIGHT, size, ui.window_size());
        let handle = self.clone();
        self.popup.open(
            ui,
            Widget::Dropdown,
            at,
            self.width,
            &self.options,
            self.selected(),
            move |ui, index| {
                if handle.selected() == Some(index) {
                    return;
                }
                handle.select(ui, Some(index));
                if let Some(mut f) = handle.on_change.take() {
                    f(ui, index);
                    handle.on_change.set(Some(f));
                }
            },
        );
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
    options: Vec<String>,
    selected: Option<usize>,
    width: f32,
    at: Vec2,
    on_change: Option<Box<dyn FnMut(&mut Ui, usize)>>,
}

impl GlassDropdown {
    pub fn new<S: Into<String>>(options: impl IntoIterator<Item = S>, width: f32) -> Self {
        Self {
            options: options.into_iter().map(Into::into).collect(),
            selected: None,
            width,
            at: Vec2::ZERO,
            on_change: None,
        }
    }

    pub fn selected(mut self, index: usize) -> Self {
        self.selected = Some(index);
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

    pub fn build(self, ui: &mut Ui) -> GlassDropdownHandle {
        let style = GlassStyle {
            radius: (HEIGHT / 2.0) as u32,
            shadow_blur: 12.0,
            ..GlassStyle::of(Widget::Dropdown)
        };
        let mut button = style
            .frame(Size::Px(self.width), Size::Px(HEIGHT))
            .at(self.at);
        button.cursor = Some(Cursor::Click);
        let root = ui.frame(button);
        crate::colors::ringed(ui, root);

        let mut label = root;
        ui.child_of(root, |ui| {
            label = ui.text(popup::label(
                Widget::Dropdown,
                String::new(),
                self.width - 52.0,
                HEIGHT,
            ));
            ui.frame(
                Frame::new(
                    Size::Px(11.0),
                    Size::Px(7.0),
                    colors::text(Widget::Dropdown),
                )
                .triangle(Direction::Down)
                .at(Vec2::new(self.width - 28.0, (HEIGHT - 7.0) / 2.0)),
            );
        });

        let handle = GlassDropdownHandle {
            root,
            label,
            width: self.width,
            options: self.options.into(),
            selected: Rc::default(),
            popup: Popup::default(),
            on_change: Rc::new(Cell::new(self.on_change)),
        };
        handle.select(ui, self.selected);

        let inner = handle.clone();
        if let Some(mut frame) = ui.frame_mut(root) {
            frame.set_on_click(move |ui, _| inner.open(ui));
        }
        handle
    }
}
