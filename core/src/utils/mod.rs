//! Colors, geometry, shapes, easing and text types used across the API.

mod backdrop;
mod color;
mod ease;
mod fit;
mod geometry;
#[cfg(feature = "icons")]
mod icon;
mod shape;
mod text;
pub(crate) mod words;

pub use crate::renderer::colors::{ColorLayer, set_global_colors};
pub use backdrop::*;
pub use color::*;
pub use ease::*;
pub use fit::*;
pub use geometry::*;
#[cfg(feature = "icons")]
pub use icon::*;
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
    /// No cursor at all, for a video or a game.
    Hidden,
    /// A crosshair.
    Crosshair,
    /// Busy, but the app can still be used.
    Progress,
    /// Busy.
    Wait,
    /// A question mark.
    Help,
    /// The action is not possible here.
    NotAllowed,
    /// An open hand, for something that can be dragged.
    Grab,
    /// A closed hand, while it is dragged.
    Grabbing,
    /// Four arrows.
    Move,
    /// Something is copied when dropped here.
    Copy,
    /// A horizontal resize, as on a vertical divider.
    ResizeHorizontal,
    /// A vertical resize, as on a horizontal divider.
    ResizeVertical,
    /// A resize along the diagonal from the top left to the bottom right.
    ResizeNwse,
    /// A resize along the diagonal from the top right to the bottom left.
    ResizeNesw,
    /// A resize of a column.
    ResizeColumn,
    /// A resize of a row.
    ResizeRow,
    /// Scrolls in any direction.
    AllScroll,
    ZoomIn,
    ZoomOut,
}

impl Cursor {
    /// The icon to show, `None` for a hidden cursor.
    pub(crate) fn icon(self) -> Option<winit::cursor::CursorIcon> {
        use winit::cursor::CursorIcon as I;
        Some(match self {
            Cursor::Normal => I::Default,
            Cursor::Click => I::Pointer,
            Cursor::Select => I::Text,
            Cursor::Hidden => return None,
            Cursor::Crosshair => I::Crosshair,
            Cursor::Progress => I::Progress,
            Cursor::Wait => I::Wait,
            Cursor::Help => I::Help,
            Cursor::NotAllowed => I::NotAllowed,
            Cursor::Grab => I::Grab,
            Cursor::Grabbing => I::Grabbing,
            Cursor::Move => I::Move,
            Cursor::Copy => I::Copy,
            Cursor::ResizeHorizontal => I::EwResize,
            Cursor::ResizeVertical => I::NsResize,
            Cursor::ResizeNwse => I::NwseResize,
            Cursor::ResizeNesw => I::NeswResize,
            Cursor::ResizeColumn => I::ColResize,
            Cursor::ResizeRow => I::RowResize,
            Cursor::AllScroll => I::AllScroll,
            Cursor::ZoomIn => I::ZoomIn,
            Cursor::ZoomOut => I::ZoomOut,
        })
    }
}

#[cfg(test)]
mod test;
