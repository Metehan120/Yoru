use std::{cell::Cell, rc::Rc, sync::Arc};

use crate::widgets::theme::{Widget, WidgetColor};
use crate::{
    FrameHandle, Ui,
    raw_elements::frame::Frame,
    utils::{Color, Cursor, Size, Vec2},
    widgets::{
        Image, TextInput, TextInputHandle, TextInputStyle,
        common::{Callback, part},
    },
};

/// The square is drawn from this many pixels a side, and the bar from this many in a row. They are
/// images since gradients blend in linear light, and would show other colors than those picked.
const SQUARE: usize = 64;
const BAR: usize = 192;

/// Sizes and colors of a `ColorPicker`.
#[derive(Clone, Copy)]
pub struct ColorPickerStyle {
    /// The height of the square of saturation and brightness.
    pub square_height: f32,
    /// The height of the bar of hues.
    pub bar_height: f32,
    pub radius: u32,
    /// Between the square, the bar and the field.
    pub gap: f32,
    pub knob_size: f32,
    pub knob_border_width: f32,
    pub knob_border_color: Color,
    /// The field with the hex code. The preview next to it is as high.
    pub input: TextInputStyle,
}

impl Default for ColorPickerStyle {
    fn default() -> Self {
        Self {
            square_height: 160.0,
            bar_height: 14.0,
            radius: 8,
            gap: 12.0,
            knob_size: 18.0,
            knob_border_width: 3.0,
            knob_border_color: WidgetColor::Knob.of(Widget::ColorPicker, Color::WHITE),
            input: TextInputStyle::of(Widget::ColorPicker),
        }
    }
}

/// Hue, saturation and brightness, each from 0 to 1. The picker keeps these and not the color, as
/// a gray has no hue and black has no saturation to go back to.
#[derive(Clone, Copy, PartialEq, Debug)]
pub(crate) struct Hsv(pub f32, pub f32, pub f32);

impl Hsv {
    /// What `color` does not say is taken from `old`.
    pub fn from_color(color: Color, old: Self) -> Self {
        let [r, g, b, _] = color.get_color();
        let max = r.max(g).max(b);
        let range = max - r.min(g).min(b);
        if max == 0.0 {
            return Self(old.0, old.1, 0.0);
        }
        if range == 0.0 {
            return Self(old.0, 0.0, max);
        }
        let sixths = if max == r {
            (g - b) / range
        } else if max == g {
            (b - r) / range + 2.0
        } else {
            (r - g) / range + 4.0
        };
        Self((sixths / 6.0).rem_euclid(1.0), range / max, max)
    }

    pub fn bytes(self) -> [u8; 3] {
        let Self(hue, saturation, value) = self;
        // each channel is the same curve, a third of the way around from the next
        [5.0, 3.0, 1.0].map(|shift| {
            let at = (shift + hue * 6.0) % 6.0;
            let less = at.min(4.0 - at).clamp(0.0, 1.0);
            ((value - value * saturation * less) * 255.0).round() as u8
        })
    }

    pub fn color(self) -> Color {
        let [r, g, b] = self.bytes();
        Color::rgb(r, g, b)
    }

    fn code(self) -> String {
        let [r, g, b] = self.bytes();
        format!("#{r:02X}{g:02X}{b:02X}")
    }
}

/// Reads `#RRGGBB`, with or without the `#`.
fn parse(code: &str) -> Option<Color> {
    let code = code.trim();
    let digits = code.strip_prefix('#').unwrap_or(code);
    if digits.len() != 6 || !digits.bytes().all(|b| b.is_ascii_hexdigit()) {
        return None;
    }
    u32::from_str_radix(digits, 16).ok().map(Color::hex)
}

/// `width` by `height` pixels, each colored by where its middle is, from 0 to 1.
fn pixels(width: usize, height: usize, at: impl Fn(f32, f32) -> Hsv) -> Arc<Vec<u8>> {
    let share = |i: usize, of: usize| (i as f32 + 0.5) / of as f32;
    let mut rgba = Vec::with_capacity(width * height * 4);
    for y in 0..height {
        for x in 0..width {
            let [r, g, b] = at(share(x, width), share(y, height)).bytes();
            rgba.extend([r, g, b, 255]);
        }
    }
    Arc::new(rgba)
}

fn square(hue: f32) -> Arc<Vec<u8>> {
    pixels(SQUARE, SQUARE, |x, y| Hsv(hue, x, 1.0 - y))
}

