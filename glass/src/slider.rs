use crate::common::time;
use crate::common::{Callback, Place};
use std::{cell::Cell, rc::Rc, time::Duration};
use yoru::__private::Motion;
use yoru::widgets::Widget;

use yoru_core::{
    FrameHandle, TaskId, Ui,
    input::{DragPhase, ElementState, Key, KeyEvent, NamedKey},
    raw_elements::frame::Frame,
    utils::{Backdrop, Color, Cursor, Ease, Size, Vec2},
};

use crate::GlassStyle;

const HEIGHT: f32 = 34.0;
const RAIL: f32 = 6.0;
/// How far an arrow key moves it.
const STEP: f32 = 0.05;
/// The knob at rest, and while it is held.
const KNOB: Vec2 = Vec2::new(34.0, 22.0);
const HELD: Vec2 = Vec2::new(48.0, HEIGHT);
const GROW: Duration = Duration::from_millis(220);
const LENS: Backdrop = Backdrop::CLEAR.bend(1.0).zoom(1.3);

/// Reads and changes a built `GlassSlider`.
#[derive(Clone)]
pub struct GlassSliderHandle {
    motion: Motion,
    /// The frame of the whole widget.
    pub root: FrameHandle,
    fill: FrameHandle,
    rail: FrameHandle,
    pub(crate) knob: FrameHandle,
    width: Rc<Cell<f32>>,
    style: Rc<Cell<GlassStyle>>,
    value: Rc<Cell<f32>>,
    /// How far the knob has turned into a lens, from 0 to 1.
    held: Rc<Cell<f32>>,
    task: Rc<Cell<Option<TaskId>>>,
    on_change: Callback<f32>,
}

impl GlassSliderHandle {
    /// The look of the knob, and of the rail and fill by `track` and `accent`.
    pub fn set_style(&self, ui: &mut Ui, style: GlassStyle) {
        self.style.set(style);
        style.restyle(ui, self.knob);
        if let Some(mut rail) = self.rail.get_mut(ui) {
            rail.style.color = style.track_or(Widget::Slider);
        }
        if let Some(mut fill) = self.fill.get_mut(ui) {
            fill.style.color = style.accent_or(Widget::Slider);
        }
        self.place(ui);
    }

    /// Where it is, from 0 to 1.
    pub fn value(&self) -> f32 {
        self.value.get()
    }

    /// Resizes it.
    pub fn set_width(&self, ui: &mut Ui, width: f32) {
        self.width.set(width);
        if let Some(mut root) = self.root.get_mut(ui) {
            root.geometry.width = Size::Px(width);
        }
        // the rail is under the fill and the knob
        if let Some(mut rail) = self.rail.get_mut(ui) {
            rail.geometry.width = Size::Px(width);
        }
        self.place(ui);
    }

    /// Replaces what `on_change` runs.
    pub fn set_on_change(&self, f: impl FnMut(&mut Ui, f32) + 'static) {
        self.on_change.set(f);
    }

    /// Clamped to 0..1. It does not call `on_change`.
    pub fn set_value(&self, ui: &mut Ui, value: f32) {
        self.value.set(value.clamp(0.0, 1.0));
        self.place(ui);
    }

    fn place(&self, ui: &mut Ui) {
        let (value, held) = (self.value.get(), self.held.get());
        // where the middle of the knob goes, which keeps a resting knob inside the slider
        let middle = KNOB.x() / 2.0 + value * (self.width.get() - KNOB.x());
        if let Some(mut fill) = self.fill.get_mut(ui) {
            fill.geometry.width = Size::Px(middle);
        }
        let solid = self.style.get().knob_or(Widget::Slider);
        let color = ui.mix(solid, solid.alpha(25), held.min(1.0));
        if let Some(mut knob) = self.knob.get_mut(ui) {
            let size = KNOB.lerp(HELD, held);
            knob.geometry.width = Size::Px(size.x());
            knob.geometry.height = Size::Px(size.y());
            knob.geometry.offset = Vec2::new(middle, HEIGHT / 2.0) - size * 0.5;
            // solid at rest, clear as a lens. Solid, nothing shows through, so it is only glass
            // while it is held and costs nothing otherwise
            knob.backdrop = (held > 0.0).then(|| Box::new(LENS));
            knob.style.color = color;
        }
    }

    fn key(&self, ui: &mut Ui, event: &KeyEvent) {
        let value = self.value.get();
        let to = match event.logical_key {
            Key::Named(NamedKey::ArrowLeft | NamedKey::ArrowDown) => value - STEP,
            Key::Named(NamedKey::ArrowRight | NamedKey::ArrowUp) => value + STEP,
            Key::Named(NamedKey::Home) => 0.0,
            Key::Named(NamedKey::End) => 1.0,
            _ => return,
        };
        // at an end there is nothing to report
        let to = to.clamp(0.0, 1.0);
        if event.state == ElementState::Pressed && to != value {
            self.set_value(ui, to);
            self.on_change.call(ui, to);
        }
    }

