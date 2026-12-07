mod app;
pub mod clipboard;
pub use app::*;
mod gpu;
pub mod raw_elements;
mod renderer;
mod ui;
mod window;
pub use raw_elements::node_id::NodeId;
pub use ui::*;
pub use window::{WindowId, WindowOptions};
pub mod utils;
pub mod layout {
    pub use crate::raw_elements::layout::{Align, Axis, GridLayout, Justify, Padding, StackLayout};
}
pub mod input {
    pub use crate::raw_elements::events::{
        Drag, DragPhase, FileDrop, MouseEvent, MouseKind, Pointer, TextEvent,
    };
    pub use winit::event::{ElementState, KeyEvent, MouseButton};
    pub use winit::keyboard::{Key, KeyCode, NamedKey, PhysicalKey};
}
mod gpu_config;
pub use gpu_config::*;

pub mod widgets;
pub use unicode_segmentation;
