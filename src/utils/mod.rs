//! Colors, geometry, shapes, easing and text types used across the API.

mod color;
mod ease;
mod fit;
mod geometry;
mod shape;
mod text;

pub use color::*;
pub use ease::*;
pub use fit::*;
pub use geometry::*;
pub use shape::*;
pub use text::*;

/// The mouse cursor shown over an element.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Cursor {
    #[default]
    Normal,
    /// A hand.
    Click,
    /// An I-beam.
    Select,
}

impl Cursor {
    pub(crate) fn icon(self) -> winit::window::CursorIcon {
        use winit::window::CursorIcon;
        match self {
            Cursor::Normal => CursorIcon::Default,
            Cursor::Click => CursorIcon::Pointer,
            Cursor::Select => CursorIcon::Text,
        }
    }
}

#[cfg(test)]
mod test;
