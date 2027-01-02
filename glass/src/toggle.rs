use crate::colors;
use crate::common::time;
use crate::common::{Callback, Place};
use std::{cell::Cell, rc::Rc, time::Duration};
use yoru::__private::Motion;
use yoru::widgets::Widget;

use yoru_core::{
    FrameHandle, TaskId, Ui,
    raw_elements::frame::Frame,
    utils::{Color, Cursor, Ease, Size, Vec2},
};

use crate::GlassStyle;

pub(crate) const WIDTH: f32 = 64.0;
pub(crate) const HEIGHT: f32 = 32.0;
pub(crate) const INSET: f32 = 3.0;
const KNOB: f32 = HEIGHT - 2.0 * INSET;
const SLIDE: Duration = Duration::from_millis(280);

/// Where the knob rests and what the track is tinted.
fn target(on: bool, style: GlassStyle) -> (Vec2, Color) {
    let x = if on { WIDTH - INSET - KNOB } else { INSET };
    let lit = style
        .accent
        .map_or_else(|| colors::toggle(Widget::Toggle), |c| c.alpha(170));
    (Vec2::new(x, INSET), if on { lit } else { style.tint })
}

/// Reads and changes a built `GlassToggle`.
#[derive(Clone)]
pub struct GlassToggleHandle {
    /// The frame of the whole widget.
    pub root: FrameHandle,
    pub(crate) knob: FrameHandle,
    on: Rc<Cell<bool>>,
    style: Rc<Cell<GlassStyle>>,
    tint: Rc<Cell<Color>>,
    task: Rc<Cell<Option<TaskId>>>,
    on_change: Callback<bool>,
    motion: Rc<Cell<Motion>>,
}

impl GlassToggleHandle {
    /// How long the knob takes to slide on the next changes, or `None` to switch at once.
    pub fn set_animated(&self, duration: Option<Duration>) {
        self.motion.set(Motion::new(duration));
    }

    /// The look of the track while off, with `accent` while on, and of the knob. It keeps its
    /// size.
    pub fn set_style(&self, ui: &mut Ui, style: GlassStyle) {
        self.style.set(style);
        if let Some(task) = self.task.take() {
            let _ = ui.cancel(task);
        }
        let (at, tint) = target(self.is_on(), style);
        self.tint.set(tint);
        style.restyle(ui, self.root);
        if let Some(mut track) = self.root.get_mut(ui) {
            style.paint(&mut track, tint);
        }
        if let Some(mut knob) = self.knob.get_mut(ui) {
            knob.geometry.offset = at;
            knob.style.color = style.knob_or(Widget::Toggle);
        }
    }

    /// Whether it is on.
    pub fn is_on(&self) -> bool {
        self.on.get()
    }

    /// Replaces what `on_change` runs.
    pub fn set_on_change(&self, f: impl FnMut(&mut Ui, bool) + 'static) {
        self.on_change.set(f);
    }

    /// Slides to `on`. It does not call `on_change`.
    pub fn set_on(&self, ui: &mut Ui, on: bool) {
        if self.on.replace(on) == on {
            return;
        }
        if let Some(task) = self.task.take() {
            let _ = ui.cancel(task);
        }
        let Some(from) = self.knob.get_mut(ui).map(|knob| knob.geometry.offset) else {
            return;
        };
        let style = self.style.get();
        let (to, to_tint) = target(on, style);
        let from_tint = self.tint.get();
        let (root, tint) = (self.root, self.tint.clone());
        let time = time(self.motion.get(), SLIDE);
        let part = self.knob;
        let task = self.knob.animate(ui, time, Ease::Back, move |ui, _, t| {
            if let Some(mut knob) = part.get_mut(ui) {
                knob.geometry.offset = from.lerp(to, t);
            }
            // the knob may swing past its end, the color must not
            tint.set(ui.mix(from_tint, to_tint, t.min(1.0)));
            if let Some(mut track) = root.get_mut(ui) {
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
    place: Place,
    motion: Motion,
    style: GlassStyle,
    on_change: Option<Box<dyn FnMut(&mut Ui, bool)>>,
}

impl GlassToggle {
    /// A switch that starts off.
    pub fn new() -> Self {
        Self {
            on: false,
            place: Place::default(),
            motion: Motion::default(),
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

    /// Whether it starts on.
    pub fn on(mut self, on: bool) -> Self {
        self.on = on;
        self
    }

    placement_builders!();

    animated_builder!();

    /// The look of the track while off. It keeps its size.
    pub fn style(mut self, style: GlassStyle) -> Self {
        self.style = style;
        self
    }

    /// Runs with the new state when the user flips it.
    pub fn on_change(mut self, f: impl FnMut(&mut Ui, bool) + 'static) -> Self {
        self.on_change = Some(Box::new(f));
        self
    }

    /// Adds the toggle to `ui`.
    pub fn build(self, ui: &mut Ui) -> GlassToggleHandle {
        let style = self.style;
        let (knob_at, tint) = target(self.on, style);
        let mut track = style.frame(Size::Px(WIDTH), Size::Px(HEIGHT));
        style.paint(&mut track, tint);
        track.cursor = Some(Cursor::Click);
        let root = ui.frame(track);
        crate::colors::ringed(ui, root.into());
        self.place.apply(ui, root);

        let knob_frame = Frame::new(
            Size::Px(KNOB),
            Size::Px(KNOB),
            style.knob_or(Widget::Toggle),
        )
        .circle()
        .shadow(Vec2::new(0.0, 2.0), 6.0, Color::rgba(0, 0, 0, 90))
        .at(knob_at);
        let mut knob = root;
        root.add(ui, |ui| knob = ui.frame(knob_frame));

        let handle = GlassToggleHandle {
            root: root,
            knob: knob,
            on: Rc::new(Cell::new(self.on)),
            style: Rc::new(Cell::new(style)),
            tint: Rc::new(Cell::new(tint)),
            task: Rc::default(),
            on_change: Callback::new(self.on_change),
            motion: Rc::new(Cell::new(self.motion)),
        };
        let inner = handle.clone();
        if let Some(mut element) = root.get_mut(ui) {
            element.set_on_click(move |ui, _| {
                let on = !inner.is_on();
                inner.set_on(ui, on);
                inner.on_change.call(ui, on);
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

handle_methods!(GlassToggleHandle);
