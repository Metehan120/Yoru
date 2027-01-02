use std::{cell::Cell, rc::Rc};

use crate::widgets::theme::{Widget, WidgetColor};
use crate::{
    FrameHandle, Ui,
    input::{ElementState, Key, KeyEvent, NamedKey},
    raw_elements::frame::Frame,
    utils::{Color, Cursor, Shape, Size, Vec2},
    widgets::common::{Callback, Placement, glass, part},
};

/// How far an arrow key moves it.
const STEP: f32 = 0.05;

/// Colors and sizes of a `Slider`. No `knob_radius` makes the knob round.
#[derive(Clone, Copy)]
pub struct SliderStyle {
    pub track: Color,
    pub fill: Color,
    pub knob: Color,
    pub track_height: f32,
    pub track_radius: u32,
    pub knob_size: f32,
    pub knob_radius: Option<u32>,
    pub knob_border_width: f32,
    pub knob_border_color: Color,
}

impl Default for SliderStyle {
    fn default() -> Self {
        Self {
            track: WidgetColor::Track.of(Widget::Slider, Color::hex(0x23262F)),
            fill: Widget::Slider.accent(),
            knob: WidgetColor::Knob.of(Widget::Slider, Color::WHITE),
            track_height: 6.0,
            track_radius: 3,
            knob_size: 20.0,
            knob_radius: None,
            knob_border_width: 0.0,
            knob_border_color: WidgetColor::Knob.of(Widget::Slider, Color::WHITE),
        }
    }
}

/// Reads and changes a built `Slider`.
#[derive(Clone)]
pub struct SliderHandle {
    pub root: FrameHandle,
    track: FrameHandle,
    fill: FrameHandle,
    thumb: FrameHandle,
    value: Rc<Cell<f32>>,
    width: Rc<Cell<f32>>,
    style: Rc<Cell<SliderStyle>>,
    on_change: Callback<f32>,
}

handle_methods!(SliderHandle);

impl SliderHandle {
    pub fn value(&self) -> f32 {
        self.value.get()
    }

    /// Clamped to 0..1. Does not call `on_change`.
    ///
    /// ```
    /// # use yoru::{widgets::{Button, Slider}};
    /// # fn demo(ui: &mut yoru::Ui) {
    /// let volume = Slider::new(240.0).value(0.8).build(ui);
    /// Button::new("Mute", 80.0, 32.0)
    ///     .on_click(move |ui| volume.set_value(ui, 0.0))
    ///     .build(ui);
    /// # }
    /// ```
    pub fn set_value(&self, ui: &mut Ui, value: f32) {
        self.value.set(value.clamp(0.0, 1.0));
        self.apply(ui);
    }

    /// The width of the track; the whole slider is a knob wider.
    pub fn set_width(&self, ui: &mut Ui, width: f32) {
        self.width.set(width);
        self.apply(ui);
    }

    pub fn set_style(&self, ui: &mut Ui, style: SliderStyle) {
        self.style.set(style);
        self.apply(ui);
    }

    pub fn change_cursor(&self, ui: &mut Ui, cursor: Cursor) {
        let _ = self.root.set_cursor(ui, cursor);
    }

    /// Replaces the handler:
    ///
    /// ```
    /// # use yoru::{widgets::Slider};
    /// # fn demo(ui: &mut yoru::Ui) {
    /// let volume = Slider::new(240.0).build(ui);
    /// volume.set_on_change(|_, value| println!("volume: {value}"));
    /// # }
    /// ```
    pub fn set_on_change<F: FnMut(&mut Ui, f32) + 'static>(&self, mut f: F) {
        self.on_change.set(move |ui, &value| f(ui, value));
    }

    /// The user moves it.
    fn change(&self, ui: &mut Ui, value: f32) {
        self.set_value(ui, value);
        self.on_change.call(ui, &self.value.get());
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
        if event.state == ElementState::Pressed && to.clamp(0.0, 1.0) != value {
            self.change(ui, to);
        }
    }

    fn apply(&self, ui: &mut Ui) {
        let style = self.style.get();
        let (width, t) = (self.width.get(), self.value.get());
        let knob = style.knob_size;
        let height = knob.max(style.track_height);
        let at = Vec2::new(knob / 2.0, (height - style.track_height) / 2.0);

        if let Some(mut f) = self.root.get_mut(ui) {
            f.geometry.width = Size::Px(width + knob);
            f.geometry.height = Size::Px(height);
        }
        if let Some(mut f) = self.track.get_mut(ui) {
            f.style.color = style.track;
            f.style.radius = style.track_radius.into();
            f.geometry.width = Size::Px(width);
            f.geometry.height = Size::Px(style.track_height);
            f.geometry.offset = at;
        }
        if let Some(mut f) = self.fill.get_mut(ui) {
            f.style.color = style.fill;
            f.style.radius = style.track_radius.into();
            f.geometry.width = Size::Px(t * width);
            f.geometry.height = Size::Px(style.track_height);
            f.geometry.offset = at;
        }
        if let Some(mut k) = self.thumb.get_mut(ui) {
            k.style.color = style.knob;
            k.style.border = style.knob_border_width;
            k.style.border_color = style.knob_border_color;
            k.style.shape = if style.knob_radius.is_none() {
                Shape::Circle
            } else {
                Shape::Rect
            };
            k.style.radius = (style.knob_radius.unwrap_or(0) as f32).into();
            k.geometry.width = Size::Px(knob);
            k.geometry.height = Size::Px(knob);
            k.geometry.offset = Vec2::new(t * width, (height - knob) / 2.0);
        }
    }
}

