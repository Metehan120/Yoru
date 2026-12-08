/// One of the four sides.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Direction {
    Up,
    Right,
    Down,
    Left,
}

/// What a frame looks like. Only `Rect` uses the style's corner radius, and textures are only
/// cut to the shape of `Rect` and `Circle`. Clicking and hovering use the whole box.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub enum Shape {
    #[default]
    Rect,
    /// A rect rounded as far as it goes: a circle when square, a pill otherwise.
    Circle,
    Ellipse,
    Triangle(Direction),
    /// A regular polygon with this many sides and a corner at the top.
    Polygon(u32),
    /// `inner` is how far out the inner corners are, from 0 to 1.
    Star {
        points: u32,
        inner: f32,
    },
    /// Part of a ring, in degrees clockwise from the top. A `thickness` of half the size or more
    /// makes it a pie slice.
    Arc {
        start: f32,
        sweep: f32,
        thickness: f32,
    },
}
