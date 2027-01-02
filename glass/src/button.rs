use crate::common::Place;
use crate::common::time;
use std::{cell::Cell, rc::Rc, time::Duration};
use yoru::__private::Motion;
use yoru::widgets::Widget;

use yoru_core::{
    FrameHandle, TaskId, TextHandle, Ui,
    input::{MouseButton, MouseKind},
    raw_elements::text::RawText,
    utils::{Color, Cursor, Ease, Size, TextAlign, Vec2},
};

use crate::GlassStyle;
#[cfg(feature = "icons")]
use yoru_core::utils::{Icon, Span};

const FONT_SIZE: f32 = 15.0;
const LINE_HEIGHT: f32 = 1.6;
const FADE: Duration = Duration::from_millis(160);
/// How much whiter the glass gets under the mouse.
const HOVER: f32 = 0.18;
/// And for a moment when it is clicked.
const FLASH: f32 = 0.45;

/// Changes a built `GlassButton`.
#[derive(Clone)]
pub struct GlassButtonHandle {
    /// The frame of the whole widget. The label is inside it.
    pub root: FrameHandle,
    label: TextHandle,
    fade: Fade,
}

impl GlassButtonHandle {
    /// Another look, of the pill and of its label.
    pub fn set_style(&self, ui: &mut Ui, style: GlassStyle) {
        self.fade.style.set(style);
        if let Some(task) = self.fade.task.take() {
            let _ = ui.cancel(task);
        }
        self.fade.tint.set(style.tint);
        style.restyle(ui, self.root);
        if let Some(mut label) = self.label.get_mut(ui) {
            label.style.color = style.text_or(Widget::Button);
        }
    }

    /// The icon stays.
    pub fn set_text(&self, ui: &mut Ui, text: &str) {
        if let Some(mut label) = self.label.get_mut(ui) {
            #[cfg(feature = "icons")]
            if let Some(icon) = label.text.chars().next().and_then(Icon::from_char) {
                label.set_spans(with_icon(icon, text));
                return;
            }
            label.text = text.to_string().into();
        }
    }

    /// Puts an icon before the text, or in place of the one there.
    #[cfg(feature = "icons")]
    pub fn set_icon(&self, ui: &mut Ui, icon: Icon) {
        if let Some(mut label) = self.label.get_mut(ui) {
            let text = label.text.to_string();
            label.set_spans(with_icon(icon, without_icon(&text)));
        }
    }

    /// Resizes the button. A pill stays one, and a radius that was asked for is kept.
    pub fn set_size(&self, ui: &mut Ui, width: f32, height: f32) {
        if let Some(mut frame) = self.root.get_mut(ui) {
            // a pill stays one, and a radius that was asked for stays as it is
            if let Size::Px(old) = frame.geometry.height
                && frame.style.radius == ((old / 2.0) as u32).into()
            {
                frame.style.radius = ((height / 2.0) as u32).into();
            }
            frame.geometry.set_px(width, height);
        }
        if let Some(mut label) = self.label.get_mut(ui) {
            let line = FONT_SIZE * LINE_HEIGHT;
            label.geometry.set_px(width, line);
            label.geometry.offset = Vec2::new(0.0, (height - line) / 2.0);
        }
    }

    /// Replaces what a click runs.
    pub fn set_on_click(&self, ui: &mut Ui, mut f: impl FnMut(&mut Ui) + 'static) {
        if let Some(mut element) = self.root.get_mut(ui) {
            element.set_on_click(move |ui, _| f(ui));
        }
    }
}

#[cfg(feature = "icons")]
const ICON_GAP: &str = "  ";

#[cfg(feature = "icons")]
fn with_icon(icon: Icon, text: &str) -> impl Iterator<Item = Span> {
    let text = (!text.is_empty()).then(|| Span::new([ICON_GAP, text].concat()));
    std::iter::once(Span::icon(icon)).chain(text)
}

#[cfg(feature = "icons")]
fn without_icon(label: &str) -> &str {
    let mut chars = label.chars();
    match chars.next().and_then(Icon::from_char) {
        Some(_) => chars
            .as_str()
            .strip_prefix(ICON_GAP)
            .unwrap_or(chars.as_str()),
        None => label,
    }
}

/// The look, the tint on screen, and the fade that is changing it.
#[derive(Clone)]
struct Fade {
    motion: Motion,
    style: Rc<Cell<GlassStyle>>,
    tint: Rc<Cell<Color>>,
    task: Rc<Cell<Option<TaskId>>>,
}

