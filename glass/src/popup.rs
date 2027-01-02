//! The glass list over the window that `GlassDropdown` and `GlassMenu` open.

use crate::colors;
use std::{
    cell::{Cell, RefCell},
    rc::Rc,
    time::Duration,
};
use yoru::__private::Motion;
use yoru::widgets::Widget;

use yoru_core::{
    EventId, FrameHandle, NodeId, Ui,
    input::Shortcut,
    input::{ElementState, Key, KeyEvent, MouseKind, NamedKey},
    raw_elements::{frame::Frame, text::RawText},
    utils::{Color, Cursor, Ease, Size, TextAlign, Vec2},
};

use crate::GlassStyle;
use crate::common::time;

pub(crate) const ROW: f32 = 36.0;
const PAD: f32 = 4.0;
/// A longer list scrolls.
const VISIBLE: usize = 8;
const FONT_SIZE: f32 = 14.0;
const LINE_HEIGHT: f32 = 1.6;
/// Over everything an app is likely to have.
const LAYER: u16 = 100;
const POP: Duration = Duration::from_millis(220);
const SHUT: Duration = Duration::from_millis(130);

/// An open list, if there is one. The copies share it.
#[derive(Clone, Default)]
pub(crate) struct Popup(
    pub(crate) Rc<Cell<Option<(FrameHandle, EventId)>>>,
    Rc<RefCell<Keys>>,
);

type Pick = Rc<dyn Fn(&mut Ui, usize)>;

/// What a `GlassMenuBar` is told of the list it opened.
pub(crate) enum Away {
    /// The pointer moved outside of the list.
    Cursor(Vec2),
    /// Left, -1, or Right, 1, was pressed.
    Side(isize),
    Closed,
}

pub(crate) type Watch = Rc<dyn Fn(&mut Ui, Away)>;

/// What the keys need of an open list.
#[derive(Default)]
struct Keys {
    list: Option<FrameHandle>,
    /// The items, without the separators.
    items: Vec<Line>,
    /// The item under the pointer or reached with the keys.
    active: Option<usize>,
    pick: Option<Pick>,
    /// What had the focus before the list took it, if it did.
    before: Option<Option<NodeId>>,
    motion: Motion,
    watch: Option<Watch>,
}

struct Line {
    id: FrameHandle,
    rest: Color,
    lit: Color,
    top: f32,
    enabled: bool,
}

/// The item that Up, Down, Home or End goes to from `at`, around the ends and past those that are
/// not `enabled`. `None` for other keys.
pub(crate) fn step(
    event: &KeyEvent,
    at: Option<usize>,
    count: usize,
    enabled: impl Fn(usize) -> bool,
) -> Option<usize> {
    if event.state != ElementState::Pressed {
        return None;
    }
    let last = count.checked_sub(1)?;
    let (from, by) = match event.logical_key {
        Key::Named(NamedKey::ArrowDown) => (at.map_or(0, |i| i + 1), 1),
        Key::Named(NamedKey::ArrowUp) => (at.map_or(last, |i| i + last), last),
        Key::Named(NamedKey::Home) => (0, 1),
        Key::Named(NamedKey::End) => (last, last),
        _ => return None,
    };
    // going back one is going on by all the others
    (0..count)
        .map(|n| (from + n * by) % count)
        .find(|&i| enabled(i))
}

/// `at`, moved so that a box of `size` is inside the window, as far as it fits.
pub(crate) fn inside(at: Vec2, size: Vec2, window: Vec2) -> Vec2 {
    at.min(window - size).max(Vec2::ZERO)
}

/// A line of text centered in a box `height` high.
pub(crate) fn label(kind: Widget, text: String, width: f32, height: f32) -> RawText {
    let line = FONT_SIZE * LINE_HEIGHT;
    let mut label = RawText::new(
        text,
        Size::Px(width.max(0.0)),
        Size::Px(line),
        FONT_SIZE,
        colors::text(kind),
    )
    .at(Vec2::new(14.0, (height - line) / 2.0));
    label.style.line_height = LINE_HEIGHT;
    label
}

