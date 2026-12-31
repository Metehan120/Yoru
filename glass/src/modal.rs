use crate::colors;
use std::{cell::Cell, rc::Rc, time::Duration};
use yoru::widgets::Widget;

use yoru_core::{
    EventId, NodeId, TaskId, Ui,
    input::{ElementState, Key, NamedKey},
    layout::{Align, Justify, StackLayout},
    raw_elements::frame::Frame,
    utils::{Color, Ease, Size},
};

use crate::{GlassStyle, panel::flatten};

const SHUT: Duration = Duration::from_millis(140);

/// Under the lists of `GlassDropdown`, so one can be used inside.
const LAYER: u16 = 90;
const POP: Duration = Duration::from_millis(260);

/// Opens and closes a built `GlassModal`.
#[derive(Clone)]
pub struct GlassModalHandle {
    /// The shade over the window.
    pub root: NodeId,
    pub card: NodeId,
    height: f32,
    open: Rc<Cell<bool>>,
    escape: Rc<Cell<Option<EventId>>>,
    hiding: Rc<Cell<Option<TaskId>>>,
}

impl GlassModalHandle {
    pub fn is_open(&self) -> bool {
        self.open.get()
    }

    pub fn open(&self, ui: &mut Ui) {
        if self.open.replace(true) {
            return;
        }
        if let Some(task) = self.hiding.take() {
            ui.cancel(task);
        }
        if let Some(mut shade) = ui.frame_mut(self.root) {
            shade.visible = true;
        }
        let height = self.height;
        ui.animate(self.card, POP, Ease::Back, move |ui, card, t| {
            if let Some(mut card) = ui.frame_mut(card) {
                card.geometry.height = Size::Px(height * (0.85 + 0.15 * t));
            }
        });
        let modal = self.clone();
        let escape = ui.on_keyboard_event(move |ui, event| {
            if event.state == ElementState::Pressed
                && event.logical_key == Key::Named(NamedKey::Escape)
            {
                modal.close(ui);
            }
        });
        self.escape.set(Some(escape));
    }

    /// The content is kept for the next time it opens.
    pub fn close(&self, ui: &mut Ui) {
        if !self.open.replace(false) {
            return;
        }
        let height = self.height;
        ui.animate(self.card, SHUT, Ease::In, move |ui, card, t| {
            if let Some(mut card) = ui.frame_mut(card) {
                card.geometry.height = Size::Px(height * (1.0 - 0.3 * t));
            }
        });
        let root = self.root;
        let task = ui.timeout(SHUT, move |ui| {
            if let Some(mut shade) = ui.frame_mut(root) {
                shade.visible = false;
            }
        });
        self.hiding.set(Some(task));
        if let Some(escape) = self.escape.take() {
            ui.remove_event(escape);
        }
    }
}

/// A glass card in the middle of the window, over a shade. A click outside of it or Escape closes
/// it. It is built closed.
///
/// ```
/// # use yoru_glass::GlassModal;
/// # fn demo(ui: &mut yoru_core::Ui) {
/// let modal = GlassModal::new(320.0, 180.0).build(ui, |_| {});
/// modal.open(ui);
/// # }
/// ```
pub struct GlassModal {
    width: f32,
    height: f32,
}

impl GlassModal {
    pub fn new(width: f32, height: f32) -> Self {
        Self { width, height }
    }

    /// `content` adds what goes in the card.
    pub fn build(self, ui: &mut Ui, content: impl FnOnce(&mut Ui)) -> GlassModalHandle {
        let ui = &mut ui.at_root();
        let mut shade = Frame::new(Size::Fill, Size::Fill, Color::rgba(0, 0, 0, 90))
            .block_input(true)
            .visible(false);
        shade.geometry.layer = LAYER;
        let root = ui.frame(shade);
        crate::colors::ringed(ui, root);

        let mut middle = StackLayout::horizontal(Size::Fill, Size::Fill);
        middle.align = Align::Center;
        middle.justify = Justify::Center;

        let style = GlassStyle {
            tint: colors::tint(Widget::Modal, 120),
            ..GlassStyle::of(Widget::Modal)
        };
        let mut card = root;
        ui.child_of(root, |ui| {
            ui.stack(middle, |ui| {
                // takes the input itself, so a click on it never reaches the shade
                let frame = style
                    .frame(Size::Px(self.width), Size::Px(self.height))
                    .block_input(true)
                    .round_clip(true);
                card = ui.frame(frame);
                ui.child_of(card, content);
                flatten(ui, card);
            });
        });

        let handle = GlassModalHandle {
            root,
            card,
            height: self.height,
            open: Rc::default(),
            escape: Rc::default(),
            hiding: Rc::default(),
        };
        let modal = handle.clone();
        if let Some(mut shade) = ui.frame_mut(root) {
            shade.set_on_click(move |ui, _| modal.close(ui));
        }
        handle
    }
}
