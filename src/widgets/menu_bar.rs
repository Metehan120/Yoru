use std::{
    cell::Cell,
    rc::{Rc, Weak},
};

use crate::widgets::menu::{Away, Menu, MenuHandle};
use crate::widgets::theme::{Widget, WidgetColor};
use crate::{
    EventId, FrameHandle, Ui,
    raw_elements::{frame::Frame, text::RawText},
    utils::{Color, Cursor, Font, Size, TextAlign, Vec2},
};

/// Beside the title of a menu.
const PADDING: f32 = 10.0;
const LINE: f32 = 1.4;

/// Colors and sizes of a `MenuBar`. The lists have those of their `Menu`.
#[derive(Clone, Copy)]
pub struct MenuBarStyle {
    pub background: Color,
    /// The title under the pointer, or whose list is open.
    pub hover: Color,
    pub text: Color,
    pub height: f32,
    pub font_size: f32,
    pub font: Font,
}

impl Default for MenuBarStyle {
    fn default() -> Self {
        Self {
            background: WidgetColor::Card.of(Widget::Menu, Color::hex(0x14161C)),
            hover: WidgetColor::SurfaceHover.of(Widget::Menu, Color::hex(0x2E313B)),
            text: Widget::Menu.text(),
            height: 32.0,
            font_size: 14.0,
            font: Font::Default,
        }
    }
}

/// Opens the menus of a built `MenuBar`.
#[derive(Clone)]
pub struct MenuBarHandle {
    pub root: FrameHandle,
    menus: Rc<[MenuHandle]>,
    titles: Rc<[FrameHandle]>,
    open: Rc<Cell<Option<usize>>>,
    hover: Rc<Cell<Color>>,
}

handle_methods!(MenuBarHandle);

impl MenuBarHandle {
    /// The look of the bar and its titles. The menus keep their own, see `MenuHandle::set_style`.
    pub fn set_style(&self, ui: &mut Ui, style: MenuBarStyle) {
        self.close(ui);
        self.hover.set(style.hover);
        if let Some(mut frame) = self.root.get_mut(ui) {
            frame.style.color = style.background;
            frame.geometry.height = Size::Px(style.height);
        }
        let mut x = 0.0;
        for &title in self.titles.iter() {
            let Some(&label) = ui.children(title.id).first() else {
                continue;
            };
            let Some(text) = ui.text_mut(label).map(|label| label.text.clone()) else {
                continue;
            };
            let wide = ui
                .text_width(&text, style.font_size, style.font)
                .unwrap_or(text.chars().count() as f32 * style.font_size * 0.6);
            let width = wide.ceil() + 2.0 * PADDING;
            if let Some(mut frame) = title.get_mut(ui) {
                frame.geometry.offset = Vec2::new(x, 0.0);
                frame.geometry.width = Size::Px(width);
                frame.geometry.height = Size::Px(style.height);
            }
            if let Some(mut label) = ui.text_mut(label) {
                let line = style.font_size * LINE;
                label.style.color = style.text;
                label.style.font_size = style.font_size;
                label.style.font = style.font;
                label.geometry.width = Size::Px(width);
                label.geometry.height = Size::Px(line);
                label.geometry.offset = Vec2::new(0.0, (style.height - line) / 2.0);
            }
            x += width;
        }
    }

