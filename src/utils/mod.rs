mod color;
mod geometry;
mod text;

pub use color::*;
pub use geometry::*;
pub use text::*;

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Cursor {
    #[default]
    Normal,
    Click,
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
