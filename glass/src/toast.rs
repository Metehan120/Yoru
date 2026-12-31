use crate::colors;
use std::{cell::Cell, rc::Rc, time::Duration};
use yoru::widgets::Widget;

use yoru_core::{
    NodeId, Ui,
    layout::{Align, Justify, StackLayout},
    utils::Size,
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
        }
    }

    /// How long each one stays.
    pub fn duration(mut self, duration: Duration) -> Self {
        self.duration = duration;
        self
    }

    pub fn show(&self, ui: &mut Ui, text: impl Into<String>) {
        let ui = &mut ui.at_root();
        // made at the first message
        let stack = match self.stack.get().filter(|&id| !ui.is_stale(id)) {
            Some(id) => id,
            None => {
                let mut layout = StackLayout::vertical(Size::Fill, Size::Fill)
                    .gap(10.0)
                    .padding(20.0);
                layout.align = Align::Center;
                layout.justify = Justify::End;
                layout.geometry.layer = LAYER;
                let id = ui.stack(layout, |_| {});
                self.stack.set(Some(id));
                id
            }
        };
        let style = GlassStyle {
            radius: (HEIGHT / 2.0) as u32,
            tint: colors::tint(Widget::Toast, 120),
            ..GlassStyle::of(Widget::Toast)
        };
        let text = text.into();
        let mut toast = stack;
        ui.child_of(stack, |ui| {
            toast = ui.frame(style.frame(Size::Px(WIDTH), Size::Px(HEIGHT)));
            ui.child_of(toast, |ui| {
                ui.text(popup::label(Widget::Toast, text, WIDTH - 28.0, HEIGHT));
            });
        });
        ui.timeout(self.duration, move |ui| {
            ui.remove_element(toast);
        });
    }
}
