mod app;
pub mod clipboard;
pub use app::*;
pub mod elements;
mod gpu;
mod renderer;
mod ui;
pub use ui::*;
pub mod utils;
pub mod input {
    pub(crate) use winit::event::KeyEvent;
    pub use winit::event::MouseButton;
    pub use winit::keyboard::{Key, NamedKey};
}
mod gpu_config;
pub use gpu_config::*;

pub mod widgets;
