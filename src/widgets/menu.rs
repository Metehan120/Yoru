use std::{cell::RefCell, rc::Rc};

use crate::{
    NodeId, Ui,
    input::{ElementState, Key, NamedKey},
    raw_elements::{frame::Frame, text},
    EventId,
    utils::{Color, Cursor, Font, Size, Vec2},
};
use crate::widgets::{
    common::{Callback, LINE_HEIGHT, at_root, line_height},
    dropdown::place,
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
    /// The item under the pointer.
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
            background: Color::hex(0x1B1D24),
            hover: Color::hex(0x2E313B),
            text: Color::WHITE,
            disabled_text: Color::hex(0x6A6D7A),
            separator: Color::hex(0x2E313B),
            border_color: Color::hex(0x3A3D48),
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
    Item { label: String, enabled: bool },
    Separator,
}

struct State {
    entries: Vec<Entry>,
    width: f32,
    style: MenuStyle,
    /// The backdrop that holds the list, and the handler for Escape.
    open: Option<(NodeId, EventId)>,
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
    pub fn is_open(&self) -> bool {
        self.state.borrow().open.is_some()
    }

    /// Shows the menu with its top left corner at `point`, in window coordinates, moved to stay
    /// inside the window. A click outside or Escape closes it.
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
        if let Some((backdrop, escape)) = open {
            ui.remove_element(backdrop);
            ui.remove_event(escape);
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
        let backdrop = self.build_list(ui, at);
        let handle = self.clone();
        let escape = ui.on_keyboard_event(move |ui, event| {
            if event.state == ElementState::Pressed
                && event.logical_key == Key::Named(NamedKey::Escape)
            {
                handle.close(ui);
            }
        });
        self.state.borrow_mut().open = Some((backdrop, escape));
    }

    fn pick(&self, ui: &mut Ui, index: usize) {
        self.close(ui);
        self.on_select.call(ui, &index);
    }

    /// The list goes in a root of its own, so no parent clips it, over a backdrop that closes it
    /// and keeps the input from what is behind.
    fn build_list(&self, ui: &mut Ui, at: Vec2) -> NodeId {
        let state = self.state.borrow();
        let style = state.style;
        let size = state.size();
        let width = size.x() - 2.0 * INSET;
        let ui = &mut at_root(ui);

        let mut backdrop = Frame::new(Size::Fill, Size::Fill, Color::TRANSPARENT).block_input(true);
        backdrop.geometry.layer = LAYER;
        let handle = self.clone();
        backdrop.set_on_click(move |ui, _| handle.close(ui));
        let backdrop = ui.frame(backdrop);

        ui.child_of(backdrop, |ui| {
            let list = Frame::new(Size::Px(size.x()), Size::Px(size.y()), style.background)
                .at(at)
                .radius(style.radius)
                .border(style.border_width, style.border_color)
                .shadow(Vec2::new(0.0, 8.0), 18.0, Color::rgba(0, 0, 0, 140))
                .block_input(true);
            let list = ui.frame(list);
            ui.child_of(list, |ui| {
                let (mut y, mut index) = (INSET, 0);
                for entry in &state.entries {
                    match entry {
                        Entry::Separator => {
                            let line = Frame::new(Size::Px(width), Size::Px(1.0), style.separator)
                                .at(Vec2::new(INSET, y + (style.separator_height - 1.0) / 2.0));
                            ui.frame(line);
                            y += style.separator_height;
                        }
                        Entry::Item { label, enabled } => {
                            let row = item(y, width, &style);
                            let row = ui.frame(self.wire(row, *enabled, index, &style));
                            ui.child_of(row, |ui| {
                                ui.text(line(label.clone(), *enabled, width, &style));
                            });
                            y += style.item_height;
                            index += 1;
                        }
                    }
                }
            });
        });
        backdrop
    }

    /// The hover and click of an item. A disabled one has none, and only takes the input.
    fn wire(&self, mut row: Frame, enabled: bool, index: usize, style: &MenuStyle) -> Frame {
        if !enabled {
            return row;
        }
        let (rest, hover) = (style.background, style.hover);
        row.cursor = Some(Cursor::Click);
        row.set_on_hover(move |_, (mut s, _)| s.color = hover);
        row.set_on_leave(move |_, (mut s, _)| s.color = rest);
        let handle = self.clone();
        row.set_on_click(move |ui, _| handle.pick(ui, index));
        row
    }
}

fn item(y: f32, width: f32, style: &MenuStyle) -> Frame {
    Frame::new(
        Size::Px(width),
        Size::Px(style.item_height),
        style.background,
    )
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
    entries: Vec<Entry>,
    width: f32,
    style: MenuStyle,
    on_select: Option<Box<dyn FnMut(&mut Ui, usize)>>,
}

impl Menu {
    pub fn new(width: f32) -> Self {
        Self {
            entries: Vec::new(),
            width,
            style: MenuStyle::default(),
            on_select: None,
        }
    }

    pub fn item(mut self, label: impl Into<String>) -> Self {
        self.entries.push(Entry::Item {
            label: label.into(),
            enabled: true,
        });
        self
    }

    /// Shown dimmed, and does nothing when clicked. It still has a number.
    pub fn disabled_item(mut self, label: impl Into<String>) -> Self {
        self.entries.push(Entry::Item {
            label: label.into(),
            enabled: false,
        });
        self
    }

    pub fn separator(mut self) -> Self {
        self.entries.push(Entry::Separator);
        self
    }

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
                open: None,
            })),
            on_select: Callback::default(),
        };
        if let Some(mut f) = self.on_select {
            handle.on_select.set(move |ui, &index| f(ui, index));
        }
        handle
    }
}