/// A value from 0 to 1, set by clicking or dragging. The arrow keys, Home and End move
/// it too while it has the focus, from Tab or, with `.focus_on_click(true)`, a click.
///
/// The value goes from 0 to 1:
///
/// ```
/// # use yoru::{widgets::{Slider, Text}};
/// # fn demo(ui: &mut yoru::Ui) {
/// let label = Text::new("50%").build(ui);
/// Slider::new(240.0)
///     .value(0.5)
///     .on_change(move |ui, value| {
///         label.set_text(ui, &format!("{:.0}%", value * 100.0));
///     })
///     .build(ui);
/// # }
/// ```
pub struct Slider {
    width: f32,
    value: f32,
    style: SliderStyle,
    on_change: Option<Box<dyn FnMut(&mut Ui, f32)>>,
    placement: Placement,
}

impl Slider {
    /// `width` is of the track; the whole slider is a knob wider.
    pub fn new(width: f32) -> Self {
        Self {
            width,
            value: 0.0,
            placement: Placement::new(Some(Cursor::Click)),
            style: SliderStyle::default(),
            on_change: None,
        }
    }

    pub fn value(mut self, value: f32) -> Self {
        self.value = value.clamp(0.0, 1.0);
        self
    }

    placement_builders!();

    backdrop_builder!("the track", placement.backdrop);

    pub fn style(mut self, style: SliderStyle) -> Self {
        self.style = style;
        self
    }

    /// One widget driving another:
    ///
    /// ```
    /// # use yoru::{widgets::{ProgressBar, Slider}};
    /// # fn demo(ui: &mut yoru::Ui) {
    /// let bar = ProgressBar::new(240.0).build(ui);
    /// Slider::new(240.0)
    ///     .on_change(move |ui, value| bar.set(ui, value))
    ///     .build(ui);
    /// # }
    /// ```
    pub fn on_change<F: FnMut(&mut Ui, f32) + 'static>(mut self, f: F) -> Self {
        self.on_change = Some(Box::new(f));
        self
    }

    fn frame(&self) -> Frame {
        let knob = self.style.knob_size;
        let height = knob.max(self.style.track_height);
        self.placement.frame(
            Size::Px(self.width + knob),
            Size::Px(height),
            Color::TRANSPARENT,
        )
    }

    pub fn build(mut self, ui: &mut Ui) -> SliderHandle {
        // it is for the track, not for the room around it
        let backdrop = self.placement.backdrop.take();
        let root = ui.frame(self.frame());
        let keys = self.placement.takes_keys();
        let Slider {
            width,
            value,
            style,
            on_change,
            ..
        } = self;

        let (mut track, mut fill, mut thumb) = (root, root, root);
        root.add(ui, |ui| {
            track = ui.frame(glass(part(style.track), backdrop));
            fill = ui.frame(part(style.fill));
            thumb = ui.frame(part(style.knob));
        });

        let handle = SliderHandle {
            root: root,
            track: track,
            fill: fill,
            thumb: thumb,
            value: Rc::new(Cell::new(value)),
            width: Rc::new(Cell::new(width)),
            style: Rc::new(Cell::new(style)),
            on_change: Callback::default(),
        };
        if let Some(mut f) = on_change {
            handle.on_change.set(move |ui, &value| f(ui, value));
        }
        handle.apply(ui);

        let inner = handle.clone();
        if let Some(mut frame) = root.get_mut(ui) {
            frame.set_on_drag(move |ui, (_, geometry), drag| {
                let knob = inner.style.get().knob_size;
                let width = inner.width.get();
                let t = ((drag.cursor.x() - geometry.pos.x() - knob / 2.0) / width).clamp(0.0, 1.0);
                inner.change(ui, t);
            });
            if keys {
                let inner = handle.clone();
                frame.set_on_key(move |ui, _, event| inner.key(ui, event));
            }
        }
        handle
    }
}
