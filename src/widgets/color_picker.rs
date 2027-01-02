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
    /// The height of the bar of hues, and of the one of alpha.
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
}

/// Reads `#RRGGBB`, with or without the `#`, and the alpha of `#RRGGBBAA`.
fn parse(code: &str) -> Option<(Color, Option<u8>)> {
    let code = code.trim();
    let digits = code.strip_prefix('#').unwrap_or(code);
    if !matches!(digits.len(), 6 | 8) || !digits.bytes().all(|b| b.is_ascii_hexdigit()) {
        return None;
    }
    let (color, alpha) = digits.split_at(6);
    let color = Color::hex(u32::from_str_radix(color, 16).ok()?);
    Some((color, u8::from_str_radix(alpha, 16).ok()))
}

fn alpha_byte(color: Color) -> u8 {
    (color.get_color()[3] * 255.0).round() as u8
}

/// The bar of alpha: `color` fading in over a checkerboard, in two rows of pixels that are not to
/// be smoothed, and how many there are across.
fn fade(color: [u8; 3], width: f32, height: f32) -> (Arc<Vec<u8>>, u32) {
    let (columns, cell) = (width.ceil().max(1.0) as usize, height / 2.0);
    let mut rgba = Vec::with_capacity(columns * 2 * 4);
    for y in 0..2 {
        for x in 0..columns {
            let share = (x as f32 + 0.5) / columns as f32;
            let odd = ((x as f32 / cell) as usize + y) % 2 == 1;
            let under = if odd { 190.0 } else { 255.0 };
            rgba.extend(color.map(|c| (under + (f32::from(c) - under) * share).round() as u8));
            rgba.push(255);
        }
    }
    (Arc::new(rgba), columns as u32)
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
    bar: FrameHandle,
    bar_knob: FrameHandle,
    /// The bar of alpha and its knob, if there is one.
    fade: Option<(FrameHandle, FrameHandle)>,
    alpha: Rc<Cell<u8>>,
    preview: FrameHandle,
    input: TextInputHandle,
    width: f32,
    style: Rc<Cell<ColorPickerStyle>>,
    value: Rc<Cell<Hsv>>,
    on_change: Callback<Color>,
}

handle_methods!(ColorPickerHandle);

impl ColorPickerHandle {
    pub fn set_style(&self, ui: &mut Ui, style: ColorPickerStyle) {
        self.style.set(style);
        let width = self.width;
        let bar_y = style.square_height + style.gap;
        let fade_y = bar_y + style.bar_height + style.gap;
        let row_y = match self.fade {
            Some(_) => fade_y + style.bar_height + style.gap,
            None => fade_y,
        };
        let row = style.input.height;
        if let Some(mut root) = self.root.get_mut(ui) {
            root.geometry.height = Size::Px(row_y + row);
        }
        if let Some(mut square) = self.square.get_mut(ui) {
            square.geometry.height = Size::Px(style.square_height);
            square.style.radius = yoru_core::utils::Corners::all(style.radius as f32);
        }
        // the bars are what the knobs are in
        let bar = self.bar;
        if let Some(mut bar) = bar.get_mut(ui) {
            bar.geometry.offset = Vec2::new(0.0, bar_y);
            bar.geometry.height = Size::Px(style.bar_height);
        }
        if let Some((fade_bar, _)) = self.fade {
            if let Some(mut frame) = fade_bar.get_mut(ui) {
                frame.geometry.offset = Vec2::new(0.0, fade_y);
                frame.geometry.height = Size::Px(style.bar_height);
            }
            let (pixels, columns) = fade(self.value.get().bytes(), width, style.bar_height);
            Image::set_pixels(ui, fade_bar, pixels, columns, 2);
        }
        if let Some(mut preview) = self.preview.get_mut(ui) {
            preview.geometry.offset = Vec2::new(0.0, row_y);
            preview.geometry.set_px(row, row);
            preview.style.radius = yoru_core::utils::Corners::all(style.input.radius as f32);
        }
        self.input.set_style(ui, style.input);
        self.input.set_width(ui, (width - row - style.gap).max(0.0));
        if let Some(mut field) = self.input.root.get_mut(ui) {
            field.geometry.offset = Vec2::new(row + style.gap, row_y);
        }
        let knobs = [
            Some(self.square_knob),
            Some(self.bar_knob),
            self.fade.map(|(_, knob)| knob),
        ];
        for knob in knobs.into_iter().flatten() {
            if let Some(mut knob) = knob.get_mut(ui) {
                knob.geometry.set_px(style.knob_size, style.knob_size);
                knob.style.border = style.knob_border_width;
                knob.style.border_color = style.knob_border_color;
            }
        }
        self.apply(ui);
    }

    /// The color picked, which is opaque unless there is a bar of alpha, see `ColorPicker::alpha`.
    pub fn value(&self) -> Color {
        self.value.get().color().alpha(self.alpha.get())
    }

    /// Ignores the alpha without a bar for it. Does not call `on_change`.
    pub fn set_value(&self, ui: &mut Ui, color: Color) {
        if self.fade.is_some() {
            self.alpha.set(alpha_byte(color));
        }
        self.set(ui, Hsv::from_color(color, self.value.get()));
        self.write_code(ui);
    }

