//! A small GPU-accelerated, retained-mode GUI framework.
//!
//! An [`App`] runs windows. Each window is a tree of elements that stays until it is changed, edited
//! through [`Ui`] by [`NodeId`], and drawn only when something asks for a frame. [`widgets`] build
//! the usual controls out of the elements in [`raw_elements`].

mod app;
pub mod clipboard;
mod dnd;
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
/// Rows, columns and grids, added with `Ui::stack` and `Ui::grid`.
pub mod layout {
    pub use crate::raw_elements::layout::{Align, Axis, GridLayout, Justify, Padding, StackLayout};
}
/// What handlers receive.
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
/// The version of wgpu yoru draws with, for the textures `Image::set_gpu_texture` and `Canvas` use.
pub use wgpu;
/// The version of winit Yoru runs on, for `Ui::raw_window`.
pub use winit;
pub mod mutable;
