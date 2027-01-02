use std::{cell::Cell, rc::Rc};
use yoru::__private::Motion;
use yoru::widgets::Widget;

use yoru_core::{NodeId, Ui, input::Shortcut, utils::Vec2};

use crate::{
    GlassStyle,
    common::Callback,
    dropdown::below,
    popup::{self, Popup, Row, Watch},
};

/// An item, with whether it can be picked and its keys, or `None` for a separator.
type Entry = Option<(String, bool, Option<Shortcut>)>;

fn rows(items: &[Entry]) -> Vec<Row<'_>> {
    items
        .iter()
        .map(|item| match item {
            Some((text, enabled, shortcut)) => Row::Item {
                text,
                enabled: *enabled,
                shortcut: *shortcut,
            },
            None => Row::Separator,
        })
        .collect()
}

/// Opens and closes a built `GlassMenu`.
#[derive(Clone)]
pub struct GlassMenuHandle {
    motion: Motion,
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
            self.motion,
            move |ui, index| on_select.call(ui, index),
        );
        self.popup.focus(ui);
    }

    /// The look of the list, from the next time it opens.
    pub fn set_style(&self, style: GlassStyle) {
        self.style.set(Some(style));
    }

    /// Replaces what choosing an item runs.
    pub fn set_on_select(&self, f: impl FnMut(&mut Ui, usize) + 'static) {
        self.on_select.set(f);
    }

    /// Whether the menu is open.
    pub fn is_open(&self) -> bool {
        self.popup.is_open()
    }

    /// Closes the menu.
    pub fn close(&self, ui: &mut Ui) {
        self.popup.close(ui);
    }

    pub(crate) fn watch(&self, watch: Watch) {
        self.popup.watch(watch);
    }

    /// The shortcuts of the items that can be picked, with their numbers.
    pub(crate) fn shortcuts(&self) -> Vec<(Shortcut, usize)> {
        let items = self.items.iter().flatten().enumerate();
        items
            .filter_map(|(index, &(_, enabled, keys))| Some((keys.filter(|_| enabled)?, index)))
            .collect()
    }

    pub(crate) fn pick(&self, ui: &mut Ui, index: usize) {
        self.close(ui);
        self.on_select.call(ui, index);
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
    motion: Motion,
    width: f32,
    items: Vec<Entry>,
    style: Option<GlassStyle>,
    on_select: Option<Box<dyn FnMut(&mut Ui, usize)>>,
}

impl GlassMenu {
    animated_builder!();

    /// An empty menu, `width` wide. Add its items with `item`.
    pub fn new(width: f32) -> Self {
        Self {
            motion: Motion::default(),
            width,
            items: Vec::new(),
            style: None,
            on_select: None,
        }
    }

    style_builder!(
        /// The look of the list.
    );

    /// Adds an item under the ones before it.
    pub fn item(mut self, label: impl Into<String>) -> Self {
        self.items.push(Some((label.into(), true, None)));
        self
    }

    /// One that is listed but cannot be picked. It still counts for the number of the items
    /// after it.
    pub fn disabled_item(mut self, label: impl Into<String>) -> Self {
        self.items.push(Some((label.into(), false, None)));
        self
    }

    /// The keys of the item added last, shown beside it. A `GlassMenuBar` also runs it for them.
    ///
    /// ```
    /// # use yoru_core::input::Shortcut;
    /// # use yoru_glass::GlassMenu;
    /// GlassMenu::new(200.0).item("Save").shortcut(Shortcut::cmd('s'));
    /// ```
    pub fn shortcut(mut self, keys: Shortcut) -> Self {
        if let Some(Some((_, _, shortcut))) = self.items.last_mut() {
            *shortcut = Some(keys);
        }
        self
    }

    /// A line between items. It has no number.
    pub fn separator(mut self) -> Self {
        self.items.push(None);
        self
    }

    /// Runs with the number of the chosen item, counted from 0.
    pub fn on_select(mut self, f: impl FnMut(&mut Ui, usize) + 'static) -> Self {
        self.on_select = Some(Box::new(f));
        self
    }

    /// Gives the handle that opens it. Nothing is shown until then.
    pub fn build(self) -> GlassMenuHandle {
        GlassMenuHandle {
            motion: self.motion,
            width: self.width,
            items: self.items.into(),
            style: Rc::new(Cell::new(self.style)),
            popup: Popup::default(),
            on_select: Callback::new(self.on_select),
        }
    }
}
