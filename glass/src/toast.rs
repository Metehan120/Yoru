use crate::colors;
use std::{cell::Cell, rc::Rc, time::Duration};
use yoru::widgets::Widget;

use yoru_core::{
    NodeId, Ui,
    layout::{Align, Justify, StackLayout},
    utils::{Cursor, Size},
};

use crate::{GlassStyle, popup};

const WIDTH: f32 = 280.0;
const HEIGHT: f32 = 44.0;
const LAYER: u16 = 95;

/// Short messages at the bottom of the window that go away by themselves. One handle is for one
/// window.
///
/// ```
/// # use yoru_glass::GlassToasts;
/// # fn demo(ui: &mut yoru_core::Ui) {
/// let toasts = GlassToasts::new();
/// toasts.show(ui, "Saved");
/// # }
/// ```
#[derive(Clone)]
pub struct GlassToasts {
    pub(crate) stack: Rc<Cell<Option<NodeId>>>,
    duration: Duration,
    align: Align,
    top: bool,
}

impl Default for GlassToasts {
    fn default() -> Self {
        Self::new()
    }
}

impl GlassToasts {
    pub fn new() -> Self {
        Self {
            stack: Rc::default(),
            duration: Duration::from_secs(3),
            align: Align::Center,
            top: false,
        }
    }

    /// At the left, the middle or the right of the window. Set before the first message.
    pub fn align(mut self, align: Align) -> Self {
        self.align = align;
        self
    }

    /// At the top of the window instead of the bottom. Set before the first message.
    pub fn top(mut self, top: bool) -> Self {
        self.top = top;
        self
    }

    /// How long each one stays.
    pub fn duration(mut self, duration: Duration) -> Self {
        self.duration = duration;
        self
    }

    /// Adds a message after those already shown. A click takes it away early, and so does
    /// `ui.remove_element` with the id returned.
    pub fn show(&self, ui: &mut Ui, text: impl Into<String>) -> NodeId {
        let style = GlassStyle {
            radius: (HEIGHT / 2.0) as u32,
            tint: colors::tint(Widget::Toast, 120),
            ..GlassStyle::of(Widget::Toast)
        };
        self.show_styled(ui, text, style)
    }

    /// `show` with another look, for example for an error.
    pub fn show_styled(&self, ui: &mut Ui, text: impl Into<String>, style: GlassStyle) -> NodeId {
        let ui = &mut ui.at_root();
        // made at the first message
        let stack = match self.stack.get().filter(|&id| !ui.is_stale(id)) {
            Some(id) => id,
            None => {
                let mut layout = StackLayout::vertical(Size::Fill, Size::Fill)
                    .gap(10.0)
                    .padding(20.0);
                layout.align = self.align;
                layout.justify = if self.top {
                    Justify::Start
                } else {
                    Justify::End
                };
                layout.geometry.layer = LAYER;
                let id = ui.stack(layout, |_| {});
                self.stack.set(Some(id));
                id
            }
        };
        let text = text.into();
        let mut toast = stack;
        ui.child_of(stack, |ui| {
            let mut frame = style.frame(Size::Px(WIDTH), Size::Px(HEIGHT));
            frame.cursor = Some(Cursor::Click);
            toast = ui.frame(frame);
            ui.child_of(toast, |ui| {
                ui.text(popup::label(Widget::Toast, text, WIDTH - 28.0, HEIGHT));
            });
        });
        if let Some(mut frame) = ui.frame_mut(toast) {
            frame.set_on_click(move |ui, _| {
                ui.remove_element(toast);
            });
        }
        ui.after(toast, self.duration, |ui, id| {
            ui.remove_element(id);
        });
        toast
    }

    /// Takes away every message.
    pub fn clear(&self, ui: &mut Ui) {
        if let Some(stack) = self.stack.get().filter(|&id| !ui.is_stale(id)) {
            ui.clear_children(stack);
        }
    }
}
