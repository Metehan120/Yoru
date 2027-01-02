//! `GlassMenuBar`, a row of titles over glass that each open a `GlassMenu`.

use std::{
    cell::Cell,
    rc::{Rc, Weak},
};

use yoru::widgets::Widget;
use yoru_core::{
    EventId, FrameHandle, Ui,
    raw_elements::{frame::Frame, text::RawText},
    utils::{Color, Cursor, Font, Size, TextAlign, Vec2},
};

use crate::{
    GlassMenu, GlassMenuHandle, GlassStyle, colors,
    popup::{self, Away},
};

const HEIGHT: f32 = 36.0;
const TITLE: f32 = 28.0;
const FONT_SIZE: f32 = 14.0;
/// Around the text of a title.
const PADDING: f32 = 12.0;

/// Opens the menus of a built `GlassMenuBar`.
#[derive(Clone)]
pub struct GlassMenuBarHandle {
    /// The frame of the whole widget.
    pub root: FrameHandle,
    menus: Rc<[GlassMenuHandle]>,
    titles: Rc<[FrameHandle]>,
    open: Rc<Cell<Option<usize>>>,
    style: Rc<Cell<GlassStyle>>,
}

handle_methods!(GlassMenuBarHandle);

impl GlassMenuBarHandle {
    /// The menu under a title, counted from the left.
    pub fn menu(&self, index: usize) -> Option<GlassMenuHandle> {
        self.menus.get(index).cloned()
    }

    /// Opens one menu, and closes the one that was. One that is not there is ignored.
    pub fn open(&self, ui: &mut Ui, index: usize) {
        let Some((menu, title)) = self.menus.get(index).zip(self.titles.get(index)) else {
            return;
        };
        self.close(ui);
        menu.open_below(ui, title.id);
        if menu.is_open() {
            self.open.set(Some(index));
            self.light(ui, index, true);
        }
    }

    /// Closes the menu that is open.
    pub fn close(&self, ui: &mut Ui) {
        if let Some(menu) = self.open.get().and_then(|at| self.menus.get(at)) {
            menu.close(ui);
        }
    }

    /// The look of the bar and its titles. The menus have their own, see `menu`.
    pub fn set_style(&self, ui: &mut Ui, style: GlassStyle) {
        self.style.set(style);
        style.restyle(ui, self.root);
        for title in self.titles.iter() {
            let Some(&label) = ui.children(title.id).first() else {
                continue;
            };
            if let Some(mut label) = ui.text_mut(label) {
                label.style.color = style.text_or(Widget::Menu);
            }
        }
    }

    fn light(&self, ui: &mut Ui, index: usize, on: bool) {
        let color = if on {
            self.style.get().highlight_or(Widget::Menu, 50)
        } else {
            Color::TRANSPARENT
        };
        if let Some(mut title) = self.titles.get(index).and_then(|t| t.get_mut(ui)) {
            title.style.color = color;
        }
    }

    /// What the open list says of the pointer and the keys.
    fn away(&self, ui: &mut Ui, index: usize, away: Away) {
        match away {
            Away::Cursor(cursor) => {
                let over = self.titles.iter().position(|title| {
                    title.area(ui).is_some_and(|area| {
                        let (from, to) = (area.pos, area.pos + area.size);
                        cursor.x() >= from.x()
                            && cursor.x() < to.x()
                            && cursor.y() >= from.y()
                            && cursor.y() < to.y()
                    })
                });
                if let Some(over) = over.filter(|&over| over != index) {
                    self.open(ui, over);
                }
            }
            Away::Side(side) => {
                let count = self.menus.len();
                let to = (index + count).saturating_add_signed(side) % count;
                self.open(ui, to);
            }
            Away::Closed => {
                self.open.set(None);
                self.light(ui, index, false);
            }
        }
    }

    /// Tells the bar of what happens at each of its lists. A list holds the bar's menus weakly, or
    /// they would hold each other and never be freed.
    fn watch(&self) {
        for (index, menu) in self.menus.iter().enumerate() {
            let menus: Weak<[GlassMenuHandle]> = Rc::downgrade(&self.menus);
            let (root, titles) = (self.root, self.titles.clone());
            let (open, style) = (self.open.clone(), self.style.clone());
            menu.watch(Rc::new(move |ui, away| {
                if let Some(menus) = menus.upgrade() {
                    let bar = GlassMenuBarHandle {
                        root,
                        menus,
                        titles: titles.clone(),
                        open: open.clone(),
                        style: style.clone(),
                    };
                    bar.away(ui, index, away);
                }
            }));
        }
    }
}