const SEPARATOR: f32 = 9.0;

/// A line of a list.
pub(crate) enum Row<'a> {
    /// One that is not enabled cannot be picked.
    Item {
        text: &'a str,
        enabled: bool,
        shortcut: Option<Shortcut>,
    },
    Separator,
}

impl<'a> Row<'a> {
    pub fn item(text: &'a str) -> Self {
        Self::Item {
            text,
            enabled: true,
            shortcut: None,
        }
    }

    fn height(&self) -> f32 {
        match self {
            Self::Item { .. } => ROW,
            Self::Separator => SEPARATOR,
        }
    }
}

/// How high the list of these rows is.
pub(crate) fn height(rows: &[Row]) -> f32 {
    let all: f32 = rows.iter().map(Row::height).sum();
    all.min(VISIBLE as f32 * ROW) + 2.0 * PAD
}

impl Popup {
    pub fn is_open(&self) -> bool {
        self.0.get().is_some()
    }

    pub fn watch(&self, watch: Watch) {
        self.1.borrow_mut().watch = Some(watch);
    }

    fn tell(&self, ui: &mut Ui, away: Away) {
        let watch = self.1.borrow().watch.clone();
        if let Some(watch) = watch {
            watch(ui, away);
        }
    }

    pub fn close(&self, ui: &mut Ui) {
        if let Some((backdrop, escape)) = self.0.take() {
            let _ = ui.remove_event(escape);
            let motion = self.1.borrow().motion;
            shut(ui, backdrop, time(motion, SHUT));
            let (before, list) = {
                let mut keys = self.1.borrow_mut();
                keys.pick = None;
                (keys.before.take(), keys.list)
            };
            // a press on a row or the backdrop has taken the focus from the list already
            if let Some(before) = before
                && ui
                    .focused()
                    .is_none_or(|id| list.is_some_and(|list| list == id))
            {
                match before.filter(|&id| ui.is_shown(id)) {
                    Some(id) => {
                        let _ = ui.focus(id);
                    }
                    None => {
                        ui.blur();
                    }
                }
            }
            self.tell(ui, Away::Closed);
        }
    }

    /// Gives the open list the focus, so the keys go to it until it closes.
    pub fn focus(&self, ui: &mut Ui) {
        let mut keys = self.1.borrow_mut();
        let Some(list) = keys.list else {
            return;
        };
        if keys.before.is_none() {
            keys.before = Some(ui.focused());
        }
        drop(keys);
        let _ = list.focus(ui);
    }

    /// Moves the highlight.
    pub fn activate(&self, ui: &mut Ui, item: Option<usize>) {
        let mut keys = self.1.borrow_mut();
        let old = std::mem::replace(&mut keys.active, item);
        for (item, on) in [(old, false), (item, true)] {
            if let Some(line) = item.and_then(|i| keys.items.get(i))
                && let Some(mut frame) = line.id.get_mut(ui)
            {
                frame.style.color = if on { line.lit } else { line.rest };
            }
        }
    }

    /// The arrows, Home and End move in the list, and Enter picks. So does Space if `space`, which
    /// a list under a field to type in does not take.
    pub fn key(&self, ui: &mut Ui, event: &KeyEvent, space: bool) {
        if !self.is_open() || event.state != ElementState::Pressed {
            return;
        }
        let side = match event.logical_key {
            Key::Named(NamedKey::ArrowLeft) => Some(-1),
            Key::Named(NamedKey::ArrowRight) => Some(1),
            _ => None,
        };
        if let Some(side) = side {
            self.tell(ui, Away::Side(side));
            return;
        }
        let keys = self.1.borrow();
        let to = step(event, keys.active, keys.items.len(), |i| {
            keys.items[i].enabled
        });
        if let Some(to) = to {
            let (list, top) = (keys.list, keys.items[to].top);
            let all = keys.items.last().map_or(0.0, |line| line.top + ROW + PAD);
            drop(keys);
            self.activate(ui, Some(to));
            let view = VISIBLE as f32 * ROW + 2.0 * PAD;
            // a list that cannot scroll would only be shifted
            if let Some(list) = list.filter(|_| all > view) {
                let scroll = list.scroll(ui).map_or(0.0, |s| s.y());
                let scroll = scroll.clamp(top + ROW + PAD - view, top - PAD);
                list.set_scroll(ui, Vec2::new(0.0, scroll));
            }
            return;
        }
        let confirms = !event.repeat
            && (event.logical_key == Key::Named(NamedKey::Enter)
                || space && event.logical_key == Key::Character(" ".into()));
        let Some((active, pick)) = keys.active.zip(keys.pick.clone()).filter(|_| confirms) else {
            return;
        };
        drop(keys);
        self.close(ui);
        pick(ui, active);
    }

