use crate::UiError;
use crate::widgets::motion::Motion;
use std::{cell::Cell, rc::Rc};
use yoru_core::__private::color_number;

use crate::widgets::theme::{Widget, WidgetColor};
use crate::{
    FrameHandle, Ui,
    input::{ElementState, Key, NamedKey},
    utils::{Color, Cursor, Direction, Vec2},
    widgets::{
        TextInput, TextInputHandle, TextInputStyle,
        common::{Callback, Placement, part, set_part},
    },
};

/// The room around the buttons.
const INSET: f32 = 4.0;

/// Look of a `NumberInput`. One made from a `TextInputStyle` has buttons that fit it.
///
/// ```
/// # use yoru::{widgets::{NumberInput, NumberInputStyle}, utils::Color};
/// # fn demo(ui: &mut yoru::Ui) {
/// let style = NumberInputStyle {
///     arrow: Color::hex(0x7AA2F7),
///     button_width: 32.0,
///     ..NumberInputStyle::default()
/// };
/// NumberInput::new(120.0).style(style).build(ui);
/// # }
/// ```
#[derive(Clone, Copy)]
pub struct NumberInputStyle {
    pub field: TextInputStyle,
    pub arrow: Color,
    /// The width and height of an arrow that points up.
    pub arrow_size: Vec2,
    pub button: Color,
    /// A button under the pointer.
    pub button_hover: Color,
    /// 0 for no buttons. The arrow keys still work.
    pub button_width: f32,
    pub button_radius: u32,
}

impl Default for NumberInputStyle {
    fn default() -> Self {
        TextInputStyle::of(Widget::NumberInput).into()
    }
}

impl From<TextInputStyle> for NumberInputStyle {
    fn from(field: TextInputStyle) -> Self {
        let mut hover = field.background.lerp(field.text, 0.11);
        // the default follows the window, which only a color of its own can
        if color_number(field.background).is_some() {
            hover = WidgetColor::SurfaceHover.of(Widget::NumberInput, hover);
        }
        Self {
            field,
            arrow: field.placeholder,
            arrow_size: Vec2::new(8.0, 5.0),
            button: Color::TRANSPARENT,
            button_hover: hover,
            button_width: 24.0,
            button_radius: field.radius.saturating_sub(INSET as u32),
        }
    }
}

struct State {
    value: Cell<f64>,
    min: Cell<f64>,
    max: Cell<f64>,
    step: f64,
    decimals: usize,
    style: Cell<NumberInputStyle>,
    /// Up and down, each with the arrow in it.
    buttons: [(FrameHandle, FrameHandle); 2],
}

impl State {
    /// To the decimals that are shown, and inside the range.
    fn fit(&self, value: f64) -> f64 {
        let scale = 10f64.powi(self.decimals as i32);
        let rounded = (value * scale).round() / scale;
        // too large to have decimals, where the scale only loses digits
        let value = if rounded.is_finite() { rounded } else { value };
        value.max(self.min.get()).min(self.max.get())
    }

    fn text(&self) -> String {
        // without the sign of a negative zero
        format!("{:.*}", self.decimals, self.value.get() + 0.0)
    }
}

/// The decimals it takes to write multiples of `step`.
fn decimals_of(step: f64) -> usize {
    (0..6)
        .find(|&decimals| {
            let scaled = step * 10f64.powi(decimals);
            (scaled - scaled.round()).abs() < 1e-6
        })
        .unwrap_or(6) as usize
}

/// A number, also with a comma for the point.
fn parse(text: &str) -> Option<f64> {
    let value: f64 = text.trim().replace(',', ".").parse().ok()?;
    value.is_finite().then_some(value)
}

/// Reads and changes a built `NumberInput`.
#[derive(Clone)]
pub struct NumberInputHandle {
    pub root: FrameHandle,
    input: TextInputHandle,
    state: Rc<State>,
    on_change: Callback<f64>,
}

handle_methods!(NumberInputHandle);

impl NumberInputHandle {
    pub fn focus(&self, ui: &mut Ui) -> Result<(), UiError> {
        self.input.focus(ui)
    }

    pub fn value(&self) -> f64 {
        self.state.value.get()
    }

