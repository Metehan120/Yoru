use crate::widgets::common::{Callback, at_root, glass};
use crate::widgets::motion::Motion;
use crate::widgets::theme::{Widget, WidgetColor};
use std::{cell::Cell, rc::Rc};

use crate::{
    EventId, FrameHandle, NodeId, Ui,
    layout::{Align, Axis, Justify, StackLayout},
    raw_elements::frame::Frame,
    utils::{Backdrop, Color, Size, Vec2},
};

/// Below the dropdowns and menus, which a modal's own content can open.
const LAYER: u16 = 200;

/// Colors of a `Modal`.
#[derive(Clone, Copy)]
pub struct ModalStyle {
    /// The shade over the window behind the card.
    pub backdrop: Color,
    pub card: Color,
    pub border_color: Color,
    pub border_width: f32,
    pub radius: u32,
    /// Alpha 0 for no shadow.
    pub shadow: Color,
}

impl Default for ModalStyle {
    fn default() -> Self {
        Self {
            backdrop: Color::rgba(0, 0, 0, 150),
            card: WidgetColor::Card.of(Widget::Modal, Color::hex(0x181A20)),
            border_color: WidgetColor::Border.of(Widget::Modal, Color::hex(0x2E313B)),
            border_width: 1.0,
            radius: 14,
            shadow: Color::rgba(0, 0, 0, 160),
        }
    }
}

struct State {
    motion: Motion,
    open: Cell<bool>,
    /// The handler for Escape, while open.
    escape: Cell<Option<EventId>>,
    close_on_backdrop: bool,
    close_on_escape: bool,
}

/// Opens and closes a built `Modal`.
#[derive(Clone)]
pub struct ModalHandle {
    /// The shade over the window, a root of its own.
    pub root: FrameHandle,
    /// The card in the middle, which holds the content.
    pub card: FrameHandle,
    state: Rc<State>,
    on_close: Callback<()>,
}

impl From<ModalHandle> for NodeId {
    fn from(handle: ModalHandle) -> Self {
        handle.root.id
    }
}

impl ModalHandle {
    pub fn set_style(&self, ui: &mut Ui, style: ModalStyle) {
        if let Some(mut shade) = self.root.get_mut(ui) {
            shade.style.color = style.backdrop;
        }
        if let Some(mut card) = self.card.get_mut(ui) {
            card.style = Frame::new(Size::Auto, Size::Auto, style.card)
                .radius(style.radius)
                .border(style.border_width, style.border_color)
                .shadow(Vec2::new(0.0, 12.0), 28.0, style.shadow)
                .style;
        }
    }

    pub fn is_open(&self) -> bool {
        self.state.open.get()
    }

    /// Shows it over everything else. A click outside the card or Escape closes it, unless
    /// turned off.
    pub fn open(&self, ui: &mut Ui) {
        if self.is_open() {
            return;
        }
        self.state.open.set(true);
        if let Some(mut element) = self.root.get_mut(ui) {
            element.visible = true;
        }
        self.state
            .motion
            .slide(ui, self.card, Vec2::ZERO, Vec2::new(0.0, 10.0));
        if self.state.close_on_escape {
            let handle = self.clone();
            let escape = ui.on_escape(move |ui| handle.dismiss(ui));
            self.state.escape.set(Some(escape));
        }
    }

    /// Does not call `on_close`, that is for the user closing it.
    pub fn close(&self, ui: &mut Ui) {
        if !self.state.open.replace(false) {
            return;
        }
        // or typing would go on in a field that cannot be seen
        if ui.focused().and_then(|id| ui.root_of(id)) == Some(self.root.id) {
            ui.blur();
        }
        if let Some(mut element) = self.root.get_mut(ui) {
            element.visible = false;
        }
        if let Some(escape) = self.state.escape.take() {
            let _ = ui.remove_event(escape);
        }
    }

    pub fn toggle(&self, ui: &mut Ui) {
        if self.is_open() {
            self.close(ui);
        } else {
            self.open(ui);
        }
    }

    /// Closes it and removes it, with the content, from the window.
    pub fn remove(&self, ui: &mut Ui) {
        self.close(ui);
        let _ = self.root.remove(ui);
    }

    /// Replaces the handler, see `Modal::on_close`.
    pub fn set_on_close<F: FnMut(&mut Ui) + 'static>(&self, mut f: F) {
        self.on_close.set(move |ui, _| f(ui));
    }

    /// The user closes it: a click outside the card or Escape.
    fn dismiss(&self, ui: &mut Ui) {
        if self.is_open() {
            self.close(ui);
            self.on_close.call(ui, &());
        }
    }
}

