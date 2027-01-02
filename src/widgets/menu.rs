use crate::widgets::motion::Motion;
use std::{cell::RefCell, rc::Rc};

use crate::widgets::theme::{Widget, WidgetColor};
use crate::widgets::{
    common::{Callback, LINE_HEIGHT, Popup, Row, at_root, confirms, glass, line_height, row_color},
    dropdown::place,
};
use crate::{
    NodeId, Ui,
    input::{ElementState, Key, KeyEvent, MouseKind, NamedKey, Shortcut},
    raw_elements::{frame::Frame, text},
    utils::{Backdrop, Color, Cursor, Font, Size, TextAlign, Vec2},
};

/// Above the dropdowns, which are at 256, and what a modal holds.
const LAYER: u16 = 260;
/// Between the edge of the menu and its entries.
const INSET: f32 = 4.0;
const PADDING: f32 = 10.0;

/// Colors and sizes of a `Menu`.
#[derive(Clone, Copy)]
pub struct MenuStyle {
    pub background: Color,
    /// The item under the pointer or reached with the keys.
    pub hover: Color,
    pub text: Color,
    pub disabled_text: Color,
    pub separator: Color,
    pub border_color: Color,
    pub border_width: f32,
    pub radius: u32,
    pub font_size: f32,
    pub font: Font,
    pub item_height: f32,
    /// The room a separator takes, with its line in the middle.
    pub separator_height: f32,
}

impl Default for MenuStyle {
    fn default() -> Self {
        Self {
            background: WidgetColor::Card.of(Widget::Menu, Color::hex(0x1B1D24)),
            hover: WidgetColor::SurfaceHover.of(Widget::Menu, Color::hex(0x2E313B)),
            text: Widget::Menu.text(),
            disabled_text: WidgetColor::Disabled.of(Widget::Menu, Color::hex(0x6A6D7A)),
            separator: WidgetColor::Border.of(Widget::Menu, Color::hex(0x2E313B)),
            border_color: WidgetColor::Border.of(Widget::Menu, Color::hex(0x3A3D48)),
            border_width: 1.0,
            radius: 8,
            font_size: 15.0,
            font: Font::Default,
            item_height: 32.0,
            separator_height: 9.0,
        }
    }
}

enum Entry {
    Item {
        label: String,
        enabled: bool,
        shortcut: Option<Shortcut>,
    },
    Separator,
}

/// What a `MenuBar` is told of the list it opened.
pub(crate) enum Away {
    /// The pointer moved outside of the list.
    Cursor(Vec2),
    /// Left, -1, or Right, 1, was pressed.
    Side(isize),
    Closed,
}

type Watch = Rc<dyn Fn(&mut Ui, Away)>;

struct State {
    motion: Motion,
    entries: Vec<Entry>,
    width: f32,
    style: MenuStyle,
    backdrop: Option<Backdrop>,
    open: Option<Popup>,
    watch: Option<Watch>,
}

impl State {
    /// Whether there is anything to pick, as a list of separators has not.
    fn has_items(&self) -> bool {
        self.entries
            .iter()
            .any(|entry| matches!(entry, Entry::Item { .. }))
    }

    /// The size of the list, with its inset.
    fn size(&self) -> Vec2 {
        let rows: f32 = self
            .entries
            .iter()
            .map(|entry| match entry {
                Entry::Item { .. } => self.style.item_height,
                Entry::Separator => self.style.separator_height,
            })
            .sum();
        Vec2::new(self.width, rows + 2.0 * INSET)
    }
}

/// Opens and closes a built `Menu`.
#[derive(Clone)]
pub struct MenuHandle {
    state: Rc<RefCell<State>>,
    on_select: Callback<usize>,
}

impl MenuHandle {
    /// An open menu is closed, and has the new look when it opens again.
    pub fn set_style(&self, ui: &mut Ui, style: MenuStyle) {
        self.close(ui);
        self.state.borrow_mut().style = style;
    }

    pub fn is_open(&self) -> bool {
        self.state.borrow().open.is_some()
    }

