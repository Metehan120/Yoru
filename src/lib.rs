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
    pub use winit::event::{ElementState, KeyEvent, MouseButton};
    pub use winit::keyboard::{Key, KeyCode, NamedKey, PhysicalKey};
}
mod gpu_config;
pub use gpu_config::*;

pub mod widgets;
pub use unicode_segmentation;
