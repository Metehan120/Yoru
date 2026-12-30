/// Shows what is behind a frame through it: blurred, bent at the edges like by thick glass, or
/// magnified.
///
/// Set it with `backdrop` on a frame or a widget made of one. The color of the frame goes over it,
/// so it has to be see-through.
///
/// Behind it is everything in **lower layers**. What is in the same layer, such as a sibling
/// without a `layer` of its own, is not seen.
///
/// Each layer with glass costs extra work for the area around it, so glass that is close together
/// is cheapest in one layer. One that is sharp, or blurred less than 4 pixels, also copies what is
/// there. None of it happens while there is no glass.
///
/// ```
/// # use yoru::{widgets::{Panel, Text}, utils::{Backdrop, Color, Size}};
/// # fn demo(ui: &mut yoru::Ui) {
/// Panel::new(Size::Px(320.0), Size::Px(64.0), Color::rgba(20, 20, 30, 90))
///     .radius(32)
///     .layer(5)
///     .backdrop(Backdrop::blur(16.0).bend(1.0))
///     .build(ui, |ui| {
///         Text::new("glass").build(ui);
///     });
/// # }
/// ```
#[derive(Clone, Copy, PartialEq, Debug)]
#[non_exhaustive]
pub struct Backdrop {
    /// How far things are smeared, in pixels. 0 is sharp.
    pub blur: f32,
    /// How much the edge bends what is behind it, from 0 to 1.
    pub bend: f32,
    /// How much larger it looks, around the middle. 1 is its own size.
    pub zoom: f32,
}

impl Backdrop {
    /// What is behind, as it is.
    pub const CLEAR: Self = Self {
        blur: 0.0,
        bend: 0.0,
        zoom: 1.0,
    };

    pub const fn blur(pixels: f32) -> Self {
        Self {
            blur: pixels,
            ..Self::CLEAR
        }
    }

    pub const fn bend(self, bend: f32) -> Self {
        Self { bend, ..self }
    }

    pub const fn zoom(self, zoom: f32) -> Self {
        Self { zoom, ..self }
    }
}
