use std::{cell::Cell, rc::Rc, time::Duration};

use crate::widgets::theme::{Widget, WidgetColor};
use crate::{
    FrameHandle, TaskId, Ui,
    raw_elements::frame::Frame,
    utils::{Color, Cursor, Ease, Shape, Size, Vec2},
    widgets::common::{Callback, Placement, part},
};

/// Colors and sizes of a `Toggle`. No radius makes the track and knob round.
#[derive(Clone, Copy)]
pub struct ToggleStyle {
    pub off: Color,
    pub on: Color,
    pub knob: Color,
    pub width: f32,
    pub height: f32,
    pub knob_size: f32,
    pub radius: Option<u32>,
    pub knob_radius: Option<u32>,
}

impl Default for ToggleStyle {
    fn default() -> Self {
        Self {
            off: WidgetColor::Track.of(Widget::Toggle, Color::hex(0x3A3D49)),
            on: Widget::Toggle.accent(),
            knob: WidgetColor::Knob.of(Widget::Toggle, Color::WHITE),
            width: 44.0,
            height: 24.0,
            knob_size: 18.0,
            radius: None,
            knob_radius: None,
        }
    }
}

/// Reads and changes a built `Toggle`.
#[derive(Clone)]
pub struct ToggleHandle {
    pub root: FrameHandle,
    knob: FrameHandle,
    on: Rc<Cell<bool>>,
    style: Rc<Cell<ToggleStyle>>,
    animated: Rc<Cell<Option<Duration>>>,
    running: Rc<Cell<Option<TaskId>>>,
    on_change: Callback<bool>,
}

handle_methods!(ToggleHandle);

impl ToggleHandle {
    pub fn is_on(&self) -> bool {
        self.on.get()
    }

    /// Does not call `on_change`.
    pub fn set_on(&self, ui: &mut Ui, on: bool) {
        self.on.set(on);
        match self.animated.get() {
            Some(duration) => self.slide(ui, duration),
            None => self.apply(ui),
        }
    }

    /// Slides the knob and fades the track on the next changes, or switches at once with `None`.
    pub fn set_animated(&self, duration: Option<Duration>) {
        self.animated.set(duration);
    }

    pub fn set_style(&self, ui: &mut Ui, style: ToggleStyle) {
        self.style.set(style);
        self.apply(ui);
    }

    pub fn change_cursor(&self, ui: &mut Ui, cursor: Cursor) {
        let _ = self.root.set_cursor(ui, cursor);
    }

    /// Replaces the handler:
    ///
    /// ```
    /// # use yoru::{widgets::Toggle};
    /// # fn demo(ui: &mut yoru::Ui) {
    /// let wifi = Toggle::new().build(ui);
    /// wifi.set_on_change(|_, on| println!("wifi: {on}"));
    /// # }
    /// ```
    pub fn set_on_change<F: FnMut(&mut Ui, bool) + 'static>(&self, mut f: F) {
        self.on_change.set(move |ui, &value| f(ui, value));
    }

    /// Moves from what is on screen to the current state over `duration`.
    fn slide(&self, ui: &mut Ui, duration: Duration) {
        let from_color = self.root.get_mut(ui).map(|f| f.style.color);
        let from_at = self.knob.get_mut(ui).map(|k| k.geometry.offset);
        self.apply(ui);
        let (Some(from_color), Some(from_at)) = (from_color, from_at) else {
            return;
        };
        let (root, knob) = (self.root, self.knob);
        let (to_color, to_at) = self.target();
        // `apply` already moved to the end, so start from where it was
        if let Some(mut f) = root.get_mut(ui) {
            f.style.color = from_color;
        }
        if let Some(mut k) = knob.get_mut(ui) {
            k.geometry.offset = from_at;
        }
        let task = knob.animate(ui, duration, Ease::Out, move |ui, _, t| {
            let color = ui.mix(from_color, to_color, t);
            if let Some(mut f) = root.get_mut(ui) {
                f.style.color = color;
            }
            if let Some(mut k) = knob.get_mut(ui) {
                k.geometry.offset = from_at.lerp(to_at, t);
            }
        });
        self.running.set(Some(task));
    }

    /// The track color and the knob offset of the current state.
    fn target(&self) -> (Color, Vec2) {
        let style = self.style.get();
        let inset = (style.height - style.knob_size) / 2.0;
        if self.on.get() {
            (
                style.on,
                Vec2::new(style.width - inset - style.knob_size, inset),
            )
        } else {
            (style.off, Vec2::new(inset, inset))
        }
    }

    fn apply(&self, ui: &mut Ui) {
        // or it would go on to what it was before
        if let Some(task) = self.running.take() {
            ui.cancel(task);
        }
        let style = self.style.get();
        let on = self.on.get();
        let inset = (style.height - style.knob_size) / 2.0;

        if let Some(mut f) = self.root.get_mut(ui) {
            f.style.color = if on { style.on } else { style.off };
            f.geometry.width = Size::Px(style.width);
            f.geometry.height = Size::Px(style.height);
            f.style.shape = pill(style.radius);
            f.style.radius = (style.radius.unwrap_or(0) as f32).into();
        }
        if let Some(mut k) = self.knob.get_mut(ui) {
            k.style.color = style.knob;
            k.geometry.width = Size::Px(style.knob_size);
            k.geometry.height = Size::Px(style.knob_size);
            k.style.shape = pill(style.knob_radius);
            k.style.radius = (style.knob_radius.unwrap_or(0) as f32).into();
            let x = if on {
                style.width - inset - style.knob_size
            } else {
                inset
            };
            k.geometry.offset = Vec2::new(x, inset);
        }
    }
}