    fn hold(&self, ui: &mut Ui, held: bool) {
        if let Some(task) = self.task.take() {
            let _ = ui.cancel(task);
        }
        let (from, to) = (self.held.get(), if held { 1.0 } else { 0.0 });
        let inner = self.clone();
        let task = self
            .knob
            .animate(ui, time(self.motion, GROW), Ease::Back, move |ui, _, t| {
                inner.held.set(from + (to - from) * t);
                inner.place(ui);
            });
        self.task.set(Some(task));
    }
}

/// A value from 0 to 1, set by clicking or dragging. The knob is solid until it is held, then it
/// grows into a lens over the rail.
///
/// ```
/// # use yoru_glass::GlassSlider;
/// # fn demo(ui: &mut yoru_core::Ui) {
/// GlassSlider::new(240.0)
///     .value(0.5)
///     .on_change(|_, value| println!("{value}"))
///     .build(ui);
/// # }
/// ```
pub struct GlassSlider {
    motion: Motion,
    width: f32,
    value: f32,
    place: Place,
    style: Option<GlassStyle>,
    on_change: Option<Box<dyn FnMut(&mut Ui, f32)>>,
}

impl GlassSlider {
    animated_builder!();

    /// A slider `width` wide, starting at 0.
    pub fn new(width: f32) -> Self {
        Self {
            motion: Motion::default(),
            width,
            value: 0.0,
            place: Place::default(),
            style: None,
            on_change: None,
        }
    }

    style_builder!(
        /// The look of the knob: its radius, rim and shadow. Its color is `GlassColor::Knob`.
    );

    /// Where it starts, clamped to 0..1.
    pub fn value(mut self, value: f32) -> Self {
        self.value = value.clamp(0.0, 1.0);
        self
    }

    placement_builders!();

    /// Runs with the new value, from 0 to 1, as the user moves it.
    pub fn on_change(mut self, f: impl FnMut(&mut Ui, f32) + 'static) -> Self {
        self.on_change = Some(Box::new(f));
        self
    }

    /// Adds the slider to `ui`.
    pub fn build(self, ui: &mut Ui) -> GlassSliderHandle {
        let mut area = Frame::new(Size::Px(self.width), Size::Px(HEIGHT), Color::TRANSPARENT);
        area.cursor = Some(Cursor::Click);
        let root = ui.frame(area);
        crate::colors::ringed(ui, root.into());
        self.place.apply(ui, root);

        let rail = |width: f32, color: Color| {
            Frame::new(Size::Px(width), Size::Px(RAIL), color)
                .radius((RAIL / 2.0) as u32)
                .at(Vec2::new(0.0, (HEIGHT - RAIL) / 2.0))
        };
        let style = self.style.unwrap_or_else(|| GlassStyle {
            radius: (HEIGHT / 2.0) as u32,
            shadow_blur: 10.0,
            ..GlassStyle::of(Widget::Slider)
        });
        // a layer above the rail, so it can bend it
        let mut lens = style.frame(Size::Px(KNOB.x()), Size::Px(KNOB.y()));
        lens.style.gradient = None;
        lens.stops = None;

        let (mut fill, mut knob) = (root, root);
        let mut track_rail = root;
        root.add(ui, |ui| {
            let track = style.track_or(Widget::Slider);
            track_rail = ui.frame(rail(self.width, track));
            fill = ui.frame(rail(0.0, style.accent_or(Widget::Slider)));
            knob = ui.frame(lens);
        });

        let handle = GlassSliderHandle {
            motion: self.motion,
            root: root,
            fill,
            rail: track_rail,
            knob: knob,
            width: Rc::new(Cell::new(self.width)),
            style: Rc::new(Cell::new(style)),
            value: Rc::new(Cell::new(self.value)),
            held: Rc::default(),
            task: Rc::default(),
            on_change: Callback::new(self.on_change),
        };
        handle.place(ui);

        // keys given by the app take the place of its own
        let inner = handle.clone();
        if let Some(mut frame) = root.get_mut(ui) {
            if self.place.on_key.is_none() {
                let keys = handle.clone();
                frame.set_on_key(move |ui, _, event| keys.key(ui, event));
            }
            frame.set_on_drag(move |ui, (_, geometry), drag| {
                match drag.phase {
                    DragPhase::Start => inner.hold(ui, true),
                    DragPhase::End => inner.hold(ui, false),
                    DragPhase::Move => {}
                }
                let room = (inner.width.get() - KNOB.x()).max(1.0);
                let value = (drag.cursor.x() - geometry.pos.x() - KNOB.x() / 2.0) / room;
                let value = value.clamp(0.0, 1.0);
                if value == inner.value.get() {
                    return;
                }
                inner.set_value(ui, value);
                inner.on_change.call(ui, value);
            });
        }
        handle
    }
}

handle_methods!(GlassSliderHandle);
