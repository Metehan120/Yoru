use std::{cell::Cell, rc::Rc};
use yoru::widgets::Widget;

use yoru::widgets::{TextInput, TextInputHandle};
use yoru_core::{
    NodeId, Ui,
    raw_elements::frame::Frame,
    utils::{Color, Size, Vec2},
};

use crate::{
    GlassButton, GlassStyle,
    wrapped::{field, unhook},
};

const HEIGHT: f32 = 40.0;
const GAP: f32 = 6.0;

type OnChange = Rc<Cell<Option<Box<dyn FnMut(&mut Ui, f64)>>>>;

/// Reads and changes a built `GlassNumberInput`.
#[derive(Clone)]
pub struct GlassNumberInputHandle {
    pub root: NodeId,
    input: TextInputHandle,
    value: Rc<Cell<f64>>,
    range: (f64, f64),
    on_change: OnChange,
}

impl GlassNumberInputHandle {
    pub fn value(&self) -> f64 {
        self.value.get()
    }

    /// Kept inside the range. It does not call `on_change`.
    pub fn set_value(&self, ui: &mut Ui, value: f64) {
        let value = value.max(self.range.0).min(self.range.1);
        self.value.set(value);
        self.input.set_text(ui, &value.to_string());
    }

    /// The user set it to `value`, which `write` puts in the field too.
    fn change(&self, ui: &mut Ui, value: f64, write: bool) {
        let value = value.max(self.range.0).min(self.range.1);
        if write {
            self.input.set_text(ui, &value.to_string());
        }
        if self.value.replace(value) != value
            && let Some(mut f) = self.on_change.take()
        {
            f(ui, value);
            self.on_change.set(Some(f));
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
    width: f32,
    value: f64,
    range: (f64, f64),
    step: f64,
    at: Vec2,
    on_change: Option<Box<dyn FnMut(&mut Ui, f64)>>,
}

impl GlassNumberInput {
    pub fn new(width: f32) -> Self {
        Self {
            width,
            value: 0.0,
            range: (f64::MIN, f64::MAX),
            step: 1.0,
            at: Vec2::ZERO,
            on_change: None,
        }
    }

    pub fn value(mut self, value: f64) -> Self {
        self.value = value;
        self
    }

    pub fn range(mut self, min: f64, max: f64) -> Self {
        self.range = (min, max);
        self
    }

    pub fn step(mut self, step: f64) -> Self {
        self.step = step;
        self
    }

    pub fn at(mut self, offset: impl Into<Vec2>) -> Self {
        self.at = offset.into();
        self
    }

    pub fn on_change(mut self, f: impl FnMut(&mut Ui, f64) + 'static) -> Self {
        self.on_change = Some(Box::new(f));
        self
    }

    pub fn build(self, ui: &mut Ui) -> GlassNumberInputHandle {
        let area =
            Frame::new(Size::Px(self.width), Size::Px(HEIGHT), Color::TRANSPARENT).at(self.at);
        let root = ui.frame(area);
        crate::colors::ringed(ui, root);
        let typed_width = (self.width - 2.0 * (HEIGHT + GAP)).max(0.0);
        let (mut input, mut buttons) = (None, Vec::new());
        ui.child_of(root, |ui| {
            let built = TextInput::new(typed_width)
                .style(field(Widget::NumberInput))
                .backdrop(GlassStyle::default().backdrop)
                .build(ui);
            input = Some(built);
            for (i, text) in ["−", "+"].into_iter().enumerate() {
                let x = typed_width + GAP + i as f32 * (HEIGHT + GAP);
                let button = GlassButton::new(text, HEIGHT, HEIGHT)
                    .at((x, 0.0))
                    .build(ui);
                // beside the field, not over it
                if let Some(mut frame) = ui.frame_mut(button.root) {
                    frame.geometry.layer = 0;
                }
                buttons.push(button);
            }
        });
        let input = input.expect("the field is built with its parent");

        let handle = GlassNumberInputHandle {
            root,
            input: input.clone(),
            value: Rc::default(),
            range: self.range,
            on_change: Rc::new(Cell::new(self.on_change)),
        };
        handle.set_value(ui, self.value);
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
        unhook(ui, handle.root, input, |_| {});
        handle
    }
}
