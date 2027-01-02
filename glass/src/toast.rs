use crate::colors;
use std::{cell::Cell, rc::Rc, time::Duration};
use yoru::widgets::Widget;
use yoru_core::StackHandle;

use yoru_core::{
    FrameHandle, Ui,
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
    pub(crate) stack: Rc<Cell<Option<StackHandle>>>,
    style: Rc<Cell<Option<GlassStyle>>>,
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
    /// Messages that stay for 3 seconds, stacked at the bottom of the window, in the middle.
    pub fn new() -> Self {
        Self {
            stack: Rc::default(),
            style: Rc::default(),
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

    /// The look of the messages that `show` adds.
    pub fn style(self, style: GlassStyle) -> Self {
        self.style.set(Some(style));
        self
    }

    /// The look of the messages that `show` adds from now on.
    pub fn set_style(&self, style: GlassStyle) {
        self.style.set(Some(style));
    }

    /// How long each one stays.
    pub fn duration(mut self, duration: Duration) -> Self {
        self.duration = duration;
        self
    }

    /// Adds a message after those already shown. A click takes it away early, and so does
    /// `ui.remove_element` with the id returned.
    pub fn show(&self, ui: &mut Ui, text: impl Into<String>) -> FrameHandle {
        let style = self.style.get().unwrap_or_else(|| GlassStyle {
            radius: (HEIGHT / 2.0) as u32,
            tint: colors::tint(Widget::Toast, 120),
            ..GlassStyle::of(Widget::Toast)
        });
        self.show_styled(ui, text, style)
    }

    /// `show` with another look, for example for an error.
    pub fn show_styled(
        &self,
        ui: &mut Ui,
        text: impl Into<String>,
        style: GlassStyle,
    ) -> FrameHandle {
        let ui = &mut ui.at_root();
        // made at the first message
        let stack = match self.stack.get().filter(|&id| !id.is_stale(ui)) {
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
        let mut toast = None;
        stack.add(ui, |ui| {
            let mut frame = style.frame(Size::Px(WIDTH), Size::Px(HEIGHT));
            frame.cursor = Some(Cursor::Click);
            let shown = ui.frame(frame);
            toast = Some(shown);
            shown.add(ui, |ui| {
                let mut label = popup::label(Widget::Toast, text, WIDTH - 28.0, HEIGHT);
                label.style.color = style.text_or(Widget::Toast);
                ui.text(label);
            });
        });
        let toast = toast.expect("child_of runs its closure");
        if let Some(mut element) = toast.get_mut(ui) {
            element.set_on_click(move |ui, _| {
                let _ = toast.remove(ui);
            });
        }
        toast.after(ui, self.duration, |ui, id| {
            let _ = id.remove(ui);
        });
        toast
    }

    /// Takes away every message.
    pub fn clear(&self, ui: &mut Ui) {
        if let Some(stack) = self.stack.get().filter(|&id| !id.is_stale(ui)) {
            let _ = stack.clear(ui);
        }
    }
}