    /// Replaces the handler, see `ColorPicker::on_change`.
    pub fn set_on_change<F: FnMut(&mut Ui, Color) + 'static>(&self, mut f: F) {
        self.on_change.set(move |ui, &color| f(ui, color));
    }

    fn write_code(&self, ui: &mut Ui) {
        let [r, g, b] = self.value.get().bytes();
        let mut code = format!("#{r:02X}{g:02X}{b:02X}");
        if self.fade.is_some() {
            code += &format!("{:02X}", self.alpha.get());
        }
        self.input.set_text(ui, &code);
    }

    /// Everything but the text of the field, which may be what is being typed in.
    fn set(&self, ui: &mut Ui, value: Hsv) {
        let old = self.value.replace(value);
        if old.0 != value.0 {
            let side = SQUARE as u32;
            Image::set_pixels(ui, self.square, square(value.0), side, side);
        }
        if let Some((bar, _)) = self.fade
            && old.bytes() != value.bytes()
        {
            let (pixels, columns) = fade(value.bytes(), self.width, self.style.get().bar_height);
            Image::set_pixels(ui, bar, pixels, columns, 2);
        }
        self.apply(ui);
    }

    /// The user changes it.
    fn change(&self, ui: &mut Ui, value: Hsv, alpha: u8) {
        let old = self.value();
        self.alpha.set(alpha);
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
        let style = self.style.get();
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
        if let Some((_, knob)) = self.fade
            && let Some(mut f) = knob.get_mut(ui)
        {
            let along = f32::from(self.alpha.get()) / 255.0 * self.width;
            let at = Vec2::new(along, style.bar_height / 2.0);
            f.geometry.offset = at - Vec2::splat(style.knob_size / 2.0);
            f.style.color = value.color();
        }
        if let Some(mut f) = self.preview.get_mut(ui) {
            f.style.color = value.color().alpha(self.alpha.get());
        }
    }
}

/// A square to pick the saturation and brightness, a bar to pick the hue, and a field for the hex
/// code. With `alpha` there is a bar for that too. The knobs stick out by half their size at the edges.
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
    alpha: bool,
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
            alpha: false,
            at: Vec2::ZERO,
            visible: true,
            style: ColorPickerStyle::default(),
            on_change: None,
        }
    }

    /// The color it starts with, red unless set. The alpha is ignored without a bar for it.
    pub fn value(mut self, color: Color) -> Self {
        self.value = color;
        self
    }

    /// Adds a bar to pick how see-through the color is, and takes `#RRGGBBAA` in the field.
    pub fn alpha(mut self, alpha: bool) -> Self {
        self.alpha = alpha;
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
        let alpha = if self.alpha {
            alpha_byte(self.value)
        } else {
            255
        };
        let fade_y = bar_y + style.bar_height + style.gap;
        let row_y = match self.alpha {
            true => fade_y + style.bar_height + style.gap,
            false => fade_y,
        };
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
            let faded = self.alpha.then(|| {
                let (pixels, columns) = fade(value.bytes(), width, style.bar_height);
                Image::new(pixels, columns, 2)
                    .pixelated(true)
                    .size(Size::Px(width), Size::Px(style.bar_height))
                    .circle()
                    .at((0.0, fade_y))
                    .change_cursor(Cursor::Click)
                    .build(ui)
            });
            let preview = ui.frame(
                Frame::new(Size::Px(row), Size::Px(row), value.color().alpha(alpha))
                    .radius(style.input.radius)
                    .at((0.0, row_y)),
            );
            let field = TextInput::new((width - row - style.gap).max(0.0))
                .style(style.input)
                .at((row + style.gap, row_y));
            parts = Some((area, bar, faded, preview, field.build(ui)));
        });

        let (area, bar, faded, preview, input) = parts.expect("child_of runs its closure");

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
            bar,
            bar_knob: knob(ui, bar),
            fade: faded.map(|faded| (faded, knob(ui, faded))),
            alpha: Rc::new(Cell::new(alpha)),
            preview,
            input: input.without_callbacks(),
            width,
            style: Rc::new(Cell::new(style)),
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
                let y = (at.y() / inner.style.get().square_height).clamp(0.0, 1.0);
                inner.change(ui, Hsv(inner.value.get().0, x, 1.0 - y), inner.alpha.get());
                inner.write_code(ui);
            });
        }
        let inner = handle.clone();
        if let Some(mut frame) = bar.get_mut(ui) {
            frame.set_on_drag(move |ui, (_, geometry), drag| {
                let hue = ((drag.cursor.x() - geometry.pos.x()) / inner.width).clamp(0.0, 1.0);
                let Hsv(_, saturation, brightness) = inner.value.get();
                inner.change(ui, Hsv(hue, saturation, brightness), inner.alpha.get());
                inner.write_code(ui);
            });
        }
        if let Some(faded) = faded
            && let Some(mut frame) = faded.get_mut(ui)
        {
            let inner = handle.clone();
            frame.set_on_drag(move |ui, (_, geometry), drag| {
                let along = ((drag.cursor.x() - geometry.pos.x()) / inner.width).clamp(0.0, 1.0);
                inner.change(ui, inner.value.get(), (along * 255.0).round() as u8);
                inner.write_code(ui);
            });
        }
        let inner = handle.clone();
        input.set_on_change(move |ui, text| {
            if let Some((color, alpha)) = parse(text) {
                // without a bar the field takes no alpha, and with one six digits keep it
                if alpha.is_some() && inner.fade.is_none() {
                    return;
                }
                let alpha = alpha.unwrap_or(inner.alpha.get());
                inner.change(ui, Hsv::from_color(color, inner.value.get()), alpha);
            }
        });
        // tidies what was typed, and drops what is not a color
        let inner = handle.clone();
        input.set_on_submit(move |ui, _| inner.write_code(ui));
        handle
    }
}
