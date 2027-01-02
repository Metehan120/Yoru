use crate::GlassButtonHandle;
use std::{
    cell::{Cell, OnceCell},
    rc::Rc,
};
use yoru::__private::Motion;
use yoru::widgets::Widget;
use yoru_core::UiError;

use crate::common::{Callback, Place};
use yoru::widgets::{TextInput, TextInputHandle};
use yoru_core::{
    FrameHandle, NodeId, Ui,
    input::{ElementState, Key, NamedKey},
    raw_elements::frame::Frame,
    utils::Vec2,
    utils::{Color, Size},
};

use crate::{
    GlassButton, GlassStyle,
    wrapped::{field, field_glass, restyle_field, unhook},
};

const HEIGHT: f32 = 40.0;
const GAP: f32 = 6.0;

/// Reads and changes a built `GlassNumberInput`.
#[derive(Clone)]
pub struct GlassNumberInputHandle {
    /// The frame of the whole widget. It holds the field and the two buttons.
    pub root: FrameHandle,
    pub(crate) input: TextInputHandle,
    buttons: Rc<[GlassButtonHandle]>,
    value: Rc<Cell<f64>>,
    range: Rc<Cell<(f64, f64)>>,
    decimals: Option<usize>,
    on_change: Callback<f64>,
}

impl GlassNumberInputHandle {
    /// The number it has.
    pub fn value(&self) -> f64 {
        self.value.get()
    }

    /// Kept inside the range. It does not call `on_change`.
    pub fn set_value(&self, ui: &mut Ui, value: f64) {
        let value = self.fit(value);
        self.value.set(value);
        self.input.set_text(ui, &self.text(value));
    }

    /// Does not call `on_change`.
    pub fn set_range(&self, ui: &mut Ui, min: f64, max: f64) {
        self.range.set((min, max));
        self.set_value(ui, self.value());
    }

    /// Resizes it. The buttons keep their size.
    pub fn set_width(&self, ui: &mut Ui, width: f32) {
        if let Some(mut root) = self.root.get_mut(ui) {
            root.geometry.width = Size::Px(width);
        }
        let typed = (width - 2.0 * (HEIGHT + GAP)).max(0.0);
        self.input.set_width(ui, typed);
        // the two buttons come after the field
        let buttons: Vec<NodeId> = self.root.children(ui).iter().skip(1).copied().collect();
        for (i, button) in buttons.into_iter().enumerate() {
            if let Some(mut frame) = ui.frame_mut(button) {
                frame.geometry.offset = Vec2::new(typed + GAP + i as f32 * (HEIGHT + GAP), 0.0);
            }
        }
    }

    /// The look of the field and its buttons.
    pub fn set_style(&self, ui: &mut Ui, style: GlassStyle) {
        restyle_field(ui, Widget::NumberInput, &self.input, style);
        for button in self.buttons.iter() {
            button.set_style(ui, style);
        }
    }

    /// Gives the field the focus.
    pub fn focus(&self, ui: &mut Ui) -> Result<(), UiError> {
        self.input.focus(ui)
    }

    fn fit(&self, value: f64) -> f64 {
        let value = match self.decimals {
            Some(decimals) => {
                let scale = 10f64.powi(decimals as i32);
                let rounded = (value * scale).round() / scale;
                // too large to have decimals, where the scale only loses digits
                if rounded.is_finite() { rounded } else { value }
            }
            None => value,
        };
        let (min, max) = self.range.get();
        value.max(min).min(max)
    }

    fn text(&self, value: f64) -> String {
        match self.decimals {
            // without the sign of a negative zero
            Some(decimals) => format!("{:.*}", decimals, value + 0.0),
            None => value.to_string(),
        }
    }

    /// The user set it to `value`, which `write` puts in the field too.
    pub fn set_on_change(&self, f: impl FnMut(&mut Ui, f64) + 'static) {
        self.on_change.set(f);
    }

    fn change(&self, ui: &mut Ui, value: f64, write: bool) {
        let value = self.fit(value);
        if write {
            self.input.set_text(ui, &self.text(value));
        }
        if self.value.replace(value) != value {
            self.on_change.call(ui, value);
        }
    }
}

/// A glass field for a number, with buttons that step it.
///
/// ```
/// # use yoru_glass::GlassNumberInput;
/// # fn demo(ui: &mut yoru_core::Ui) {
/// GlassNumberInput::new(160.0).range(0.0, 10.0).value(3.0).build(ui);
/// # }
/// ```
pub struct GlassNumberInput {
    motion: Motion,
    width: f32,
    value: f64,
    range: (f64, f64),
    step: f64,
    decimals: Option<usize>,
    place: Place,
    style: Option<GlassStyle>,
    on_change: Option<Box<dyn FnMut(&mut Ui, f64)>>,
}