/// A card in the middle of the window over a shade, which takes all the input until it is closed.
/// It is built once and hidden, so what is in it keeps its state between openings.
///
/// ```
/// # use yoru::{utils::{Size, Vec2}};
/// # use yoru::widgets::{Button, Modal, Text};
/// # fn demo(ui: &mut yoru::Ui) {
/// let confirm = Modal::new(Size::Px(320.0), Size::Px(140.0)).build(ui, |ui| {
///     Text::new("Delete everything?").at(Vec2::new(24.0, 24.0)).build(ui);
/// });
///
/// Button::new("Delete", 120.0, 36.0)
///     .on_click(move |ui| confirm.open(ui))
///     .build(ui);
/// # }
/// ```
pub struct Modal {
    pub(crate) motion: Motion,
    width: Size,
    height: Size,
    style: ModalStyle,
    backdrop: Option<Backdrop>,
    layer: u16,
    open: bool,
    close_on_backdrop: bool,
    close_on_escape: bool,
    on_close: Option<Box<dyn FnMut(&mut Ui)>>,
}

impl Modal {
    /// The size of the card.
    pub fn new(width: Size, height: Size) -> Self {
        Self {
            width,
            height,
            style: ModalStyle::default(),
            backdrop: None,
            layer: LAYER,
            open: false,
            motion: Motion::default(),
            close_on_backdrop: true,
            close_on_escape: true,
            on_close: None,
        }
    }

    animated_builder!(motion);

    backdrop_builder!("the card, and not the shade behind it,", backdrop);

    pub fn style(mut self, style: ModalStyle) -> Self {
        self.style = style;
        self
    }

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

    /// How many layers above the window it draws, 200 unless set.
    pub fn layer(mut self, layer: u16) -> Self {
        self.layer = layer;
        self
    }

    /// Called when the user closes it with a click outside the card or Escape, and not when the
    /// app does with `close`.
    ///
    /// ```
    /// # use yoru::{utils::Size};
    /// # use yoru::widgets::{Modal};
    /// # fn demo(ui: &mut yoru::Ui) {
    /// Modal::new(Size::Px(320.0), Size::Px(140.0))
    ///     .on_close(|_| println!("dismissed"))
    ///     .build(ui, |_| {});
    /// # }
    /// ```
    pub fn on_close<F: FnMut(&mut Ui) + 'static>(mut self, f: F) -> Self {
        self.on_close = Some(Box::new(f));
        self
    }

    /// `content` adds what goes in the card, which is a frame the size given.
    pub fn build(self, ui: &mut Ui, content: impl FnOnce(&mut Ui)) -> ModalHandle {
        let style = self.style;
        // a root of its own, so no parent clips or moves it
        let ui = &mut at_root(ui);

        let mut backdrop = Frame::new(Size::Fill, Size::Fill, style.backdrop)
            .block_input(true)
            .visible(false);
        backdrop.geometry.layer = self.layer;
        let root = ui.frame(backdrop);

        let mut middle = StackLayout::new(Axis::Horizontal, Size::Fill, Size::Fill);
        middle.align = Align::Center;
        middle.justify = Justify::Center;

        let mut card = root;
        root.add(ui, |ui| {
            ui.stack(middle, |ui| {
                // takes the input itself, so a click on it never reaches the shade
                let frame = Frame::new(self.width, self.height, style.card)
                    .radius(style.radius)
                    .border(style.border_width, style.border_color)
                    .shadow(Vec2::new(0.0, 12.0), 28.0, style.shadow)
                    .block_input(true);
                card = ui.frame(glass(frame, self.backdrop));
                card.add(ui, content);
            });
        });

        let handle = ModalHandle {
            root: root,
            card: card,
            state: Rc::new(State {
                open: Cell::new(false),
                escape: Cell::new(None),
                close_on_backdrop: self.close_on_backdrop,
                close_on_escape: self.close_on_escape,
                motion: self.motion,
            }),
            on_close: Callback::default(),
        };
        if let Some(mut f) = self.on_close {
            handle.on_close.set(move |ui, _| f(ui));
        }

        let inner = handle.clone();
        if let Some(mut element) = root.get_mut(ui) {
            element.set_on_click(move |ui, _| {
                if inner.state.close_on_backdrop {
                    inner.dismiss(ui);
                }
            });
        }
        if self.open {
            handle.open(ui);
        }
        handle
    }
}
