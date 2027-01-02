use crate::colors;
use crate::common::time;
use std::{cell::Cell, rc::Rc, time::Duration};
use yoru::__private::Motion;
use yoru::widgets::Widget;

use yoru_core::{
    EventId, FrameHandle, NodeId, TaskId, Ui,
    raw_elements::frame::Frame,
    utils::{Color, Ease, Size, Vec2},
};

use crate::{GlassStyle, common::Callback, dropdown::below, panel::flatten, popup};

/// Under the lists of `GlassDropdown`, so one can be used inside.
const LAYER: u16 = 92;
const POP: Duration = Duration::from_millis(240);
const SHUT: Duration = Duration::from_millis(130);

/// Opens and closes a built `GlassPopover`.
#[derive(Clone)]
pub struct GlassPopoverHandle {
    motion: Motion,
    pub(crate) root: FrameHandle,
    /// The glass card, which the content is in.
    pub card: FrameHandle,
    size: Vec2,
    escape: Rc<Cell<Option<EventId>>>,
    /// Hides it once it has shrunk away.
    hiding: Rc<Cell<Option<TaskId>>>,
    on_close: Callback<()>,
}

impl GlassPopoverHandle {
    /// Whether it is open.
    pub fn is_open(&self) -> bool {
        self.escape.get().is_some()
    }

    /// Opens under `anchor`, or above it when only that fits.
    pub fn open_below(&self, ui: &mut Ui, anchor: NodeId) {
        let Some(area) = ui.area(anchor) else {
            return;
        };
        self.close(ui);
        let at = below(area.pos, area.size.y(), self.size, ui.window_size());
        if let Some(task) = self.hiding.take() {
            let _ = ui.cancel(task);
        }
        if let Some(mut shade) = self.root.get_mut(ui) {
            shade.visible = true;
            shade.blocks_input = true;
        }
        self.listen(ui);
        let size = self.size;
        // it drops into place and grows
        let surface = self.card;
        self.card
            .animate(ui, time(self.motion, POP), Ease::Back, move |ui, _, t| {
                if let Some(mut card) = surface.get_mut(ui) {
                    card.geometry.offset = at - Vec2::new(0.0, (1.0 - t) * 10.0);
                    card.geometry.height = Size::Px(size.y() * (0.7 + 0.3 * t));
                }
            });
        let popover = self.clone();
        let escape = ui.on_escape(move |ui| popover.dismiss(ui));
        self.escape.set(Some(escape));
    }

    /// The look of the card.
    pub fn set_style(&self, ui: &mut Ui, style: GlassStyle) {
        style.restyle(ui, self.card);
    }

    /// Replaces the handler, see `GlassPopover::on_close`.
    pub fn set_on_close(&self, mut f: impl FnMut(&mut Ui) + 'static) {
        self.on_close.set(move |ui, ()| f(ui));
    }

    /// The user closes it: a click outside the card or Escape.
    fn dismiss(&self, ui: &mut Ui) {
        if self.is_open() {
            self.close(ui);
            self.on_close.call(ui, ());
        }
    }

    /// Closes it and removes it, with the content, from the window.
    pub fn remove(&self, ui: &mut Ui) {
        self.close(ui);
        if let Some(task) = self.hiding.take() {
            let _ = ui.cancel(task);
        }
        let _ = self.root.remove(ui);
    }

    /// The content is kept for the next time it opens.
    pub fn close(&self, ui: &mut Ui) {
        let Some(escape) = self.escape.take() else {
            return;
        };
        let _ = ui.remove_event(escape);
        // or typing would go on in a field that cannot be seen
        if ui.focused().and_then(|id| ui.root_of(id)) == Some(self.root.id) {
            ui.blur();
        }
        // what is behind can be used while it shrinks away
        if let Some(mut shade) = self.root.get_mut(ui) {
            shade.blocks_input = false;
            shade.handlers = None;
        }
        popup::shrink(ui, self.card.id, time(self.motion, SHUT));
        let root = self.root;
        let task = ui.timeout(time(self.motion, SHUT), move |ui| {
            if let Some(mut element) = root.get_mut(ui) {
                element.visible = false;
            }
        });
        self.hiding.set(Some(task));
    }

    /// A click on the shade closes it, which `close` takes away while it shrinks.
    fn listen(&self, ui: &mut Ui) {
        let popover = self.clone();
        if let Some(mut element) = self.root.get_mut(ui) {
            element.set_on_click(move |ui, _| popover.dismiss(ui));
        }
    }
}

/// A glass card that opens by another element, and closes for a click outside of it or Escape. It
/// is built closed.
///
/// ```
/// # use yoru_glass::{GlassButton, GlassPopover};
/// # fn demo(ui: &mut yoru_core::Ui) {
/// let popover = GlassPopover::new(220.0, 120.0).build(ui, |_| {});
/// let button = GlassButton::new("More", 100.0, 40.0).build(ui);
/// button.set_on_click(ui, move |ui| popover.open_below(ui, button.root.id));
/// # }
/// ```
pub struct GlassPopover {
    motion: Motion,
    width: f32,
    height: f32,
    style: Option<GlassStyle>,
    on_close: Option<Box<dyn FnMut(&mut Ui)>>,
}

impl GlassPopover {
    animated_builder!();

    /// A card of `width` by `height`, shown beside what it is opened at.
    pub fn new(width: f32, height: f32) -> Self {
        Self {
            motion: Motion::default(),
            width,
            height,
            style: None,
            on_close: None,
        }
    }

    /// For the popovers of other widgets, which animate as they do.
    pub(crate) fn motion(mut self, motion: Motion) -> Self {
        self.motion = motion;
        self
    }

    style_builder!(
        /// The look of the card.
    );

    /// Called when the user closes it with a click outside the card or Escape, and not when the
    /// app does with `close`.
    pub fn on_close(mut self, f: impl FnMut(&mut Ui) + 'static) -> Self {
        self.on_close = Some(Box::new(f));
        self
    }

    /// `content` adds what goes in the card.
    pub fn build(self, ui: &mut Ui, content: impl FnOnce(&mut Ui)) -> GlassPopoverHandle {
        let ui = &mut ui.at_root();
        let mut shade = Frame::new(Size::Fill, Size::Fill, Color::TRANSPARENT)
            .block_input(true)
            .visible(false);
        shade.geometry.layer = LAYER;
        let root = ui.frame(shade);
        crate::colors::ringed(ui, root.into());

        let style = self.style.unwrap_or_else(|| GlassStyle {
            radius: 16,
            tint: colors::tint(Widget::Popover, 130),
            ..GlassStyle::of(Widget::Popover)
        });
        let mut card = root;
        root.add(ui, |ui| {
            let frame = style
                .frame(Size::Px(self.width), Size::Px(self.height))
                .block_input(true)
                .round_clip(true);
            card = ui.frame(frame);
            card.add(ui, content);
            flatten(ui, card.into());
        });

        let handle = GlassPopoverHandle {
            motion: self.motion,
            root: root,
            card: card,
            size: Vec2::new(self.width, self.height),
            escape: Rc::default(),
            hiding: Rc::default(),
            on_close: Callback::default(),
        };
        if let Some(f) = self.on_close {
            handle.set_on_close(f);
        }
        handle
    }
}