    /// Shows the menu with its top left corner at `point`, in window coordinates, moved to stay
    /// inside the window. A click outside or Escape closes it. It has the focus while it is open:
    /// the arrow keys, Home and End move in it, and Enter or Space picks.
    pub fn open_at(&self, ui: &mut Ui, point: impl Into<Vec2>) {
        let point = point.into();
        let size = self.state.borrow().size();
        self.open_in(ui, |window| fit(point, size, window));
    }

    /// Shows the menu under a node, or above it when only that fits.
    pub fn open_below(&self, ui: &mut Ui, anchor: NodeId) {
        let Some(at) = ui.position_of(anchor) else {
            return;
        };
        let height = ui.frame_mut(anchor).map_or(0.0, |f| f.geometry.size.y());
        let size = self.state.borrow().size();
        self.open_in(ui, |window| place(at, height, size, window));
    }

    pub fn close(&self, ui: &mut Ui) {
        let open = self.state.borrow_mut().open.take();
        if let Some(popup) = open {
            popup.close(ui);
            self.tell(ui, Away::Closed);
        }
    }

    pub(crate) fn watch(&self, watch: Watch) {
        self.state.borrow_mut().watch = Some(watch);
    }

    fn tell(&self, ui: &mut Ui, away: Away) {
        let watch = self.state.borrow().watch.clone();
        if let Some(watch) = watch {
            watch(ui, away);
        }
    }

    /// The shortcuts of the items that can be picked, with their numbers.
    pub(crate) fn shortcuts(&self) -> Vec<(Shortcut, usize)> {
        let state = self.state.borrow();
        let items = state.entries.iter().filter_map(|entry| match entry {
            Entry::Item {
                enabled, shortcut, ..
            } => Some((*enabled, *shortcut)),
            Entry::Separator => None,
        });
        items
            .enumerate()
            .filter_map(|(index, (enabled, shortcut))| Some((shortcut.filter(|_| enabled)?, index)))
            .collect()
    }

    /// A key while it is open.
    fn key(&self, ui: &mut Ui, event: &KeyEvent) {
        let side = match event.logical_key {
            Key::Named(NamedKey::ArrowLeft) => Some(-1),
            Key::Named(NamedKey::ArrowRight) => Some(1),
            _ => None,
        };
        if let Some(side) = side.filter(|_| event.state == ElementState::Pressed) {
            self.tell(ui, Away::Side(side));
            return;
        }
        let mut state = self.state.borrow_mut();
        let Some(popup) = &mut state.open else {
            return;
        };
        if popup.step(ui, event).is_none()
            && let Some(index) = popup.active.filter(|_| confirms(event))
        {
            drop(state);
            self.pick(ui, index);
        }
    }

