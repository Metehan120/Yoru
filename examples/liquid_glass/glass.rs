//! A piece of glass: a frame with a `Backdrop`, on a slightly larger one whose gradient is the lit
//! edge.

use yoru::{
    FrameHandle, Ui,
    raw_elements::frame::{Frame, Shadow},
    utils::{Backdrop, Color, Corners, Size, Vec2},
};

#[derive(Clone, Copy)]
pub struct Shape {
    pub center: Vec2,
    pub half: Vec2,
    pub radius: f32,
}

impl Shape {
    /// A pill, or a circle if it is square.
    pub fn pill(center: Vec2, half: Vec2) -> Self {
        Self {
            center,
            half,
            radius: half.min_element(),
        }
    }

    pub fn contains(&self, point: Vec2) -> bool {
        let q = (point - self.center).abs() - self.half + Vec2::splat(self.radius);
        let q = q.max(Vec2::ZERO);
        q.x().hypot(q.y()) <= self.radius
    }
}

/// What a piece of glass is like.
#[derive(Clone, Copy)]
pub struct Optics {
    /// `None` is a flat patch.
    pub backdrop: Option<Backdrop>,
    /// How dark it is, and how white, from 0 to 1.
    pub shade: f32,
    pub white: f32,
    /// How much light the edge catches, from 0 to 1, and where it comes from in degrees.
    pub shine: f32,
    pub light: f32,
}

pub struct Glass {
    rim: FrameHandle,
    body: FrameHandle,
    /// The light on the surface.
    sheen: FrameHandle,
}

fn alpha(color: Color, alpha: f32) -> Color {
    let [r, g, b, _] = color.get_color().map(|v| (v * 255.0) as u8);
    Color::rgba(r, g, b, (alpha.clamp(0.0, 1.0) * 255.0) as u8)
}

impl Glass {
    /// All of it is in `layer`. What is written on the glass goes above.
    pub fn new(ui: &mut Ui, layer: u16) -> Self {
        let mut frame = |stops: [f32; 2]| {
            let mut frame = Frame::new(Size::Px(0.0), Size::Px(0.0), Color::TRANSPARENT)
                .gradient(Color::TRANSPARENT, 0.0)
                .gradient_stop(stops[0], Color::TRANSPARENT)
                .gradient_stop(stops[1], Color::TRANSPARENT)
                .block_under(false);
            frame.geometry.layer = layer;
            ui.frame(frame)
        };
        Self {
            rim: frame([0.22, 0.78]),
            body: frame([0.5, 0.5]),
            sheen: frame([0.28, 0.75]),
        }
    }

    pub fn hide(&self, ui: &mut Ui) {
        for id in [self.rim, self.body, self.sheen] {
            if let Some(mut frame) = ui.frame_mut(id) {
                frame.visible = false;
            }
        }
    }

    pub fn place(&self, ui: &mut Ui, shape: Shape, optics: Optics) {
        let put = |ui: &mut Ui, id: FrameHandle, grown: f32, [near, middle, far]: [Color; 3]| {
            let Some(mut frame) = ui.frame_mut(id) else {
                return;
            };
            let half = shape.half + Vec2::splat(grown);
            frame.visible = true;
            frame.geometry.offset = shape.center - half;
            frame.geometry.width = Size::Px(half.x() * 2.0);
            frame.geometry.height = Size::Px(half.y() * 2.0);
            frame.style.radius = Corners::all(shape.radius + grown);
            frame.style.color = near;
            if let Some(gradient) = &mut frame.style.gradient {
                (gradient.to, gradient.angle) = (far, optics.light);
            }
            for (_, color) in frame.stops.iter_mut().flat_map(|stops| stops.iter_mut()) {
                *color = middle;
            }
        };

        let shine = |strength: f32| alpha(Color::WHITE, strength * optics.shine);
        let rim = [shine(1.0), shine(0.2), shine(0.8)];
        put(ui, self.rim, 1.25, rim);
        if let Some(mut frame) = ui.frame_mut(self.rim) {
            frame.style.shadow = Some(Shadow {
                offset: Vec2::new(0.0, 10.0),
                blur: 22.0,
                color: alpha(Color::BLACK, 0.45 * optics.shine),
            });
        }
        let shade = alpha(Color::hex(0x0A0B12), optics.shade);
        put(ui, self.body, 0.0, [shade; 3]);
        if let Some(mut frame) = ui.frame_mut(self.body) {
            frame.backdrop = optics.backdrop.map(Box::new);
        }
        let lit = |strength: f32| alpha(Color::WHITE, optics.white + strength * optics.shine);
        put(ui, self.sheen, 0.0, [lit(0.13), lit(0.0), lit(0.08)]);
    }
}
