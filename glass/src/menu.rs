use std::{cell::RefCell, rc::Rc};
use yoru::widgets::Widget;

use yoru_core::{NodeId, Ui, utils::Vec2};

use crate::{
    dropdown::below,
    popup::{self, Popup},
};

type OnSelect = Rc<RefCell<Box<dyn FnMut(&mut Ui, usize)>>>;

/// Opens and closes a built `GlassMenu`.
#[derive(Clone)]
pub struct GlassMenuHandle {
    width: f32,
    items: Rc<[String]>,
    pub(crate) popup: Popup,
    on_select: OnSelect,
}

impl GlassMenuHandle {
    /// Opens under `anchor`, or above it when only that fits, as for the button of a menu.
    pub fn open_by(&self, ui: &mut Ui, anchor: NodeId) {
        let Some(area) = ui.area(anchor) else {
            return;
        };
        let size = Vec2::new(self.width, popup::height(self.items.len()));
        let at = below(area.pos, area.size.y(), size, ui.window_size());
        self.open_at(ui, at);
    }

    /// Opens with its corner at `at`, in window coordinates, moved to stay inside the window.
    pub fn open_at(&self, ui: &mut Ui, at: Vec2) {
        let size = Vec2::new(self.width, popup::height(self.items.len()));
        let at = popup::inside(at, size, ui.window_size());
        let on_select = self.on_select.clone();
        self.popup.open(
            ui,
            Widget::Menu,
            at,
            self.width,
            &self.items,
            None,
            move |ui, index| {
                // a handler that picks from this same menu is not run inside itself
                if let Ok(mut f) = on_select.try_borrow_mut() {
                    f(ui, index);
                }
            },
        );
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
    items: Vec<String>,
    on_select: Box<dyn FnMut(&mut Ui, usize)>,
}

impl GlassMenu {
    pub fn new(width: f32) -> Self {
        Self {
            width,
            items: Vec::new(),
            on_select: Box::new(|_, _| {}),
        }
    }

    pub fn item(mut self, label: impl Into<String>) -> Self {
        self.items.push(label.into());
        self
    }

    pub fn on_select(mut self, f: impl FnMut(&mut Ui, usize) + 'static) -> Self {
        self.on_select = Box::new(f);
        self
    }

    pub fn build(self) -> GlassMenuHandle {
        GlassMenuHandle {
            width: self.width,
            items: self.items.into(),
            popup: Popup::default(),
            on_select: Rc::new(RefCell::new(self.on_select)),
        }
    }
}