    /// ```
    /// # use yoru::widgets::{Menu};
    /// # fn demo() {
    /// let menu = Menu::new(160.0).item("Copy").build();
    /// menu.set_on_select(|_, index| println!("item {index}"));
    /// # }
    /// ```
    pub fn set_on_select<F: FnMut(&mut Ui, usize) + 'static>(&self, mut f: F) {
        self.on_select.set(move |ui, &index| f(ui, index));
    }

    /// `at` is given the size of the window.
    fn open_in(&self, ui: &mut Ui, at: impl FnOnce(Vec2) -> Vec2) {
        if self.is_open() || !self.state.borrow().has_items() {
            return;
        }
        let at = at(ui.window_size());
        let popup = self.build_list(ui, at);
        let list = popup.list;
        self.state.borrow_mut().open = Some(popup);
        let _ = list.focus(ui);
    }

    pub(crate) fn pick(&self, ui: &mut Ui, index: usize) {
        self.close(ui);
        self.on_select.call(ui, &index);
    }

    /// The list goes in a root of its own, so no parent clips it, over a backdrop that closes it
    /// and keeps the input from what is behind.
    fn build_list(&self, ui: &mut Ui, at: Vec2) -> Popup {
        let state = self.state.borrow();
        let style = state.style;
        let size = state.size();
        let width = size.x() - 2.0 * INSET;
        let rest = row_color(style.background, state.backdrop);
        let ui = &mut at_root(ui);

        let mut backdrop = Frame::new(Size::Fill, Size::Fill, Color::TRANSPARENT).block_input(true);
        backdrop.geometry.layer = LAYER;
        let handle = self.clone();
        backdrop.set_on_click(move |ui, _| handle.close(ui));
        if state.watch.is_some() {
            let handle = self.clone();
            backdrop.set_on_mouse(move |ui, _, event| {
                if event.kind == MouseKind::Move {
                    handle.tell(ui, Away::Cursor(event.cursor));
                }
            });
        }
        let backdrop = ui.frame(backdrop);

        let mut list = backdrop;
        let mut rows = Vec::with_capacity(state.entries.len());
        backdrop.add(ui, |ui| {
            let mut frame = Frame::new(Size::Px(size.x()), Size::Px(size.y()), style.background)
                .at(at)
                .radius(style.radius)
                .border(style.border_width, style.border_color)
                .shadow(Vec2::new(0.0, 8.0), 18.0, Color::rgba(0, 0, 0, 140))
                .block_input(true);
            frame = glass(frame, state.backdrop);
            // Escape is for closing it
            frame.escape = false;
            let handle = self.clone();
            frame.set_on_key(move |ui, _, event| handle.key(ui, event));
            list = ui.frame(frame);
            state.motion.slide(ui, list, at, Vec2::new(0.0, -8.0));
            list.add(ui, |ui| {
                let (mut y, mut index) = (INSET, 0);
                for entry in &state.entries {
                    match entry {
                        Entry::Separator => {
                            let line = Frame::new(Size::Px(width), Size::Px(1.0), style.separator)
                                .at(Vec2::new(INSET, y + (style.separator_height - 1.0) / 2.0));
                            ui.frame(line);
                            y += style.separator_height;
                        }
                        Entry::Item {
                            label,
                            enabled,
                            shortcut,
                        } => {
                            let row = item(y, width, rest, &style);
                            let row = ui.frame(self.wire(row, *enabled, index));
                            rows.push(Row {
                                id: row,
                                rest,
                                active: style.hover,
                                enabled: *enabled,
                            });
                            row.add(ui, |ui| {
                                ui.text(line(label.clone(), *enabled, width, &style));
                                if let Some(shortcut) = shortcut {
                                    let mut keys = line(shortcut.to_string(), false, width, &style);
                                    keys.align = TextAlign::Right;
                                    ui.text(keys);
                                }
                            });
                            y += style.item_height;
                            index += 1;
                        }
                    }
                }
            });
        });
        let handle = self.clone();
        Popup::new(ui, backdrop, list, rows, move |ui| handle.close(ui))
    }

    /// The hover and click of an item. A disabled one has none, and only takes the input.
    fn wire(&self, mut row: Frame, enabled: bool, index: usize) -> Frame {
        if !enabled {
            return row;
        }
        row.cursor = Some(Cursor::Click);
        let handle = self.clone();
        row.set_on_hover(move |ui, _| {
            if let Some(popup) = &mut handle.state.borrow_mut().open {
                popup.activate(ui, Some(index));
            }
        });
        let handle = self.clone();
        row.set_on_leave(move |ui, _| {
            if let Some(popup) = &mut handle.state.borrow_mut().open {
                popup.leave(ui, index);
            }
        });
        let handle = self.clone();
        row.set_on_click(move |ui, _| handle.pick(ui, index));
        row
    }
}

fn item(y: f32, width: f32, color: Color, style: &MenuStyle) -> Frame {
    Frame::new(Size::Px(width), Size::Px(style.item_height), color)
        .at(Vec2::new(INSET, y))
        .radius(style.radius.saturating_sub(2))
}

/// A line of text centered in an item.
fn line(label: String, enabled: bool, width: f32, style: &MenuStyle) -> text::RawText {
    let height = line_height(style.font_size);
    let color = if enabled {
        style.text
    } else {
        style.disabled_text
    };
    text::RawText::new(
        label,
        Size::Px((width - 2.0 * PADDING).max(0.0)),
        Size::Px(height),
        style.font_size,
        color,
    )
    .font(style.font)
    .line_height(LINE_HEIGHT)
    .at(Vec2::new(PADDING, (style.item_height - height) / 2.0))
}