    /// Kept inside the range. Does not call `on_change`.
    pub fn set_value(&self, ui: &mut Ui, value: f64) {
        if value.is_finite() {
            self.state.value.set(self.state.fit(value));
        }
        self.input.set_text(ui, &self.state.text());
    }

    /// Moves the value inside the new range, without calling `on_change`.
    pub fn set_range(&self, ui: &mut Ui, min: f64, max: f64) {
        self.state.min.set(min);
        self.state.max.set(max);
        self.set_value(ui, self.value());
    }

    pub fn set_on_change<F: FnMut(&mut Ui, f64) + 'static>(&self, mut f: F) {
        self.on_change.set(move |ui, &value| f(ui, value));
    }

    pub fn set_style(&self, ui: &mut Ui, style: impl Into<NumberInputStyle>) {
        let style = style.into();
        self.state.style.set(style);
        self.input.set_style(ui, style.field);
        self.place_buttons(ui);
    }

    pub fn set_width(&self, ui: &mut Ui, width: f32) {
        self.input.set_width(ui, width);
        self.place_buttons(ui);
    }

    fn place_buttons(&self, ui: &mut Ui) {
        let style = self.state.style.get();
        let width = style.button_width;
        self.input.set_trailing(ui, width);
        let size = Vec2::new(width, (style.field.height / 2.0 - INSET).max(0.0));
        let x = self.input.width() - width - INSET;
        for (i, (button, arrow)) in self.state.buttons.into_iter().enumerate() {
            let at = Vec2::new(x, INSET + i as f32 * size.y());
            set_part(ui, button, at, size, style.button);
            if let Some(mut frame) = button.get_mut(ui) {
                frame.style.radius = style.button_radius.into();
                frame.visible = width > 0.0;
            }
            let at = (size - style.arrow_size) * 0.5;
            set_part(ui, arrow, at, style.arrow_size, style.arrow);
        }
    }

    /// The user gave it a value.
    fn change(&self, ui: &mut Ui, value: f64) {
        let value = self.state.fit(value);
        if self.state.value.replace(value) != value {
            self.on_change.call(ui, &value);
        }
    }

    /// Takes what is typed so far, unless it is not a number or out of the range, as it is halfway
    /// through many that are not. The text is left alone.
    fn typed(&self, ui: &mut Ui, text: &str) {
        let range = self.state.min.get()..=self.state.max.get();
        if let Some(value) = parse(text).filter(|value| range.contains(value)) {
            self.change(ui, value);
        }
    }

    /// Typing is over: what was typed is taken as far as it can be, and shown as a value is.
    pub(super) fn commit(&self, ui: &mut Ui) {
        if let Some(value) = parse(&self.input.text()) {
            self.change(ui, value);
        }
        self.input.set_text(ui, &self.state.text());
    }

    fn step(&self, ui: &mut Ui, up: bool) {
        self.commit(ui);
        let by = if up {
            self.state.step
        } else {
            -self.state.step
        };
        self.change(ui, self.value() + by);
        self.input.set_text(ui, &self.state.text());
    }
}

/// A field for a number, with buttons that step it up and down. The arrow keys do that too.
///
/// What is typed counts as soon as it is a number in the range. Enter or leaving the field moves
/// it into the range, and puts the last value back if it is no number.
///
/// ```
/// # use yoru::widgets::NumberInput;
/// # fn demo(ui: &mut yoru::Ui) {
/// let zoom = NumberInput::new(120.0)
///     .range(0.5, 4.0)
///     .step(0.25)
///     .value(1.0)
///     .on_change(|_, zoom| println!("{zoom}"))
///     .build(ui);
///
/// zoom.set_value(ui, 9.0);
/// assert_eq!(zoom.value(), 4.0);
/// # }
/// ```
pub struct NumberInput {
    motion: Motion,
    width: f32,
    value: f64,
    min: f64,
    max: f64,
    step: f64,
    decimals: Option<usize>,
    style: NumberInputStyle,
    placement: Placement,
    on_change: Callback<f64>,
}