    /// The menu under a title, counted from the left.
    pub fn menu(&self, index: usize) -> Option<MenuHandle> {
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

    pub fn close(&self, ui: &mut Ui) {
        if let Some(menu) = self.open.get().and_then(|at| self.menus.get(at)) {
            menu.close(ui);
        }
    }

    fn light(&self, ui: &mut Ui, index: usize, on: bool) {
        let color = if on {
            self.hover.get()
        } else {
            Color::TRANSPARENT
        };
        if let Some(mut title) = self.titles.get(index).and_then(|t| t.get_mut(ui)) {
            title.style.color = color;
        }
    }

    /// Hears from the menus. They hold the list of menus weakly, or they would never be freed.
    fn watch(&self) {
        for (index, menu) in self.menus.iter().enumerate() {
            let menus: Weak<[MenuHandle]> = Rc::downgrade(&self.menus);
            let (root, titles) = (self.root, self.titles.clone());
            let (open, hover) = (self.open.clone(), self.hover.clone());
            menu.watch(Rc::new(move |ui, away| {
                if let Some(menus) = menus.upgrade() {
                    let bar = MenuBarHandle {
                        root,
                        menus,
                        titles: titles.clone(),
                        open: open.clone(),
                        hover: hover.clone(),
                    };
                    bar.away(ui, index, away);
                }
            }));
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
}

/// A row of titles that each open a `Menu`, as at the top of an app. While one is open the others
/// open under the pointer, and Left and Right go between them. The `shortcut` of an item picks it
/// without the menu being open.
///
/// It is drawn in the window, and is not the menu bar of macOS.
///
/// ```
/// # use yoru::{input::Shortcut, widgets::{Menu, MenuBar}};
/// # fn demo(ui: &mut yoru::Ui) {
/// MenuBar::new()
///     .menu(
///         "File",
///         Menu::new(200.0)
///             .item("Save")
///             .shortcut(Shortcut::cmd('s'))
///             .on_select(|_, index| println!("picked {index}")),
///     )
///     .build(ui);
/// # }
/// ```
pub struct MenuBar {
    menus: Vec<(String, Menu)>,
    style: MenuBarStyle,
    at: Vec2,
    visible: bool,
}

impl Default for MenuBar {
    fn default() -> Self {
        Self::new()
    }
}

impl MenuBar {
    pub fn new() -> Self {
        Self {
            menus: Vec::new(),
            style: MenuBarStyle::default(),
            at: Vec2::ZERO,
            visible: true,
        }
    }

    /// Adds a menu to the right of the others.
    pub fn menu(mut self, title: impl Into<String>, menu: Menu) -> Self {
        self.menus.push((title.into(), menu));
        self
    }

    pub fn style(mut self, style: MenuBarStyle) -> Self {
        self.style = style;
        self
    }

    pub fn at(mut self, offset: impl Into<Vec2>) -> Self {
        self.at = offset.into();
        self
    }

    pub fn visible(mut self, visible: bool) -> Self {
        self.visible = visible;
        self
    }

    /// It is as wide as what it is in.
    pub fn build(self, ui: &mut Ui) -> MenuBarHandle {
        let style = self.style;
        let frame = Frame::new(Size::Fill, Size::Px(style.height), style.background)
            .at(self.at)
            .visible(self.visible);
        let root = ui.frame(frame);

        let mut x = 0.0;
        let (mut menus, mut titles) = (Vec::new(), Vec::new());
        for (title, menu) in self.menus {
            let text = ui
                .text_width(&title, style.font_size, style.font)
                .unwrap_or(title.chars().count() as f32 * style.font_size * 0.6);
            let width = text.ceil() + 2.0 * PADDING;
            let mut button =
                Frame::new(Size::Px(width), Size::Px(style.height), Color::TRANSPARENT)
                    .at(Vec2::new(x, 0.0));
            button.cursor = Some(Cursor::Click);
            x += width;
            root.add(ui, |ui| {
                let button = ui.frame(button);
                titles.push(button);
                button.add(ui, |ui| {
                    let line = style.font_size * LINE;
                    let mut label = RawText::new(
                        title,
                        Size::Px(width),
                        Size::Px(line),
                        style.font_size,
                        style.text,
                    )
                    .font(style.font)
                    .line_height(LINE)
                    .at(Vec2::new(0.0, (style.height - line) / 2.0));
                    label.align = TextAlign::Center;
                    ui.text(label);
                });
            });
            menus.push(menu.build());
        }

        let handle = MenuBarHandle {
            root,
            menus: menus.into(),
            titles: titles.into(),
            open: Rc::default(),
            hover: Rc::new(Cell::new(style.hover)),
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
fn shortcuts(ui: &mut Ui, bar: &MenuBarHandle) {
    let events: Vec<EventId> = bar
        .menus
        .iter()
        .flat_map(|menu| {
            let menu = menu.clone();
            menu.shortcuts()
                .into_iter()
                .map(move |(keys, index)| (menu.clone(), keys, index))
        })
        .map(|(menu, keys, index)| ui.on_shortcut(keys, move |ui| menu.pick(ui, index)))
        .collect();
    if events.is_empty() {
        return;
    }
    let (root, hook) = (bar.root, Rc::new(Cell::new(None)));
    let own = hook.clone();
    hook.set(Some(ui.add_on_layout(move |ui| {
        if root.is_stale(ui) {
            for &event in &events {
                let _ = ui.remove_event(event);
            }
            if let Some(hook) = own.get() {
                ui.remove_on_layout(hook);
            }
        }
    })));
}