    /// Opens the list with its corner at `at`. A click outside of it or Escape closes it, and a
    /// click on an item closes it and then calls `pick` with its number, separators not counted.
    pub fn open(
        &self,
        ui: &mut Ui,
        kind: Widget,
        at: Vec2,
        width: f32,
        rows: &[Row],
        chosen: Option<usize>,
        look: Option<GlassStyle>,
        motion: Motion,
        pick: impl Fn(&mut Ui, usize) + 'static,
    ) {
        // a list that is only given other rows stays where it is
        let fresh = !self.is_open();
        if let Some((backdrop, escape)) = self.0.take() {
            let _ = ui.remove_event(escape);
            let _ = backdrop.remove(ui);
        }
        let height = height(rows);
        let scrolls = rows.iter().map(Row::height).sum::<f32>() > VISIBLE as f32 * ROW;

        let mut backdrop = Frame::new(Size::Fill, Size::Fill, Color::TRANSPARENT).block_input(true);
        backdrop.geometry.layer = LAYER;
        let popup = self.clone();
        backdrop.set_on_click(move |ui, _| popup.close(ui));
        if self.1.borrow().watch.is_some() {
            let popup = self.clone();
            backdrop.set_on_mouse(move |ui, _, event| {
                if event.kind == MouseKind::Move {
                    popup.tell(ui, Away::Cursor(event.cursor));
                }
            });
        }

        let style = look.unwrap_or_else(|| GlassStyle {
            radius: 16,
            // darker than a panel, so it can be read over anything
            tint: colors::tint(kind, 130),
            ..GlassStyle::of(kind)
        });
        let mut list = style
            .frame(Size::Px(width), Size::Px(height))
            .at(at)
            .round_clip(true)
            .scrollable(scrolls)
            .block_input(true);
        // Escape is for closing it
        list.escape = false;
        let popup = self.clone();
        list.set_on_key(move |ui, _, event| popup.key(ui, event, true));

        let pick: Pick = Rc::new(pick);
        let mut items = Vec::new();
        let root = &mut ui.at_root();
        let backdrop = root.frame(backdrop);
        crate::colors::ringed(root, backdrop.into());
        let mut list_id = backdrop;
        backdrop.add(root, |ui| {
            list_id = ui.frame(list);
            list_id.add(ui, |ui| {
                let (mut index, mut y) = (0, PAD);
                for row in rows {
                    let top = y;
                    y += row.height();
                    let Row::Item {
                        text,
                        enabled,
                        shortcut,
                    } = *row
                    else {
                        ui.frame(
                            Frame::new(
                                Size::Px(width - 2.0 * PAD - 16.0),
                                Size::Px(1.0),
                                style.rim,
                            )
                            .at(Vec2::new(PAD + 8.0, top + (SEPARATOR - 1.0) / 2.0)),
                        );
                        continue;
                    };
                    let number = index;
                    index += 1;
                    let rest = if chosen == Some(number) {
                        style.highlight_or(kind, 55)
                    } else {
                        Color::TRANSPARENT
                    };
                    let mut frame = Frame::new(Size::Px(width - 2.0 * PAD), Size::Px(ROW), rest)
                        .radius(12)
                        .at(Vec2::new(PAD, top));
                    if enabled {
                        frame.cursor = Some(Cursor::Click);
                        let popup = self.clone();
                        frame.set_on_hover(move |ui, _| popup.activate(ui, Some(number)));
                        let popup = self.clone();
                        frame.set_on_leave(move |ui, _| {
                            // the keys may have moved on from it
                            if popup.1.borrow().active == Some(number) {
                                popup.activate(ui, None);
                            }
                        });
                        let (popup, pick) = (self.clone(), pick.clone());
                        frame.set_on_click(move |ui, _| {
                            // not for a list that is on its way out
                            if !popup.is_open() {
                                return;
                            }
                            popup.close(ui);
                            pick(ui, number);
                        });
                    } else {
                        // or the click would be one outside of the list
                        frame.set_on_click(|_, _| {});
                    }
                    let frame = ui.frame(frame);
                    // the list takes the keys, not its rows
                    let _ = frame.set_tab_stop(ui, false);
                    let lit = if chosen == Some(number) { 80 } else { 35 };
                    items.push(Line {
                        id: frame,
                        rest,
                        lit: style.highlight_or(kind, lit),
                        top,
                        enabled,
                    });
                    frame.add(ui, |ui| {
                        let mut label =
                            label(kind, text.to_string(), width - 2.0 * PAD - 28.0, ROW);
                        label.style.color = if enabled {
                            style.text_or(kind)
                        } else {
                            style.text_or(kind).alpha(100)
                        };
                        ui.text(label);
                        if let Some(shortcut) = shortcut {
                            let mut keys = self::label(
                                kind,
                                shortcut.to_string(),
                                width - 2.0 * PAD - 28.0,
                                ROW,
                            );
                            keys.align = TextAlign::Right;
                            keys.style.color = style.text_or(kind).alpha(140);
                            ui.text(keys);
                        }
                    });
                }
            });
        });

        // it drops into place
        let pop = if fresh {
            time(motion, POP)
        } else {
            Duration::ZERO
        };
        let list = list_id;
        list_id.animate(root, pop, Ease::Back, move |ui, _, t| {
            if let Some(mut list) = list.get_mut(ui) {
                list.geometry.offset = at - Vec2::new(0.0, (1.0 - t) * 10.0);
                list.geometry.height = Size::Px(height * (0.7 + 0.3 * t));
            }
        });

        let popup = self.clone();
        let escape = ui.on_escape(move |ui| popup.close(ui));
        self.0.set(Some((backdrop, escape)));
        {
            let mut keys = self.1.borrow_mut();
            keys.list = Some(list_id);
            keys.items = items;
            keys.active = None;
            keys.pick = Some(pick);
            keys.motion = motion;
        }
        self.activate(ui, chosen);
    }
}

/// Lets a list, popover or the like that is closing shrink away before it goes. `shade` is what is
/// over the window under it, which stops taking input at once.
pub(crate) fn shut(ui: &mut Ui, shade: FrameHandle, time: Duration) {
    if let Some(mut frame) = shade.get_mut(ui) {
        frame.blocks_input = false;
        frame.handlers = None;
    }
    if let Some(&card) = shade.children(ui).first() {
        shrink(ui, card, time);
    }
    ui.timeout(time, move |ui| {
        let _ = shade.remove(ui);
    });
}

/// Moves a card up while it gets shorter.
pub(crate) fn shrink(ui: &mut Ui, card: NodeId, time: Duration) {
    let Some((at, size)) = ui
        .frame_mut(card)
        .map(|card| (card.geometry.offset, card.geometry.height))
    else {
        return;
    };
    let Size::Px(height) = size else {
        return;
    };
    ui.animate(card, time, Ease::In, move |ui, id, t| {
        if let Some(mut card) = ui.frame_mut(id) {
            card.geometry.offset = at - Vec2::new(0.0, t * 8.0);
            card.geometry.height = Size::Px(height * (1.0 - 0.5 * t));
        }
    });
}