impl NumberInput {
    /// Any whole number, unless told otherwise.
    pub fn new(width: f32) -> Self {
        Self {
            width,
            motion: Motion::default(),
            value: 0.0,
            min: f64::NEG_INFINITY,
            max: f64::INFINITY,
            step: 1.0,
            decimals: None,
            style: NumberInputStyle::default(),
            placement: Placement::new(Some(Cursor::Select)),
            on_change: Callback::default(),
        }
    }

    placement_builders!();
    animated_builder!(motion);

    backdrop_builder!("the field", placement.backdrop);

    pub fn value(mut self, value: f64) -> Self {
        self.value = value;
        self
    }

    /// The least and the most it can be.
    pub fn range(mut self, min: f64, max: f64) -> Self {
        (self.min, self.max) = (min, max);
        self
    }

    /// What the buttons and the arrow keys add or take away.
    pub fn step(mut self, step: f64) -> Self {
        self.step = step;
        self
    }

    /// How many decimals it has, which values are rounded to. As many as the step has unless set.
    pub fn decimals(mut self, decimals: usize) -> Self {
        self.decimals = Some(decimals);
        self
    }

    /// A `NumberInputStyle`, or a `TextInputStyle` to look like other fields.
    pub fn style(mut self, style: impl Into<NumberInputStyle>) -> Self {
        self.style = style.into();
        self
    }

    /// Called with each new value, also while typing.
    pub fn on_change<F: FnMut(&mut Ui, f64) + 'static>(self, mut f: F) -> Self {
        self.on_change.set(move |ui, &value| f(ui, value));
        self
    }

    pub fn build(self, ui: &mut Ui) -> NumberInputHandle {
        let motion = self.motion;
        let input = TextInput::new(self.width)
            .style(self.style.field)
            .placed(self.placement)
            .build(ui);
        let mut buttons = [None; 2];
        input.root.add(ui, |ui| {
            for (it, direction) in buttons.iter_mut().zip([Direction::Up, Direction::Down]) {
                let mut button = part(Color::TRANSPARENT);
                button.cursor = Some(Cursor::Click);
                let face = ui.frame(button);
                face.add(ui, |ui| {
                    *it = Some((face, ui.frame(part(Color::TRANSPARENT).triangle(direction))));
                });
            }
        });
        let buttons = buttons.map(|it| it.expect("child_of runs its closure"));
        let handle = NumberInputHandle {
            root: input.root,
            input: input.without_callbacks(),
            state: Rc::new(State {
                value: Cell::new(0.0),
                min: Cell::new(self.min),
                max: Cell::new(self.max),
                step: self.step,
                decimals: self.decimals.unwrap_or_else(|| decimals_of(self.step)),
                style: Cell::new(self.style),
                buttons,
            }),
            on_change: self.on_change,
        };
        handle.place_buttons(ui);
        handle.set_value(ui, self.value);

        let inner = handle.clone();
        input.set_on_change(move |ui, text| inner.typed(ui, text));
        let inner = handle.clone();
        input.set_on_submit(move |ui, _| inner.commit(ui));
        let inner = handle.clone();
        input.on_focus.set(move |ui, &focused| {
            if !focused {
                inner.commit(ui);
            }
        });
        let inner = handle.clone();
        input.on_key.set(move |ui, event| {
            if event.state != ElementState::Pressed {
                return;
            }
            match event.logical_key {
                Key::Named(NamedKey::ArrowUp) => inner.step(ui, true),
                Key::Named(NamedKey::ArrowDown) => inner.step(ui, false),
                _ => {}
            }
        });

        for (i, (button, _)) in buttons.into_iter().enumerate() {
            if let Some(mut button) = button.get_mut(ui) {
                let state = handle.state.clone();
                let id = buttons[i].0;
                button.set_on_hover(move |ui, _| {
                    motion.fade(ui, id, state.style.get().button_hover);
                });
                let state = handle.state.clone();
                button.set_on_leave(move |ui, _| motion.fade(ui, id, state.style.get().button));
                let inner = handle.clone();
                button.set_on_click(move |ui, _| {
                    // the press took the focus from the field
                    let _ = inner.focus(ui);
                    inner.step(ui, i == 0);
                });
            }
        }
        handle
    }
}
