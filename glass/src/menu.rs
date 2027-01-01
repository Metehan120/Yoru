use std::{cell::Cell, rc::Rc};
use yoru::widgets::Widget;

use yoru_core::{NodeId, Ui, utils::Vec2};

use crate::{
    GlassStyle,
    common::Callback,
    dropdown::below,
    popup::{self, Popup, Row},
};

/// An item, with whether it can be picked, or `None` for a separator.
type Entry = Option<(String, bool)>;

fn rows(items: &[Entry]) -> Vec<Row<'_>> {
    items
        .iter()
        .map(|item| match item {
            Some((text, enabled)) => Row::Item {
                text,
                enabled: *enabled,
            },
            None => Row::Separator,
        })
        .collect()
}

/// Opens and closes a built `GlassMenu`.
#[derive(Clone)]
pub struct GlassMenuHandle {
    width: f32,
    items: Rc<[Entry]>,
    style: Rc<Cell<Option<GlassStyle>>>,
    pub(crate) popup: Popup,
    on_select: Callback<usize>,
}

impl GlassMenuHandle {
    /// Opens under `anchor`, or above it when only that fits, as for the button of a menu.
    pub fn open_below(&self, ui: &mut Ui, anchor: NodeId) {
        let Some(area) = ui.area(anchor) else {
            return;
        };
        let size = Vec2::new(self.width, popup::height(&rows(&self.items)));
        let at = below(area.pos, area.size.y(), size, ui.window_size());
        self.open_at(ui, at);
    }

    /// Opens with its corner at `at`, in window coordinates, moved to stay inside the window.
    pub fn open_at(&self, ui: &mut Ui, at: Vec2) {
        let rows = rows(&self.items);
        let size = Vec2::new(self.width, popup::height(&rows));
        let at = popup::inside(at, size, ui.window_size());
        let on_select = self.on_select.clone();
        self.popup.open(
            ui,
            Widget::Menu,
            at,
            self.width,
            &rows,
            None,
            self.style.get(),
            move |ui, index| on_select.call(ui, index),
        );
        self.popup.focus(ui);
    }

    /// The look of the list, from the next time it opens.
    pub fn set_style(&self, style: GlassStyle) {
        self.style.set(Some(style));
    }

    pub fn set_on_select(&self, f: impl FnMut(&mut Ui, usize) + 'static) {
        self.on_select.set(f);
    }

    pub fn is_open(&self) -> bool {
        self.popup.is_open()
    }

    pub fn close(&self, ui: &mut Ui) {
        self.popup.close(ui);
    }
}

/// A glass list of items that opens at a point. It adds nothing to the window until it is opened.
///
/// ```
/// # use yoru_core::utils::Vec2;
/// # use yoru_glass::GlassMenu;
/// # fn demo(ui: &mut yoru_core::Ui) {
/// let menu = GlassMenu::new(180.0)
///     .item("Copy")
///     .item("Paste")
///     .on_select(|_, index| println!("{index}"))
///     .build();
/// menu.open_at(ui, Vec2::new(40.0, 40.0));
/// # }
/// ```
pub struct GlassMenu {
    width: f32,
    items: Vec<Entry>,
    style: Option<GlassStyle>,
    on_select: Option<Box<dyn FnMut(&mut Ui, usize)>>,
}

impl GlassMenu {
    pub fn new(width: f32) -> Self {
        Self {
            width,
            items: Vec::new(),
            style: None,
            on_select: None,
        }
    }

    style_builder!(
        /// The look of the list.
    );

    pub fn item(mut self, label: impl Into<String>) -> Self {
        self.items.push(Some((label.into(), true)));
        self
    }

    /// One that is listed but cannot be picked. It still counts for the number of the items
    /// after it.
    pub fn disabled_item(mut self, label: impl Into<String>) -> Self {
        self.items.push(Some((label.into(), false)));
        self
    }

    /// A line between items. It has no number.
    pub fn separator(mut self) -> Self {
        self.items.push(None);
        self
    }

    pub fn on_select(mut self, f: impl FnMut(&mut Ui, usize) + 'static) -> Self {
        self.on_select = Some(Box::new(f));
        self
    }

    pub fn build(self) -> GlassMenuHandle {
        GlassMenuHandle {
            width: self.width,
            items: self.items.into(),
            style: Rc::new(Cell::new(self.style)),
            popup: Popup::default(),
            on_select: Callback::new(self.on_select),
        }
    }
}
