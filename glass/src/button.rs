use crate::colors;
use std::{cell::Cell, rc::Rc, time::Duration};
use yoru::widgets::Widget;

use yoru_core::{
    NodeId, TaskId, Ui,
    input::{MouseButton, MouseKind},
    raw_elements::text::RawText,
    utils::{Color, Cursor, Ease, Size, TextAlign, Vec2},
};

use crate::GlassStyle;

const FONT_SIZE: f32 = 15.0;
const LINE_HEIGHT: f32 = 1.6;
const FADE: Duration = Duration::from_millis(160);
/// How much whiter the glass gets under the mouse.
const HOVER: f32 = 0.18;
/// And for a moment when it is clicked.
const FLASH: f32 = 0.45;

/// Changes a built `GlassButton`.
#[derive(Clone, Copy)]
pub struct GlassButtonHandle {
    pub root: NodeId,
    label: NodeId,
}

impl GlassButtonHandle {
    pub fn set_text(&self, ui: &mut Ui, text: &str) {
        if let Some(mut label) = ui.text_mut(self.label) {
            label.text = text.to_string().into();
        }
    }

    pub fn set_on_click(&self, ui: &mut Ui, mut f: impl FnMut(&mut Ui) + 'static) {
        if let Some(mut frame) = ui.frame_mut(self.root) {
            frame.set_on_click(move |ui, _| f(ui));
        }
    }
}

/// The tint on screen, and the fade that is changing it.
#[derive(Clone)]
struct Fade {
    tint: Rc<Cell<Color>>,
    task: Rc<Cell<Option<TaskId>>>,
}

impl Fade {
    fn press(&self, ui: &mut Ui, root: NodeId, style: GlassStyle) {
        self.tint.set(style.tint.lighten(FLASH));
        self.to(ui, root, style, style.tint.lighten(HOVER));
    }

    fn to(&self, ui: &mut Ui, root: NodeId, style: GlassStyle, to: Color) {
        if let Some(task) = self.task.take() {
            ui.cancel(task);
        }
        let from = self.tint.get();
        let tint = self.tint.clone();
        let task = ui.animate(root, FADE, Ease::Out, move |ui, id, t| {
            tint.set(ui.mix(from, to, t));
            if let Some(mut frame) = ui.frame_mut(id) {
                style.paint(&mut frame, tint.get());
            }
        });
        self.task.set(Some(task));
    }
}

/// A glass pill with a centered label, which lights up under the mouse.
///
/// ```
/// # use yoru_glass::GlassButton;
/// # fn demo(ui: &mut yoru_core::Ui) {
/// GlassButton::new("Play", 120.0, 40.0)
///     .on_click(|_| println!("play"))
///     .build(ui);
/// # }
/// ```
pub struct GlassButton {
    label: String,
    width: f32,
    height: f32,
    at: Vec2,
    style: GlassStyle,
    on_click: Option<Box<dyn FnMut(&mut Ui)>>,
}

impl GlassButton {
    pub fn new(label: &str, width: f32, height: f32) -> Self {
        Self {
            label: label.to_string(),
            width,
            height,
            at: Vec2::ZERO,
            style: GlassStyle {
                radius: (height / 2.0) as u32,
                ..GlassStyle::of(Widget::Button)
            },
            on_click: None,
        }
    }

    pub fn at(mut self, offset: impl Into<Vec2>) -> Self {
        self.at = offset.into();
        self
    }

    pub fn style(mut self, style: GlassStyle) -> Self {
        self.style = style;
        self
    }

    pub fn on_click(mut self, f: impl FnMut(&mut Ui) + 'static) -> Self {
        self.on_click = Some(Box::new(f));
        self
    }

    pub fn build(self, ui: &mut Ui) -> GlassButtonHandle {
        let style = self.style;
        let mut frame = style
            .frame(Size::Px(self.width), Size::Px(self.height))
            .at(self.at);
        frame.cursor = Some(Cursor::Click);
        let root = ui.frame(frame);
        crate::colors::ringed(ui, root);

        let line = FONT_SIZE * LINE_HEIGHT;
        let mut label = RawText::new(
            self.label,
            Size::Px(self.width),
            Size::Px(line),
            FONT_SIZE,
            colors::text(Widget::Button),
        )
        .at(Vec2::new(0.0, (self.height - line) / 2.0));
        label.style.line_height = LINE_HEIGHT;
        label.align = TextAlign::Center;
        let mut label_id = root;
        ui.child_of(root, |ui| label_id = ui.text(label));

        let fade = Fade {
            tint: Rc::new(Cell::new(style.tint)),
            task: Rc::default(),
        };
        let mut on_click = self.on_click;
        if let Some(mut frame) = ui.frame_mut(root) {
            let enter = fade.clone();
            frame.set_on_hover(move |ui, _| {
                let lit = style.tint.lighten(HOVER);
                enter.to(ui, root, style, lit);
            });
            let press = fade.clone();
            frame.set_on_leave(move |ui, _| fade.to(ui, root, style, style.tint));
            frame.set_on_mouse(move |ui, _, event| {
                if event.kind == MouseKind::Press(MouseButton::Left) {
                    press.press(ui, root, style);
                }
            });
            // always set, so the button takes the press instead of what is behind it
            frame.set_on_click(move |ui, _| {
                if let Some(f) = on_click.as_mut() {
                    f(ui);
                }
            });
        }
        GlassButtonHandle {
            root,
            label: label_id,
        }
    }
}
