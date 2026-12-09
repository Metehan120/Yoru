use std::{cell::Cell, rc::Rc};

use crate::{
    Ui,
    raw_elements::{NodeId, frame::Frame},
    utils::{Color, Cursor, Shape, Size, Vec2},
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
            off: Color::hex(0x3A3D49),
            on: Color::hex(0x7C5CFF),
            knob: Color::hex(0xFFFFFF),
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
    pub root: NodeId,
    knob: NodeId,
    on: Rc<Cell<bool>>,
    style: Rc<Cell<ToggleStyle>>,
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
        self.apply(ui);
    }

    pub fn set_style(&self, ui: &mut Ui, style: ToggleStyle) {
        self.style.set(style);
        self.apply(ui);
    }

    pub fn change_cursor(&self, ui: &mut Ui, cursor: Cursor) {
        ui.change_cursor(self.root, cursor);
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

    fn apply(&self, ui: &mut Ui) {
        let style = self.style.get();
        let on = self.on.get();
        let inset = (style.height - style.knob_size) / 2.0;

        if let Some(mut f) = ui.frame_mut(self.root) {
            f.style.color = if on { style.on } else { style.off };
            f.geometry.width = Size::Px(style.width);
            f.geometry.height = Size::Px(style.height);
            f.style.shape = pill(style.radius);
            f.style.radius = (style.radius.unwrap_or(0) as f32).into();
        }
        if let Some(mut k) = ui.frame_mut(self.knob) {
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
    on_change: Option<Box<dyn FnMut(&mut Ui, bool)>>,
    placement: Placement,
}

impl Toggle {
    pub fn new() -> Self {
        Self {
            on: false,
            placement: Placement::new(Some(Cursor::Click)),
            style: ToggleStyle::default(),
            on_change: None,
        }
    }

    pub fn on(mut self, on: bool) -> Self {
        self.on = on;
        self
    }

    placement_builders!();

    pub fn style(mut self, style: ToggleStyle) -> Self {
        self.style = style;
        self
    }

    /// ```
    /// # use yoru::{widgets::{Text, Toggle}};
    /// # fn demo(ui: &mut yoru::Ui) {
    /// let state = Text::new("off").build(ui);
    /// Toggle::new()
    ///     .on_change(move |ui, on| Text::set_text(ui, state, if on { "on" } else { "off" }))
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
            on_change,
            ..
        } = self;

        let mut knob = root;
        ui.child_of(root, |ui| {
            knob = ui.frame(part(style.knob));
        });

        let handle = ToggleHandle {
            root,
            knob,
            on: Rc::new(Cell::new(on)),
            style: Rc::new(Cell::new(style)),
            on_change: Callback::default(),
        };
        if let Some(mut f) = on_change {
            handle.on_change.set(move |ui, &value| f(ui, value));
        }
        handle.apply(ui);

        let inner = handle.clone();
        if let Some(mut frame) = ui.frame_mut(root) {
            frame.set_on_click(move |ui, _| {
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
