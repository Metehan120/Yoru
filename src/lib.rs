//! A small GPU-accelerated, retained-mode GUI framework.
//!
//! Yoru is *retained mode*: you build the interface once, as a tree of elements (boxes, text, rows
//! and so on), and it stays on screen until you change it. You do not describe the whole screen
//! again every frame.
//!
//! - An [`App`] runs the windows.
//! - [`Ui`] is how you add, read and change a window's elements, each named by a [`NodeId`].
//! - [`widgets`] are ready-made controls like buttons and sliders, built out of the elements in
//!   [`raw_elements`].
//!
//! # A first program
//!
//! `App::setup` builds the first window once. `Button::new(..)` describes a button, and
//! `.build(ui)` adds it to the window. `on_click` takes a closure that runs when it is clicked, and
//! it gets `ui` again so it can change what is on screen:
//!
//! ```no_run
//! use yoru::{
//!     App,
//!     utils::Vec2,
//!     widgets::{Button, Text},
//! };
//!
//! fn main() -> Result<(), Box<dyn std::error::Error>> {
//!     let mut app = App::new().set_app_title("Counter");
//!
//!     app.setup(|ui| {
//!         let label = Text::new("0").at(Vec2::new(20.0, 20.0)).build(ui);
//!
//!         let mut count = 0;
//!         Button::new("Add one", 160.0, 40.0)
//!             .at(Vec2::new(20.0, 60.0))
//!             .on_click(move |ui| {
//!                 count += 1;
//!                 Text::set_text(ui, label, &count.to_string());
//!             })
//!             .build(ui);
//!     });
//!
//!     app.run()
//! }
//! ```
//!
//! Yoru only draws a new frame when something changed, for example a handler edited the window, a
//! timer or animation ran, or another thread used a [`Waker`]. A window with nothing happening
//! uses almost no CPU or GPU.
//!
//! # The tree
//!
//! `.build(ui)` gives back the [`NodeId`] of what it added. Keep it to change that element later
//! through `ui`. If the element has been removed, its id simply finds nothing:
//!
//! ```
//! # use yoru::{widgets::Text, utils::Color};
//! # fn demo(ui: &mut yoru::Ui) {
//! let title = Text::new("Hello").build(ui);
//! if let Some(mut text) = ui.text_mut(title) {
//!     text.style.color = Color::hex(0xFFB454);
//! }
//! ui.remove_element(title);
//! assert!(ui.text_mut(title).is_none());
//! # }
//! ```
//!
//! Elements are placed with [`layout`]: a row or column from `ui.stack`, a grid that wraps from
//! `ui.grid`, or a fixed position with `.at(..)`. Sizes are [`utils::Size`]: `Px` is a fixed number
//! of pixels, `Fill` takes the space that is left, and `Auto` is as big as the contents.
//!
//! ```
//! # use yoru::{layout::StackLayout, utils::Size, widgets::{Button, Text}};
//! # fn demo(ui: &mut yoru::Ui) {
//! ui.stack(StackLayout::vertical(Size::Fill, Size::Fill).gap(12.0).padding(16.0), |ui| {
//!     Text::new("Settings").build(ui);
//!     ui.stack(StackLayout::horizontal(Size::Fill, Size::Px(40.0)).gap(8.0), |ui| {
//!         Button::new("Save", 100.0, 40.0).build(ui);
//!         Button::new("Cancel", 100.0, 40.0).build(ui);
//!     });
//! });
//! # }
//! ```
//!
//! # State shared between handlers
//!
//! A handler is a closure that has to own what it uses, so it cannot borrow a local variable. When
//! several handlers need the same data, put it in an `Rc<RefCell<_>>`: `Rc` lets each have its own
//! handle, and `RefCell` lets them change the data. `App::setup_with` makes one and passes it in:
//!
//! ```no_run
//! use yoru::{App, widgets::{Button, Text}};
//!
//! let mut app = App::new();
//! app.setup_with(Vec::<String>::new(), |ui, items| {
//!     let shown = Text::new("0 items").build(ui);
//!     Button::new("Add", 120.0, 36.0)
//!         .on_click(move |ui| {
//!             let mut items = items.borrow_mut();
//!             items.push("milk".to_string());
//!             Text::set_text(ui, shown, &format!("{} items", items.len()));
//!         })
//!         .build(ui);
//! });
//! app.run().unwrap();
//! ```
//!
//! # Where to look next
//!
//! - [`Ui`] has the rest: timers and animations (`after`, `every`, `animate`), window-wide input
//!   (`on_keyboard_event`, `on_file_drop`), more windows (`open_window`), window controls
//!   (`set_fullscreen`, `set_cursor`) and GPU access (`gpu`).
//! - [`widgets`] are the ready-made controls, and [`raw_elements`] the parts they are made of.
//! - [`utils`] has colors, sizes, vectors, easing and cursors, and [`input`] the event types.
//! - [`DebugApp`] is an [`App`] with an overlay that shows each node's box and what input goes
//!   where (F12), and `Ui::debug_tree` and `Ui::debug_at` print the same as text. `App::new_any_thread`
//!   builds an app off the main thread, for tests.
//! - `examples/` runs from a hover test to a todo app with a quarter of a million elements.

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