/// A row of titles that each open a `GlassMenu`, as at the top of an app. While one is open the
/// others open under the pointer, and Left and Right go between them. The `shortcut` of an item
/// picks it without the menu being open.
///
/// It is drawn in the window, and is not the menu bar of macOS.
///
/// ```
/// # use yoru_core::input::Shortcut;
/// # use yoru_glass::{GlassMenu, GlassMenuBar};
/// # fn demo(ui: &mut yoru_core::Ui) {
/// GlassMenuBar::new()
///     .menu(
///         "File",
///         GlassMenu::new(200.0)
///             .item("Save")
///             .shortcut(Shortcut::cmd('s'))
///             .on_select(|_, index| println!("picked {index}")),
///     )
///     .build(ui);
/// # }
/// ```
pub struct GlassMenuBar {
    menus: Vec<(String, GlassMenu)>,
    style: Option<GlassStyle>,
    at: Vec2,
    visible: bool,
}

impl Default for GlassMenuBar {
    fn default() -> Self {
        Self::new()
    }
}

impl GlassMenuBar {
    /// An empty bar. Add its menus with `menu`.
    pub fn new() -> Self {
        Self {
            menus: Vec::new(),
            style: None,
            at: Vec2::ZERO,
            visible: true,
        }
    }

    /// Adds a menu under `title`, right of the ones before it.
    pub fn menu(mut self, title: impl Into<String>, menu: GlassMenu) -> Self {
        self.menus.push((title.into(), menu));
        self
    }

    style_builder!(
        /// The look of the bar.
    );

    /// Where it is, from its parent's top left corner.
    pub fn at(mut self, offset: impl Into<Vec2>) -> Self {
        self.at = offset.into();
        self
    }

    /// Whether it is shown, which it is unless set.
    pub fn visible(mut self, visible: bool) -> Self {
        self.visible = visible;
        self
    }

    /// It is as wide as what it is in.
    pub fn build(self, ui: &mut Ui) -> GlassMenuBarHandle {
        let style = self.style.unwrap_or_else(|| GlassStyle {
            radius: 14,
            shadow_blur: 12.0,
            ..GlassStyle::of(Widget::Menu)
        });
        let mut frame = style.frame(Size::Fill, Size::Px(HEIGHT));
        frame.geometry.offset = self.at;
        frame.visible = self.visible;
        let root = ui.frame(frame);
        colors::ringed(ui, root.into());

        let (mut menus, mut titles) = (Vec::new(), Vec::new());
        let mut x = 4.0;
        for (title, menu) in self.menus {
            let text = ui
                .text_width(&title, FONT_SIZE, Font::Default)
                .unwrap_or(title.chars().count() as f32 * FONT_SIZE * 0.6);
            let width = text.ceil() + 2.0 * PADDING;
            let mut button = Frame::new(Size::Px(width), Size::Px(TITLE), Color::TRANSPARENT)
                .radius(10)
                .at(Vec2::new(x, (HEIGHT - TITLE) / 2.0));
            button.cursor = Some(Cursor::Click);
            x += width;
            root.add(ui, |ui| {
                let button = ui.frame(button);
                titles.push(button);
                button.add(ui, |ui| {
                    let mut label: RawText = popup::label(Widget::Menu, title, width, TITLE);
                    label.geometry.offset = Vec2::new(0.0, label.geometry.offset.y());
                    label.align = TextAlign::Center;
                    label.style.color = style.text_or(Widget::Menu);
                    ui.text(label);
                });
            });
            menus.push(menu.build());
        }

        let handle = GlassMenuBarHandle {
            root,
            menus: menus.into(),
            titles: titles.into(),
            open: Rc::default(),
            style: Rc::new(Cell::new(style)),
        };
        handle.watch();
        for (index, &title) in handle.titles.iter().enumerate() {
            let (click, enter, leave) = (handle.clone(), handle.clone(), handle.clone());
            if let Some(mut element) = title.get_mut(ui) {
                element.set_on_click(move |ui, _| click.open(ui, index));
                element.set_on_hover(move |ui, _| enter.light(ui, index, true));
                element.set_on_leave(move |ui, _| {
                    if leave.open.get() != Some(index) {
                        leave.light(ui, index, false);
                    }
                });
            }
        }
        shortcuts(ui, &handle);
        handle
    }
}

/// Registers the shortcuts of the items, and lets them go when the bar is removed.
fn shortcuts(ui: &mut Ui, bar: &GlassMenuBarHandle) {
    let mut events: Vec<EventId> = Vec::new();
    for menu in bar.menus.iter() {
        for (keys, index) in menu.shortcuts() {
            let menu = menu.clone();
            events.push(ui.on_shortcut(keys, move |ui| menu.pick(ui, index)));
        }
    }
    if events.is_empty() {
        return;
    }
    let (root, hook) = (bar.root, Rc::new(Cell::new(None)));
    let own = hook.clone();
    hook.set(Some(ui.add_on_layout(move |ui| {
        if ui.is_stale(root.id) {
            for &event in &events {
                let _ = ui.remove_event(event);
            }
            if let Some(hook) = own.get() {
                ui.remove_on_layout(hook);
            }
        }
    })));
}
