//! Rotations, composed on the CPU, so a draw item only carries an index.

use crate::utils::{Bounds, Corners, Vec2};

/// Where a rotated node and everything under it end up on screen. Nodes keep their unrotated
/// positions, and this maps those to the window. Index 0 of a frame's list is the identity.
/// Composed on the CPU, so a draw item only carries an index.
#[repr(C)]
#[derive(Clone, Copy, PartialEq, bytemuck::Pod, bytemuck::Zeroable)]
pub struct Transform {
    /// Cosine and sine of the angle.
    pub rot: [f32; 2],
    pub shift: [f32; 2],
    /// The clip from outside the rotation, which is still upright on screen.
    pub clip: Bounds,
    /// A part of the screen that neither `clip` nor the rounded clip cuts, so pixels in it need no
    /// other test. The same as `clip` without a rounded one.
    pub whole: Bounds,
    /// The rounded clip: its middle on screen, and half its size.
    pub round: [f32; 4],
    pub radius: Corners,
    /// Cosine and sine of its own angle, as what is inside can be rotated further.
    pub round_rot: [f32; 2],
    /// The transform with the next rounded clip around this one, 0 for none.
    pub around: u32,
    pub padding: u32,
}

impl Transform {
    pub const IDENTITY: Self = Self {
        rot: [1.0, 0.0],
        shift: [0.0, 0.0],
        clip: Bounds::EVERYTHING,
        whole: Bounds::EVERYTHING,
        round: [0.0, 0.0, 1e9, 1e9],
        radius: Corners::ZERO,
        round_rot: [1.0, 0.0],
        around: 0,
        padding: 0,
    };

    /// This transform with a rotation around `center` applied first, clockwise on screen.
    pub fn rotated(&self, center: Vec2, degrees: f32) -> Self {
        let (sin, cos) = degrees.to_radians().sin_cos();
        let [c, s] = self.rot;
        let own = Self {
            rot: [cos, sin],
            ..Self::IDENTITY
        };
        Self {
            rot: [c * cos - s * sin, s * cos + c * sin],
            shift: self.apply(center - own.apply(center)).get(),
            ..*self
        }
    }

    /// Whether a point of the window is inside the rounded clip, like the shaders tell it.
    pub fn in_round(&self, point: Vec2) -> bool {
        let ([x, y, w, h], [cos, sin]) = (self.round, self.round_rot);
        let [dx, dy] = (point - Vec2::new(x, y)).get();
        let (dx, dy) = (cos * dx + sin * dy, cos * dy - sin * dx);
        let radius = match (dx > 0.0, dy > 0.0) {
            (false, false) => self.radius.top_left,
            (true, false) => self.radius.top_right,
            (true, true) => self.radius.bottom_right,
            (false, true) => self.radius.bottom_left,
        };
        let (cx, cy) = (dx.abs() - w + radius, dy.abs() - h + radius);
        cx.max(0.0).hypot(cy.max(0.0)) + cx.max(cy).min(0.0) <= radius
    }

    /// From the unrotated space to the window.
    pub fn apply(&self, point: Vec2) -> Vec2 {
        let ([c, s], [x, y]) = (self.rot, point.get());
        Vec2::new(c * x - s * y, s * x + c * y) + Vec2::from(self.shift)
    }

    /// From the window back to the unrotated space.
    pub fn invert(&self, point: Vec2) -> Vec2 {
        let [c, s] = self.rot;
        let [x, y] = (point - Vec2::from(self.shift)).get();
        Vec2::new(c * x + s * y, c * y - s * x)
    }

    /// The upright box around a rotated one.
    pub fn bounds(&self, rect: Bounds) -> Bounds {
        Bounds::around(rect.corners().map(|p| self.apply(p)))
    }

    /// `bounds` the other way: from the window back to the unrotated space.
    pub fn local_bounds(&self, rect: Bounds) -> Bounds {
        Bounds::around(rect.corners().map(|p| self.invert(p)))
    }
}
