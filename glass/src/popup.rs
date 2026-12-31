//! The glass list over the window that `GlassDropdown` and `GlassMenu` open.

use crate::colors;
use std::{cell::Cell, rc::Rc, time::Duration};
use yoru::widgets::Widget;

use yoru_core::{
    EventId, NodeId, Ui,
    input::{ElementState, Key, NamedKey},
    raw_elements::{frame::Frame, text::RawText},
    utils::{Color, Cursor, Ease, Size, Vec2},
};

use crate::GlassStyle;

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
pub(crate) struct Popup(pub(crate) Rc<Cell<Option<(NodeId, EventId)>>>);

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

/// How high the list of `count` rows is.
pub(crate) fn height(count: usize) -> f32 {
    count.min(VISIBLE) as f32 * ROW + 2.0 * PAD
}

impl Popup {
    pub fn is_open(&self) -> bool {
        self.0.get().is_some()
    }

    pub fn close(&self, ui: &mut Ui) {
        if let Some((backdrop, escape)) = self.0.take() {
            ui.remove_event(escape);
            shut(ui, backdrop);
        }
    }

    /// Opens the list with its corner at `at`. A click outside of it or Escape closes it, and a
    /// click on a row closes it and then calls `pick`.
    pub fn open(
        &self,
        ui: &mut Ui,
        kind: Widget,
        at: Vec2,
        width: f32,
        rows: &[String],
        chosen: Option<usize>,
        pick: impl Fn(&mut Ui, usize) + 'static,
    ) {
        // a list that is only given other rows stays where it is
        let fresh = !self.is_open();
        if let Some((backdrop, escape)) = self.0.take() {
            ui.remove_event(escape);
            ui.remove_element(backdrop);
        }
        let height = height(rows.len());

        let mut backdrop = Frame::new(Size::Fill, Size::Fill, Color::TRANSPARENT).block_input(true);
        backdrop.geometry.layer = LAYER;
        let popup = self.clone();
        backdrop.set_on_click(move |ui, _| popup.close(ui));

        let style = GlassStyle {
            radius: 16,
            // darker than a panel, so it can be read over anything
            tint: colors::tint(kind, 130),
            ..GlassStyle::of(kind)
        };
        let list = style
            .frame(Size::Px(width), Size::Px(height))
            .at(at)
            .round_clip(true)
            .scrollable(rows.len() > VISIBLE)
            .block_input(true);

        let pick = Rc::new(pick);
        let root = &mut ui.at_root();
        let backdrop = root.frame(backdrop);
        crate::colors::ringed(root, backdrop);
        let mut list_id = backdrop;
        root.child_of(backdrop, |ui| {
            list_id = ui.frame(list);
            ui.child_of(list_id, |ui| {
                for (index, text) in rows.iter().enumerate() {
                    let rest = if chosen == Some(index) {
                        colors::highlight(kind, 55)
                    } else {
                        Color::TRANSPARENT
                    };
                    let mut row = Frame::new(Size::Px(width - 2.0 * PAD), Size::Px(ROW), rest)
                        .radius(12)
                        .at(Vec2::new(PAD, PAD + index as f32 * ROW));
                    row.cursor = Some(Cursor::Click);
                    let hovered = colors::highlight(kind, 35);
                    row.set_on_hover(move |_, (mut style, _)| style.color = hovered);
                    row.set_on_leave(move |_, (mut style, _)| style.color = rest);
                    let (popup, pick) = (self.clone(), pick.clone());
                    row.set_on_click(move |ui, _| {
                        // not for a list that is on its way out
                        if !popup.is_open() {
                            return;
                        }
                        popup.close(ui);
                        pick(ui, index);
                    });
                    let row = ui.frame(row);
                    ui.child_of(row, |ui| {
                        ui.text(label(kind, text.clone(), width - 2.0 * PAD - 28.0, ROW));
                    });
                }
            });
        });

        // it drops into place
        let time = if fresh { POP } else { Duration::ZERO };
        root.animate(list_id, time, Ease::Back, move |ui, id, t| {
            if let Some(mut list) = ui.frame_mut(id) {
                list.geometry.offset = at - Vec2::new(0.0, (1.0 - t) * 10.0);
                list.geometry.height = Size::Px(height * (0.7 + 0.3 * t));
            }
        });

        let popup = self.clone();
        let escape = ui.on_keyboard_event(move |ui, event| {
            if event.state == ElementState::Pressed
                && event.logical_key == Key::Named(NamedKey::Escape)
            {
                popup.close(ui);
            }
        });
        self.0.set(Some((backdrop, escape)));
    }
}

/// Lets a list, popover or the like that is closing shrink away before it goes. `shade` is what is
/// over the window under it, which stops taking input at once.
pub(crate) fn shut(ui: &mut Ui, shade: NodeId) {
    if let Some(mut frame) = ui.frame_mut(shade) {
        frame.blocks_input = false;
        frame.handlers = None;
    }
    if let Some(&card) = ui.children(shade).first() {
        shrink(ui, card, SHUT);
    }
    ui.timeout(SHUT, move |ui| {
        ui.remove_element(shade);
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