/// An on/off switch.
///
/// ```
/// # use yoru::{widgets::Toggle};
/// # fn demo(ui: &mut yoru::Ui) {
/// let dark = Toggle::new()
///     .on(true)
///     .on_change(|_, on| println!("dark mode: {on}"))
///     .build(ui);
/// # }
/// ```
pub struct Toggle {
    on: bool,
    style: ToggleStyle,
    animated: Option<Duration>,
    on_change: Option<Box<dyn FnMut(&mut Ui, bool)>>,
    placement: Placement,
}

impl Toggle {
    pub fn new() -> Self {
        Self {
            on: false,
            placement: Placement::new(Some(Cursor::Click)),
            style: ToggleStyle::default(),
            animated: None,
            on_change: None,
        }
    }

    pub fn on(mut self, on: bool) -> Self {
        self.on = on;
        self
    }

    placement_builders!();

    backdrop_builder!("the track", placement.backdrop);

    pub fn style(mut self, style: ToggleStyle) -> Self {
        self.style = style;
        self
    }

    /// Slides the knob and fades the track over `duration` when the state changes. Off by default.
    ///
    /// ```
    /// # use yoru::widgets::Toggle;
    /// # fn demo(ui: &mut yoru::Ui) {
    /// use std::time::Duration;
    /// let dark = Toggle::new().animated(Duration::from_millis(150)).build(ui);
    /// # }
    /// ```
    pub fn animated(mut self, duration: Duration) -> Self {
        self.animated = Some(duration);
        self
    }

    /// ```
    /// # use yoru::{widgets::{Text, Toggle}};
    /// # fn demo(ui: &mut yoru::Ui) {
    /// let state = Text::new("off").build(ui);
    /// Toggle::new()
    ///     .on_change(move |ui, on| state.set_text(ui, if on { "on" } else { "off" }))
    ///     .build(ui);
    /// # }
    /// ```
    pub fn on_change<F: FnMut(&mut Ui, bool) + 'static>(mut self, f: F) -> Self {
        self.on_change = Some(Box::new(f));
        self
    }

    fn frame(&self) -> Frame {
        let paint = if self.on {
            self.style.on
        } else {
            self.style.off
        };
        let track = self.placement.frame(
            Size::Px(self.style.width),
            Size::Px(self.style.height),
            paint,
        );
        match self.style.radius {
            Some(radius) => track.radius(radius),
            None => track.circle(),
        }
    }

    pub fn build(self, ui: &mut Ui) -> ToggleHandle {
        let root = ui.frame(self.frame());
        let Toggle {
            on,
            style,
            animated,
            on_change,
            ..
        } = self;

        let mut knob = root;
        root.add(ui, |ui| {
            knob = ui.frame(part(style.knob));
        });

        let handle = ToggleHandle {
            root: root,
            knob: knob,
            on: Rc::new(Cell::new(on)),
            style: Rc::new(Cell::new(style)),
            animated: Rc::new(Cell::new(animated)),
            running: Rc::new(Cell::new(None)),
            on_change: Callback::default(),
        };
        if let Some(mut f) = on_change {
            handle.on_change.set(move |ui, &value| f(ui, value));
        }
        handle.apply(ui);

        let inner = handle.clone();
        if let Some(mut element) = root.get_mut(ui) {
            element.set_on_click(move |ui, _| {
                inner.set_on(ui, !inner.on.get());
                inner.on_change.call(ui, &inner.on.get());
            });
        }
        handle
    }
}

fn pill(radius: Option<u32>) -> Shape {
    if radius.is_none() {
        Shape::Circle
    } else {
        Shape::Rect
    }
}