/// Reads and changes a built `ColorPicker`.
#[derive(Clone)]
pub struct ColorPickerHandle {
    pub root: FrameHandle,
    square: FrameHandle,
    square_knob: FrameHandle,
    bar_knob: FrameHandle,
    preview: FrameHandle,
    input: TextInputHandle,
    width: f32,
    style: ColorPickerStyle,
    value: Rc<Cell<Hsv>>,
    on_change: Callback<Color>,
}

handle_methods!(ColorPickerHandle);

impl ColorPickerHandle {
    /// The color picked, which is opaque.
    pub fn value(&self) -> Color {
        self.value.get().color()
    }

    /// Ignores the alpha. Does not call `on_change`.
    pub fn set_value(&self, ui: &mut Ui, color: Color) {
        self.set(ui, Hsv::from_color(color, self.value.get()));
        self.write_code(ui);
    }

    /// Replaces the handler, see `ColorPicker::on_change`.
    pub fn set_on_change<F: FnMut(&mut Ui, Color) + 'static>(&self, mut f: F) {
        self.on_change.set(move |ui, &color| f(ui, color));
    }

    fn write_code(&self, ui: &mut Ui) {
        self.input.set_text(ui, &self.value.get().code());
    }

    /// Everything but the text of the field, which may be what is being typed in.
    fn set(&self, ui: &mut Ui, value: Hsv) {
        let old = self.value.replace(value);
        if old.0 != value.0 {
            let side = SQUARE as u32;
            Image::set_pixels(ui, self.square, square(value.0), side, side);
        }
        self.apply(ui);
    }

    /// The user changes it.
    fn change(&self, ui: &mut Ui, value: Hsv) {
        let old = self.value();
        self.set(ui, value);
        // the hue of a gray can move without changing the color
        if self.value() != old {
            self.on_change.call(ui, &self.value());
        }
    }

    /// Moves the knobs and colors them and the preview.
    fn apply(&self, ui: &mut Ui) {
        let value = self.value.get();
        let Hsv(hue, saturation, brightness) = value;
        let style = &self.style;
        let on_square = Vec2::new(
            saturation * self.width,
            (1.0 - brightness) * style.square_height,
        );
        let on_bar = Vec2::new(hue * self.width, style.bar_height / 2.0);
        for (knob, at, color) in [
            (self.square_knob, on_square, value.color()),
            (self.bar_knob, on_bar, Hsv(hue, 1.0, 1.0).color()),
        ] {
            if let Some(mut f) = knob.get_mut(ui) {
                f.geometry.offset = at - Vec2::splat(style.knob_size / 2.0);
                f.style.color = color;
            }
        }
        if let Some(mut f) = self.preview.get_mut(ui) {
            f.style.color = value.color();
        }
    }
}

/// A square to pick the saturation and brightness, a bar to pick the hue, and a field for the hex
/// code. The knobs stick out by half their size at the edges.
///
/// ```
/// # use yoru::{utils::Color, widgets::ColorPicker};
/// # fn demo(ui: &mut yoru::Ui) {
/// let brush = ColorPicker::new(240.0)
///     .value(Color::hex(0xFFB454))
///     .on_change(|_, color| println!("{:?}", color.get_color()))
///     .build(ui);
///
/// brush.set_value(ui, Color::hex(0x3E63DD));
/// assert_eq!(brush.value(), Color::hex(0x3E63DD));
/// # }
/// ```
pub struct ColorPicker {
    width: f32,
    value: Color,
    at: Vec2,
    visible: bool,
    style: ColorPickerStyle,
    on_change: Option<Box<dyn FnMut(&mut Ui, Color)>>,
}

impl ColorPicker {
    pub fn new(width: f32) -> Self {
        Self {
            width,
            value: Color::rgb(255, 0, 0),
            at: Vec2::ZERO,
            visible: true,
            style: ColorPickerStyle::default(),
            on_change: None,
        }
    }

    /// The color it starts with, red unless set. The alpha is ignored.
    pub fn value(mut self, color: Color) -> Self {
        self.value = color;
        self
    }

    pub fn at(mut self, offset: impl Into<Vec2>) -> Self {
        self.at = offset.into();
        self
    }

    pub fn visible(mut self, visible: bool) -> Self {
        self.visible = visible;
        self
    }

    pub fn style(mut self, style: ColorPickerStyle) -> Self {
        self.style = style;
        self
    }

