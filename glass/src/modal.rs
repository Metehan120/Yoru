use crate::colors;
use crate::common::time;
use std::{cell::Cell, rc::Rc, time::Duration};
use yoru::__private::Motion;
use yoru::widgets::Widget;

use yoru_core::{
    EventId, FrameHandle, NodeId, TaskId, Ui,
    layout::{Align, Justify, StackLayout},
    raw_elements::frame::Frame,
    utils::{Color, Ease, Size},
};

use crate::{GlassStyle, common::Callback, panel::flatten};

const SHUT: Duration = Duration::from_millis(140);

/// Under the lists of `GlassDropdown`, so one can be used inside.
const LAYER: u16 = 90;
const POP: Duration = Duration::from_millis(260);

/// Opens and closes a built `GlassModal`.
#[derive(Clone)]
pub struct GlassModalHandle {
    motion: Motion,
    /// The shade over the window.
    pub root: FrameHandle,
    /// The glass card in the middle, which the content is in.
    pub card: FrameHandle,
    height: f32,
    open: Rc<Cell<bool>>,
    escape: Rc<Cell<Option<EventId>>>,
    hiding: Rc<Cell<Option<TaskId>>>,
    close_on_backdrop: bool,
    close_on_escape: bool,
    on_close: Callback<()>,
}

impl From<GlassModalHandle> for NodeId {
    fn from(handle: GlassModalHandle) -> Self {
        handle.root.id
    }
}

impl GlassModalHandle {
    /// Whether it is shown.
    pub fn is_open(&self) -> bool {
        self.open.get()
    }

    /// Shows it.
    pub fn open(&self, ui: &mut Ui) {
        if self.open.replace(true) {
            return;
        }
        if let Some(task) = self.hiding.take() {
            let _ = ui.cancel(task);
        }
        if let Some(mut element) = self.root.get_mut(ui) {
            element.visible = true;
        }
        let height = self.height;
        let surface = self.card;
        self.card
            .animate(ui, time(self.motion, POP), Ease::Back, move |ui, _, t| {
                if let Some(mut card) = surface.get_mut(ui) {
                    card.geometry.height = Size::Px(height * (0.85 + 0.15 * t));
                }
            });
        if self.close_on_escape {
            let modal = self.clone();
            let escape = ui.on_escape(move |ui| modal.dismiss(ui));
            self.escape.set(Some(escape));
        }
    }

    /// The look of the card.
    pub fn set_style(&self, ui: &mut Ui, style: GlassStyle) {
        style.restyle(ui, self.card);
    }

    /// Closes it if it is open, and opens it if not.
    pub fn toggle(&self, ui: &mut Ui) {
        if self.is_open() {
            self.close(ui);
        } else {
            self.open(ui);
        }
    }

    /// Closes it at once and removes it, with the content, from the window.
    pub fn remove(&self, ui: &mut Ui) {
        self.close(ui);
        if let Some(task) = self.hiding.take() {
            let _ = ui.cancel(task);
        }
        let _ = self.root.remove(ui);
    }

    /// Replaces the handler, see `GlassModal::on_close`.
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

    /// The content is kept for the next time it opens.
    pub fn close(&self, ui: &mut Ui) {
        if !self.open.replace(false) {
            return;
        }
        // or typing would go on in a field that cannot be seen
        if ui.focused().and_then(|id| ui.root_of(id)) == Some(self.root.id) {
            ui.blur();
        }
        let height = self.height;
        let surface = self.card;
        self.card
            .animate(ui, time(self.motion, SHUT), Ease::In, move |ui, _, t| {
                if let Some(mut card) = surface.get_mut(ui) {
                    card.geometry.height = Size::Px(height * (1.0 - 0.3 * t));
                }
            });
        let root = self.root;
        let task = ui.timeout(time(self.motion, SHUT), move |ui| {
            if let Some(mut element) = root.get_mut(ui) {
                element.visible = false;
            }
        });
        self.hiding.set(Some(task));
        if let Some(escape) = self.escape.take() {
            let _ = ui.remove_event(escape);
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
    motion: Motion,
    width: f32,
    height: f32,
    layer: u16,
    open: bool,
    close_on_backdrop: bool,
    close_on_escape: bool,
    style: Option<GlassStyle>,
    on_close: Option<Box<dyn FnMut(&mut Ui)>>,
}

impl GlassModal {
    animated_builder!();

    /// A card of `width` by `height` over the middle of the window, closed until opened.
    pub fn new(width: f32, height: f32) -> Self {
        Self {
            motion: Motion::default(),
            width,
            height,
            layer: LAYER,
            open: false,
            close_on_backdrop: true,
            close_on_escape: true,
            style: None,
            on_close: None,
        }
    }

    style_builder!(
        /// The look of the card.
    );

    /// Shown from the start. It is hidden unless this is set.
    pub fn open(mut self, open: bool) -> Self {
        self.open = open;
        self
    }

    /// Whether a click outside the card closes it. On by default.
    pub fn close_on_backdrop(mut self, close: bool) -> Self {
        self.close_on_backdrop = close;
        self
    }

    /// Whether Escape closes it. On by default.
    pub fn close_on_escape(mut self, close: bool) -> Self {
        self.close_on_escape = close;
        self
    }

    /// How many layers above the window it draws, 90 unless set.
    pub fn layer(mut self, layer: u16) -> Self {
        self.layer = layer;
        self
    }

    /// Called when the user closes it with a click outside the card or Escape, and not when the
    /// app does with `close`.
    pub fn on_close(mut self, f: impl FnMut(&mut Ui) + 'static) -> Self {
        self.on_close = Some(Box::new(f));
        self
    }

    /// `content` adds what goes in the card.
    pub fn build(self, ui: &mut Ui, content: impl FnOnce(&mut Ui)) -> GlassModalHandle {
        let ui = &mut ui.at_root();
        let mut shade = Frame::new(Size::Fill, Size::Fill, Color::rgba(0, 0, 0, 90))
            .block_input(true)
            .visible(false);
        shade.geometry.layer = self.layer;
        let root = ui.frame(shade);
        crate::colors::ringed(ui, root.into());

        let mut middle = StackLayout::horizontal(Size::Fill, Size::Fill);
        middle.align = Align::Center;
        middle.justify = Justify::Center;

        let style = self.style.unwrap_or_else(|| GlassStyle {
            tint: colors::tint(Widget::Modal, 120),
            ..GlassStyle::of(Widget::Modal)
        });
        let mut card = root;
        root.add(ui, |ui| {
            ui.stack(middle, |ui| {
                // takes the input itself, so a click on it never reaches the shade
                let frame = style
                    .frame(Size::Px(self.width), Size::Px(self.height))
                    .block_input(true)
                    .round_clip(true);
                card = ui.frame(frame);
                card.add(ui, content);
                flatten(ui, card.into());
            });
        });

        let handle = GlassModalHandle {
            motion: self.motion,
            root: root,
            card: card,
            height: self.height,
            open: Rc::default(),
            escape: Rc::default(),
            hiding: Rc::default(),
            close_on_backdrop: self.close_on_backdrop,
            close_on_escape: self.close_on_escape,
            on_close: Callback::default(),
        };
        if let Some(f) = self.on_close {
            handle.set_on_close(f);
        }
        let modal = handle.clone();
        if let Some(mut element) = root.get_mut(ui) {
            element.set_on_click(move |ui, _| {
                if modal.close_on_backdrop {
                    modal.dismiss(ui);
                }
            });
        }
        if self.open {
            handle.open(ui);
        }
        handle
    }
}
