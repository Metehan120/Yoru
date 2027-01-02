use yoru_core::FrameHandle;
use yoru_core::{
    Ui,
    utils::{Backdrop, Color, Cursor, Size, Vec2},
};

use crate::GlassStyle;

/// A round magnifying glass that can be dragged around.
///
/// ```
/// # use yoru_glass::GlassLoupe;
/// # fn demo(ui: &mut yoru_core::Ui) {
/// GlassLoupe::new(130.0).zoom(2.0).build(ui);
/// # }
/// ```
pub struct GlassLoupe {
    size: f32,
    zoom: f32,
    at: Vec2,
    style: Option<GlassStyle>,
}

impl GlassLoupe {
    /// Gives a built loupe another look. The backdrop of `style` is taken, zoom and all.
    pub fn set_style(ui: &mut Ui, loupe: FrameHandle, style: GlassStyle) {
        style.restyle(ui, loupe);
    }

    /// `size` is across.
    pub fn new(size: f32) -> Self {
        Self {
            size,
            zoom: 1.6,
            at: Vec2::ZERO,
            style: None,
        }
    }

    /// How much it magnifies.
    pub fn zoom(mut self, zoom: f32) -> Self {
        self.zoom = zoom;
        self
    }

    /// The look of the glass, in place of the clear one. Its backdrop is taken too, so `zoom` is
    /// then of no use.
    pub fn style(mut self, style: GlassStyle) -> Self {
        self.style = Some(style);
        self
    }

    /// Where it is, from its parent's top left corner.
    pub fn at(mut self, offset: impl Into<Vec2>) -> Self {
        self.at = offset.into();
        self
    }

    /// Adds the loupe to `ui`. The handle is its frame.
    pub fn build(self, ui: &mut Ui) -> FrameHandle {
        let style = self.style.unwrap_or_else(|| GlassStyle {
            tint: Color::rgba(255, 255, 255, 10),
            sheen: 0.05,
            radius: (self.size / 2.0) as u32,
            // much more bend folds the picture back over itself far in from the rim
            backdrop: Backdrop::CLEAR.bend(0.3).zoom(self.zoom),
            ..GlassStyle::default()
        });
        let mut frame = style
            .frame(Size::Px(self.size), Size::Px(self.size))
            .at(self.at);
        // over the other glass, so it magnifies that too
        frame.geometry.layer = 10;
        frame.cursor = Some(Cursor::Grab);
        frame.set_on_drag(|_, (_, mut geometry), drag| {
            geometry.offset = geometry.offset + drag.delta;
        });
        ui.frame(frame)
    }
}