    /// Called with the new color while the user drags, and when a whole hex code is typed.
    ///
    /// ```
    /// # use yoru::{utils::{Color, Size}, widgets::{ColorPicker, Rect}};
    /// # fn demo(ui: &mut yoru::Ui) {
    /// let page = Rect::new(Size::Px(100.0), Size::Px(100.0), Color::WHITE).build(ui);
    /// ColorPicker::new(240.0)
    ///     .on_change(move |ui, color| {
    ///         if let Some(mut frame) = ui.frame_mut(page) {
    ///             frame.style.color = color;
    ///         }
    ///     })
    ///     .build(ui);
    /// # }
    /// ```
    pub fn on_change<F: FnMut(&mut Ui, Color) + 'static>(mut self, f: F) -> Self {
        self.on_change = Some(Box::new(f));
        self
    }

    pub fn build(self, ui: &mut Ui) -> ColorPickerHandle {
        let (style, width) = (self.style, self.width);
        let value = Hsv::from_color(self.value, Hsv(0.0, 0.0, 0.0));
        let bar_y = style.square_height + style.gap;
        let row_y = bar_y + style.bar_height + style.gap;
        let row = style.input.height;

        let root = ui.frame(
            Frame::new(Size::Px(width), Size::Px(row_y + row), Color::TRANSPARENT)
                .at(self.at)
                .visible(self.visible),
        );

        let mut parts = None;
        root.add(ui, |ui| {
            let area = Image::new(square(value.0), SQUARE as u32, SQUARE as u32)
                .size(Size::Px(width), Size::Px(style.square_height))
                .radius(style.radius)
                .change_cursor(Cursor::Click)
                .build(ui);
            let bar = Image::new(pixels(BAR, 1, |x, _| Hsv(x, 1.0, 1.0)), BAR as u32, 1)
                .size(Size::Px(width), Size::Px(style.bar_height))
                .circle()
                .at((0.0, bar_y))
                .change_cursor(Cursor::Click)
                .build(ui);
            let preview = ui.frame(
                Frame::new(Size::Px(row), Size::Px(row), value.color())
                    .radius(style.input.radius)
                    .at((0.0, row_y)),
            );
            let field = TextInput::new((width - row - style.gap).max(0.0))
                .style(style.input)
                .at((row + style.gap, row_y));
            parts = Some((area, bar, preview, field.build(ui)));
        });

        let (area, bar, preview, input) = parts.expect("child_of runs its closure");

        let knob = |ui: &mut Ui, parent: FrameHandle| {
            let mut knob = part(value.color())
                .circle()
                .border(style.knob_border_width, style.knob_border_color)
                .shadow(Vec2::new(0.0, 1.0), 4.0, Color::rgba(0, 0, 0, 120));
            knob.geometry.width = Size::Px(style.knob_size);
            knob.geometry.height = Size::Px(style.knob_size);
            // images are drawn over the frames of their layer
            knob.geometry.layer = 1;
            let mut id = None;
            parent.add(ui, |ui| id = Some(ui.frame(knob)));
            id.expect("child_of runs its closure")
        };
        let handle = ColorPickerHandle {
            root: root,
            square: area,
            square_knob: knob(ui, area),
            bar_knob: knob(ui, bar),
            preview,
            input: input.without_callbacks(),
            width,
            style,
            value: Rc::new(Cell::new(value)),
            on_change: Callback::default(),
        };
        if let Some(mut f) = self.on_change {
            handle.on_change.set(move |ui, &color| f(ui, color));
        }
        handle.apply(ui);
        handle.write_code(ui);

        let inner = handle.clone();
        if let Some(mut frame) = area.get_mut(ui) {
            frame.set_on_drag(move |ui, (_, geometry), drag| {
                let at = drag.cursor - geometry.pos;
                let x = (at.x() / inner.width).clamp(0.0, 1.0);
                let y = (at.y() / inner.style.square_height).clamp(0.0, 1.0);
                inner.change(ui, Hsv(inner.value.get().0, x, 1.0 - y));
                inner.write_code(ui);
            });
        }
        let inner = handle.clone();
        if let Some(mut frame) = bar.get_mut(ui) {
            frame.set_on_drag(move |ui, (_, geometry), drag| {
                let hue = ((drag.cursor.x() - geometry.pos.x()) / inner.width).clamp(0.0, 1.0);
                let Hsv(_, saturation, brightness) = inner.value.get();
                inner.change(ui, Hsv(hue, saturation, brightness));
                inner.write_code(ui);
            });
        }
        let inner = handle.clone();
        input.set_on_change(move |ui, text| {
            if let Some(color) = parse(text) {
                inner.change(ui, Hsv::from_color(color, inner.value.get()));
            }
        });
        // tidies what was typed, and drops what is not a color
        let inner = handle.clone();
        input.set_on_submit(move |ui, _| inner.write_code(ui));
        handle
    }
}
