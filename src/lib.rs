pub mod app;
pub mod elements;
mod gpu;
mod renderer;
pub mod ui;
pub mod utils;
pub mod input {
    pub(crate) use winit::event::KeyEvent;
    pub use winit::keyboard::{Key, NamedKey};
}
pub mod widgets;
