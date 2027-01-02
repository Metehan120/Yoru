use std::sync::Arc;

use resvg::{tiny_skia, usvg};
use yoru_core::raw_elements::frame::Pixels;

use crate::widgets::{common::after_layout, image::Image};
use crate::{
    FrameHandle, Ui,
    utils::{Color, Size, Vec2},
};

/// An SVG picture, turned into pixels at the scale factor of the window, and again when that
/// changes. Needs the `svg` feature. Text in it is not drawn, and one that cannot be read shows
/// nothing.
///
/// ```
/// # use yoru::{utils::Color, widgets::Svg};
/// # fn demo(ui: &mut yoru::Ui) {
/// let dot = br#"<svg viewBox="0 0 10 10"><circle cx="5" cy="5" r="5"/></svg>"#;
/// Svg::new(dot).size(20.0, 20.0).tint(Color::WHITE).build(ui);
/// # }
/// ```
pub struct Svg<'a> {
    data: &'a [u8],
    size: Option<Vec2>,
    tint: Option<Color>,
    at: Vec2,
    visible: bool,
}

impl<'a> Svg<'a> {
    pub fn new(data: &'a (impl AsRef<[u8]> + ?Sized)) -> Self {
        Self {
            data: data.as_ref(),
            size: None,
            tint: None,
            at: Vec2::ZERO,
            visible: true,
        }
    }

    /// The box it is drawn into, keeping its shape. Its own size unless set.
    pub fn size(mut self, width: f32, height: f32) -> Self {
        self.size = Some(Vec2::new(width, height));
        self
    }

    /// Paints all of it in one color, as for an icon.
    pub fn tint(mut self, tint: Color) -> Self {
        self.tint = Some(tint);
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

    pub fn build(self, ui: &mut Ui) -> FrameHandle {
        let tint = self.tint.map(|tint| ui.color(tint));
        let mut scale = ui.scale_factor();
        let (pixels, drawn, size) = render(self.data, self.size, scale, tint)
            .unwrap_or_else(|| (Vec::new(), (0, 0), self.size.unwrap_or(Vec2::ZERO)));
        let pixels = Arc::new(pixels);
        let mut own = Arc::downgrade(&pixels);
        let image = Image::new(pixels, drawn.0, drawn.1)
            .size(Size::Px(size.x()), Size::Px(size.y()))
            .at(self.at)
            .visible(self.visible);
        let frame = image.build(ui);
        // the scale of the window is not known in `setup`, and changes with the display
        let (data, asked) = (self.data.to_vec(), self.size);
        after_layout(ui, frame, move |ui| {
            if ui.scale_factor() == scale {
                return;
            }
            let replaced = ui.frame_mut(frame).is_none_or(|f| {
                !matches!(&f.texture, Some(t) if matches!(&t.pixels,
                    Pixels::Cpu(p) if std::ptr::eq(Arc::as_ptr(p), own.as_ptr())))
            });
            if replaced {
                return;
            }
            scale = ui.scale_factor();
            if let Some((pixels, drawn, _)) = render(&data, asked, scale, tint) {
                let pixels = Arc::new(pixels);
                own = Arc::downgrade(&pixels);
                Image::set_pixels(ui, frame, pixels, drawn.0, drawn.1);
            }
        });
        frame
    }
}

/// The pixels, how many there are across and down, and the logical size of the box.
pub(crate) fn render(
    data: &[u8],
    size: Option<Vec2>,
    scale: f32,
    tint: Option<Color>,
) -> Option<(Vec<u8>, (u32, u32), Vec2)> {
    let tree =
        usvg::Tree::from_data(data, &usvg::Options::default(), &usvg::Resolvers::default()).ok()?;
    let own = Vec2::new(tree.size().width(), tree.size().height());
    let size = size.unwrap_or(own);
    let zoom = (size.x() / own.x()).min(size.y() / own.y()) * scale;
    let width = (size.x() * scale).round().max(1.0) as u32;
    let height = (size.y() * scale).round().max(1.0) as u32;
    let mut pixels = tiny_skia::Pixmap::new(width, height)?;
    // in the middle of the box, where its shape leaves room
    let left = (width as f32 - own.x() * zoom) / 2.0;
    let top = (height as f32 - own.y() * zoom) / 2.0;
    let transform = tiny_skia::Transform::from_row(zoom, 0.0, 0.0, zoom, left, top);
    resvg::render(&tree, transform, &mut pixels.as_mut());

    let mut rgba = Vec::with_capacity(pixels.data().len());
    for pixel in pixels.pixels() {
        let pixel = pixel.demultiply();
        rgba.extend([pixel.red(), pixel.green(), pixel.blue(), pixel.alpha()]);
    }
    if let Some(tint) = tint {
        // `ui.color` gave a plain one, from 0 to 1
        let [r, g, b, a] = tint.get_color().map(|c| (c * 255.0).round() as u8);
        for pixel in rgba.chunks_exact_mut(4) {
            let alpha = (u16::from(pixel[3]) * u16::from(a) / 255) as u8;
            pixel.copy_from_slice(&[r, g, b, alpha]);
        }
    }
    Some((rgba, (width, height), size))
}
