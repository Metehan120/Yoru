use crate::colors;
use std::{cell::Cell, rc::Rc, time::Duration};
use yoru::widgets::Widget;

use yoru_core::{
    NodeId, TaskId, Ui,
    raw_elements::frame::Frame,
    utils::{Color, Cursor, Ease, Size, Vec2},
};

use crate::GlassStyle;

pub(crate) const WIDTH: f32 = 64.0;
pub(crate) const HEIGHT: f32 = 32.0;
pub(crate) const INSET: f32 = 3.0;
const KNOB: f32 = HEIGHT - 2.0 * INSET;
const SLIDE: Duration = Duration::from_millis(280);
const ON: Color = colors::toggle(Widget::Toggle);

/// Where the knob rests and what the track is tinted.
fn target(on: bool, style: GlassStyle) -> (Vec2, Color) {
    let x = if on { WIDTH - INSET - KNOB } else { INSET };
    (Vec2::new(x, INSET), if on { ON } else { style.tint })
}

/// Reads and changes a built `GlassToggle`.
#[derive(Clone)]
pub struct GlassToggleHandle {
    pub root: NodeId,
    pub(crate) knob: NodeId,
    on: Rc<Cell<bool>>,
    style: GlassStyle,
    tint: Rc<Cell<Color>>,
    task: Rc<Cell<Option<TaskId>>>,
}

impl GlassToggleHandle {
    pub fn is_on(&self) -> bool {
        self.on.get()
    }

    /// Slides to `on`. It does not call `on_change`.
    pub fn set_on(&self, ui: &mut Ui, on: bool) {
        if self.on.replace(on) == on {
            return;
        }
        if let Some(task) = self.task.take() {
            ui.cancel(task);
        }
        let Some(from) = ui.frame_mut(self.knob).map(|knob| knob.geometry.offset) else {
            return;
        };
        let (to, to_tint) = target(on, self.style);
        let from_tint = self.tint.get();
        let (root, style, tint) = (self.root, self.style, self.tint.clone());
        let task = ui.animate(self.knob, SLIDE, Ease::Back, move |ui, knob, t| {
            if let Some(mut knob) = ui.frame_mut(knob) {
                knob.geometry.offset = from.lerp(to, t);
            }
            // the knob may swing past its end, the color must not
            tint.set(ui.mix(from_tint, to_tint, t.min(1.0)));
            if let Some(mut track) = ui.frame_mut(root) {
                style.paint(&mut track, tint.get());
            }
        });
        self.task.set(Some(task));
    }
}

/// An on/off switch with a glass track, whose knob springs across.
///
/// ```
/// # use yoru_glass::GlassToggle;
/// # fn demo(ui: &mut yoru_core::Ui) {
/// GlassToggle::new()
///     .on_change(|_, on| println!("{on}"))
///     .build(ui);
/// # }
/// ```
pub struct GlassToggle {
    on: bool,
    at: Vec2,
    style: GlassStyle,
    on_change: Option<Box<dyn FnMut(&mut Ui, bool)>>,
}

impl GlassToggle {
    pub fn new() -> Self {
        Self {
            on: false,
            at: Vec2::ZERO,
            style: GlassStyle {
                radius: (HEIGHT / 2.0) as u32,
                shadow_blur: 10.0,
                tint: colors::tint(Widget::Toggle, 70)
                    .alpha(crate::GlobalGlassTheme::current().opacity),
                ..GlassStyle::of(Widget::Toggle)
            },
            on_change: None,
        }
    }

    pub fn on(mut self, on: bool) -> Self {
        self.on = on;
        self
    }

    pub fn at(mut self, offset: impl Into<Vec2>) -> Self {
        self.at = offset.into();
        self
    }

    /// The look of the track while off. It keeps its size.
    pub fn style(mut self, style: GlassStyle) -> Self {
        self.style = style;
        self
    }

    pub fn on_change(mut self, f: impl FnMut(&mut Ui, bool) + 'static) -> Self {
        self.on_change = Some(Box::new(f));
        self
    }

    pub fn build(self, ui: &mut Ui) -> GlassToggleHandle {
        let style = self.style;
        let (knob_at, tint) = target(self.on, style);
        let mut track = style.frame(Size::Px(WIDTH), Size::Px(HEIGHT)).at(self.at);
        style.paint(&mut track, tint);
        track.cursor = Some(Cursor::Click);
        let root = ui.frame(track);
        crate::colors::ringed(ui, root);

        let knob_frame = Frame::new(Size::Px(KNOB), Size::Px(KNOB), colors::knob(Widget::Toggle))
            .circle()
            .shadow(Vec2::new(0.0, 2.0), 6.0, Color::rgba(0, 0, 0, 90))
            .at(knob_at);
        let mut knob = root;
        ui.child_of(root, |ui| knob = ui.frame(knob_frame));

        let handle = GlassToggleHandle {
            root,
            knob,
            on: Rc::new(Cell::new(self.on)),
            style,
            tint: Rc::new(Cell::new(tint)),
            task: Rc::default(),
        };
        let inner = handle.clone();
        let mut on_change = self.on_change;
        if let Some(mut frame) = ui.frame_mut(root) {
            frame.set_on_click(move |ui, _| {
                let on = !inner.is_on();
                inner.set_on(ui, on);
                if let Some(f) = on_change.as_mut() {
                    f(ui, on);
                }
            });
        }
        handle
    }
}

impl Default for GlassToggle {
    fn default() -> Self {
        Self::new()
    }
}