impl Fade {
    fn press(&self, ui: &mut Ui, root: FrameHandle) {
        let style = self.style.get();
        self.tint.set(style.tint.lighten(FLASH));
        self.to(ui, root, style.tint.lighten(HOVER));
    }

    fn to(&self, ui: &mut Ui, root: FrameHandle, to: Color) {
        let style = self.style.get();
        if let Some(task) = self.task.take() {
            let _ = ui.cancel(task);
        }
        let from = self.tint.get();
        let tint = self.tint.clone();
        let surface = root;
        let task = root.animate(ui, time(self.motion, FADE), Ease::Out, move |ui, _, t| {
            tint.set(ui.mix(from, to, t));
            if let Some(mut frame) = surface.get_mut(ui) {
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
    motion: Motion,
    label: String,
    width: f32,
    height: f32,
    place: Place,
    style: GlassStyle,
    on_click: Option<Box<dyn FnMut(&mut Ui)>>,
    #[cfg(feature = "icons")]
    icon: Option<Icon>,
}

impl GlassButton {
    animated_builder!();

    /// A button of `width` by `height` with `label` on it, shaped as a pill unless given another
    /// radius.
    pub fn new(label: &str, width: f32, height: f32) -> Self {
        Self {
            motion: Motion::default(),
            label: label.to_string(),
            width,
            height,
            place: Place::default(),
            style: GlassStyle {
                radius: (height / 2.0) as u32,
                ..GlassStyle::of(Widget::Button)
            },
            on_click: None,
            #[cfg(feature = "icons")]
            icon: None,
        }
    }

    placement_builders!();

    /// For the buttons of other widgets, which animate as they do.
    pub(crate) fn motion(mut self, motion: Motion) -> Self {
        self.motion = motion;
        self
    }

    /// What this one looks like, instead of the glass of the theme.
    pub fn style(mut self, style: GlassStyle) -> Self {
        self.style = style;
        self
    }

    /// An icon beside the label.
    #[cfg(feature = "icons")]
    pub fn icon(mut self, icon: Icon) -> Self {
        self.icon = Some(icon);
        self
    }

    /// Runs on each click.
    pub fn on_click(mut self, f: impl FnMut(&mut Ui) + 'static) -> Self {
        self.on_click = Some(Box::new(f));
        self
    }

    /// Adds the button to `ui`.
    pub fn build(self, ui: &mut Ui) -> GlassButtonHandle {
        let style = self.style;
        let mut frame = style.frame(Size::Px(self.width), Size::Px(self.height));
        frame.cursor = Some(Cursor::Click);
        let root = ui.frame(frame);
        crate::colors::ringed(ui, root.into());
        self.place.apply(ui, root);

        let line = FONT_SIZE * LINE_HEIGHT;
        let mut label = RawText::new(
            self.label,
            Size::Px(self.width),
            Size::Px(line),
            FONT_SIZE,
            style.text_or(Widget::Button),
        )
        .at(Vec2::new(0.0, (self.height - line) / 2.0));
        label.style.line_height = LINE_HEIGHT;
        label.align = TextAlign::Center;
        let mut label_id = None;
        root.add(ui, |ui| label_id = Some(ui.text(label)));
        let label_id = label_id.expect("child_of runs its closure");
        let fade = Fade {
            style: Rc::new(Cell::new(style)),
            tint: Rc::new(Cell::new(style.tint)),
            task: Rc::default(),
            motion: self.motion,
        };
        let handle = GlassButtonHandle {
            root: root,
            label: label_id,
            fade: fade.clone(),
        };
        #[cfg(feature = "icons")]
        if let Some(icon) = self.icon {
            handle.set_icon(ui, icon);
        }

        let mut on_click = self.on_click;
        if let Some(mut frame) = root.get_mut(ui) {
            let enter = fade.clone();
            frame.set_on_hover(move |ui, _| {
                let lit = enter.style.get().tint.lighten(HOVER);
                enter.to(ui, root, lit);
            });
            let press = fade.clone();
            frame.set_on_leave(move |ui, _| {
                let rest = fade.style.get().tint;
                fade.to(ui, root, rest);
            });
            let raw = self.place.on_mouse.clone();
            frame.set_on_mouse(move |ui, id, event| {
                if let Some(f) = &raw {
                    (f.borrow_mut())(ui, id, event);
                }
                if event.kind == MouseKind::Press(MouseButton::Left) {
                    press.press(ui, root);
                }
            });
            // always set, so the button takes the press instead of what is behind it
            frame.set_on_click(move |ui, _| {
                if let Some(f) = on_click.as_mut() {
                    f(ui);
                }
            });
        }
        handle
    }
}

handle_methods!(GlassButtonHandle);