impl GlassNumberInput {
    animated_builder!();

    /// A field `width` wide with buttons to step it, starting at 0.
    pub fn new(width: f32) -> Self {
        Self {
            motion: Motion::default(),
            width,
            value: 0.0,
            range: (f64::MIN, f64::MAX),
            step: 1.0,
            decimals: None,
            place: Place::default(),
            style: None,
            on_change: None,
        }
    }

    style_builder!(
        /// The look of the field and its buttons.
    );

    /// The number it starts with.
    pub fn value(mut self, value: f64) -> Self {
        self.value = value;
        self
    }

    /// The smallest and largest numbers it takes.
    pub fn range(mut self, min: f64, max: f64) -> Self {
        self.range = (min, max);
        self
    }

    /// How many digits follow the point. All there are, unless this is set.
    pub fn decimals(mut self, decimals: usize) -> Self {
        self.decimals = Some(decimals);
        self
    }

    /// How much a button or an arrow key changes it.
    pub fn step(mut self, step: f64) -> Self {
        self.step = step;
        self
    }

    placement_builders!();

    /// Runs with the new number when the user changes it.
    pub fn on_change(mut self, f: impl FnMut(&mut Ui, f64) + 'static) -> Self {
        self.on_change = Some(Box::new(f));
        self
    }

    /// Adds the number input to `ui`.
    pub fn build(self, ui: &mut Ui) -> GlassNumberInputHandle {
        let area = Frame::new(Size::Px(self.width), Size::Px(HEIGHT), Color::TRANSPARENT);
        let root = ui.frame(area);
        crate::colors::ringed(ui, root.into());
        self.place.outer(ui, root);
        let typed_width = (self.width - 2.0 * (HEIGHT + GAP)).max(0.0);
        let (mut input, mut buttons) = (None, Vec::new());
        // the field is built before what its keys reach
        let steps: Rc<OnceCell<GlassNumberInputHandle>> = Rc::default();
        let look = self.style;
        let glass = look.unwrap_or_else(|| field_glass(Widget::NumberInput));
        root.add(ui, |ui| {
            let (stepper, raw, step) = (steps.clone(), self.place.on_key.clone(), self.step);
            let built = self
                .place
                .field(TextInput::new(typed_width))
                .style(field(Widget::NumberInput, &glass))
                .backdrop(glass.backdrop)
                .on_key(move |ui, id, event| {
                    if let Some(f) = &raw {
                        (f.borrow_mut())(ui, id, event);
                    }
                    let by = match event.logical_key {
                        Key::Named(NamedKey::ArrowUp) => step,
                        Key::Named(NamedKey::ArrowDown) => -step,
                        _ => return,
                    };
                    if event.state == ElementState::Pressed
                        && let Some(handle) = stepper.get()
                    {
                        handle.change(ui, handle.value() + by, true);
                    }
                })
                .build(ui);
            input = Some(built);
            for (i, text) in ["−", "+"].into_iter().enumerate() {
                let x = typed_width + GAP + i as f32 * (HEIGHT + GAP);
                let mut button = GlassButton::new(text, HEIGHT, HEIGHT)
                    .at((x, 0.0))
                    .motion(self.motion);
                if let Some(style) = look {
                    button = button.style(style);
                }
                let button = button.build(ui);
                // beside the field, not over it
                if let Some(mut frame) = button.root.get_mut(ui) {
                    frame.geometry.layer = 0;
                }
                buttons.push(button);
            }
        });
        let input = input.expect("the field is built with its parent");

        let handle = GlassNumberInputHandle {
            root: root,
            input: input.clone(),
            buttons: buttons.clone().into(),
            value: Rc::default(),
            range: Rc::new(Cell::new(self.range)),
            decimals: self.decimals,
            on_change: Callback::new(self.on_change),
        };
        handle.set_value(ui, self.value);
        let _ = steps.set(handle.clone());
        for (button, by) in buttons.iter().zip([-self.step, self.step]) {
            let handle = handle.clone();
            button.set_on_click(ui, move |ui| handle.change(ui, handle.value() + by, true));
        }
        // half a number, such as a lone minus, waits for the rest
        let typing = handle.clone();
        input.set_on_change(move |ui, text| {
            if let Ok(value) = text.trim().replace(',', ".").parse::<f64>()
                && value.is_finite()
            {
                typing.change(ui, value, false);
            }
        });
        // Enter puts what was taken in the field
        let done = handle.clone();
        input.set_on_submit(move |ui, _| done.change(ui, done.value(), true));
        // and so does leaving it
        let left = handle.clone();
        input.set_on_focus(move |ui, focused| {
            if !focused {
                left.change(ui, left.value(), true);
            }
        });
        unhook(ui, handle.root.id, input, |_| {});
        handle
    }
}

handle_methods!(GlassNumberInputHandle);