/// `at`, moved so that a box of `size` is inside the window, as far as it fits.
pub(crate) fn fit(at: Vec2, size: Vec2, window: Vec2) -> Vec2 {
    let (max_x, max_y) = (
        (window.x() - size.x()).max(0.0),
        (window.y() - size.y()).max(0.0),
    );
    Vec2::new(at.x().clamp(0.0, max_x), at.y().clamp(0.0, max_y))
}

/// A list of items that opens at a point, for a right click, or under a node. Picking one calls
/// `on_select` with its number, and separators are not counted. It adds nothing to the window
/// until it is opened.
///
/// ```
/// # use yoru::{input::{MouseButton, MouseKind}, utils::{Color, Size}};
/// # use yoru::widgets::{Menu, Rect};
/// # fn demo(ui: &mut yoru::Ui) {
/// let menu = Menu::new(160.0)
///     .item("Cut")
///     .item("Copy")
///     .separator()
///     .disabled_item("Paste")
///     .on_select(|_, index| println!("picked {index}"))
///     .build();
///
/// Rect::new(Size::Px(300.0), Size::Px(200.0), Color::hex(0x181A20))
///     .on_mouse(move |ui, _, event| {
///         if event.kind == MouseKind::Press(MouseButton::Right) {
///             menu.open_at(ui, event.cursor);
///         }
///     })
///     .build(ui);
/// # }
/// ```
pub struct Menu {
    motion: Motion,
    entries: Vec<Entry>,
    width: f32,
    style: MenuStyle,
    backdrop: Option<Backdrop>,
    on_select: Option<Box<dyn FnMut(&mut Ui, usize)>>,
}

impl Menu {
    pub fn new(width: f32) -> Self {
        Self {
            motion: Motion::default(),
            entries: Vec::new(),
            width,
            style: MenuStyle::default(),
            backdrop: None,
            on_select: None,
        }
    }

    pub fn item(mut self, label: impl Into<String>) -> Self {
        self.entries.push(Entry::Item {
            label: label.into(),
            enabled: true,
            shortcut: None,
        });
        self
    }

    /// Shown dimmed, and does nothing when clicked. It still has a number.
    pub fn disabled_item(mut self, label: impl Into<String>) -> Self {
        self.entries.push(Entry::Item {
            label: label.into(),
            enabled: false,
            shortcut: None,
        });
        self
    }

    /// The keys of the item added last, shown beside it. A `MenuBar` also runs it for them.
    ///
    /// ```
    /// # use yoru::{input::Shortcut, widgets::Menu};
    /// Menu::new(200.0).item("Save").shortcut(Shortcut::cmd('s'));
    /// ```
    pub fn shortcut(mut self, keys: Shortcut) -> Self {
        if let Some(Entry::Item { shortcut, .. }) = self.entries.last_mut() {
            *shortcut = Some(keys);
        }
        self
    }

    pub fn separator(mut self) -> Self {
        self.entries.push(Entry::Separator);
        self
    }

    animated_builder!(motion);

    backdrop_builder!("the menu", backdrop);

    pub fn style(mut self, style: MenuStyle) -> Self {
        self.style = style;
        self
    }

    /// Called with the number of the item picked, which closes the menu first.
    ///
    /// ```
    /// # use yoru::widgets::{Menu};
    /// # fn demo() {
    /// let names = ["Rename", "Delete"];
    /// Menu::new(160.0)
    ///     .item(names[0])
    ///     .item(names[1])
    ///     .on_select(move |_, index| println!("{}", names[index]))
    ///     .build();
    /// # }
    /// ```
    pub fn on_select<F: FnMut(&mut Ui, usize) + 'static>(mut self, f: F) -> Self {
        self.on_select = Some(Box::new(f));
        self
    }

    pub fn build(self) -> MenuHandle {
        let handle = MenuHandle {
            state: Rc::new(RefCell::new(State {
                entries: self.entries,
                width: self.width,
                style: self.style,
                backdrop: self.backdrop,
                open: None,
                watch: None,
                motion: self.motion,
            })),
            on_select: Callback::default(),
        };
        if let Some(mut f) = self.on_select {
            handle.on_select.set(move |ui, &index| f(ui, index));
        }
        handle
    }
}
