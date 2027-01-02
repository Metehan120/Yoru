//! The core of Yoru, a GPU-accelerated, retained-mode GUI framework: the elements, layout,
//! input, the renderer, [`App`] and [`Ui`]. It has **no ready-made widgets**.
//!
//! Most programs want the `yoru` crate instead. It re-exports everything here and adds
//! `yoru::widgets` (buttons, sliders, text inputs, menus and more), built only from what this crate
//! makes public. Depend on `yoru-core` directly to build your own widgets, or a library of them,
//! without the built-in ones. The types are the same in both, so the two work together.
//!
//! Yoru is *retained mode*: you build the interface once, as a tree of elements (boxes, text, rows
//! and so on), and it stays on screen until you change it. You do not describe the whole screen
//! again every frame.
//!
//! - An [`App`] runs the windows.
//! - [`Ui`] is how you add, read and change a window's elements, each named by a [`NodeId`].
//! - [`raw_elements`] are the four things a window is made of: [`Frame`](raw_elements::frame::Frame),
//!   [`RawText`](raw_elements::text::RawText), [`StackLayout`](layout::StackLayout) and
//!   [`GridLayout`](layout::GridLayout). Everything else, a button included, is made of these.
//!
//! # A first program
//!
//! `App::setup` builds the first window once. A `Frame` is a box and a `RawText` is shaped text;
//! `ui.frame(..)` and `ui.text(..)` add them and return a handle to each. A handler is a closure
//! that gets `ui` again, so a click can change what is on screen. This is a counter with no
//! widgets at all:
//!
//! ```no_run
//! use yoru_core::{
//!     App,
//!     raw_elements::{frame::Frame, text::RawText},
//!     utils::{Color, Size, Vec2},
//! };
//!
//! fn main() -> Result<(), Box<dyn std::error::Error>> {
//!     let mut app = App::new().set_app_title("Counter");
//!
//!     app.setup(|ui| {
//!         let white = Color::WHITE;
//!         let label = ui.text(
//!             RawText::new("0".into(), Size::Px(200.0), Size::Px(24.0), 18.0, white)
//!                 .at(Vec2::new(20.0, 20.0)),
//!         );
//!
//!         let mut count = 0;
//!         let mut button = Frame::new(Size::Px(160.0), Size::Px(40.0), Color::hex(0xFFB454))
//!             .at(Vec2::new(20.0, 60.0))
//!             .radius(8);
//!         button.set_on_click(move |ui, _| {
//!             count += 1;
//!             if let Some(mut text) = ui.text_mut(label) {
//!                 text.text = count.to_string().into();
//!             }
//!         });
//!         ui.frame(button);
//!     });
//!
//!     app.run()
//! }
//! ```
//!
//! Yoru only draws a new frame when something changed, for example a handler edited the window, a
//! timer or animation ran, or another thread used a [`Waker`] or sent a message with
//! [`Ui::on_message`]. A window with nothing happening
//! uses almost no CPU or GPU.
//!
//! # The tree
//!
//! `ui.frame(..)` gives back a [`FrameHandle`], the [`NodeId`] of what it added. Keep it to change
//! that element later through `ui`. If the element has been removed, its id simply finds nothing:
//!
//! ```
//! # use yoru_core::{raw_elements::frame::Frame, utils::{Color, Size}};
//! # fn demo(ui: &mut yoru_core::Ui) {
//! let card = ui.frame(Frame::new(Size::Px(100.0), Size::Px(60.0), Color::hex(0x181A20)));
//! if let Some(mut frame) = ui.frame_mut(card) {
//!     frame.style.color = Color::hex(0xFFB454);
//! }
//! ui.remove_element(card);
//! assert!(ui.frame_mut(card).is_none());
//! # }
//! ```
//!
//! `ui.child_of(id, |ui| ..)` adds what the closure makes as children of `id`. Elements are placed
//! with [`layout`]: a row or column from `ui.stack`, a grid that wraps from `ui.grid`, or a fixed
//! position with `.at(..)`. Sizes are [`utils::Size`]: `Px` is a fixed number of pixels, `Fill`
//! takes the space that is left, and `Auto` is as big as the contents.
//!
//! ```
//! # use yoru_core::{layout::StackLayout, raw_elements::frame::Frame, utils::{Color, Size}};
//! # fn demo(ui: &mut yoru_core::Ui) {
//! let tile = || Frame::new(Size::Px(80.0), Size::Px(40.0), Color::hex(0x181A20));
//! ui.stack(StackLayout::vertical(Size::Fill, Size::Fill).gap(12.0).padding(16.0), |ui| {
//!     ui.frame(tile());
//!     ui.stack(StackLayout::horizontal(Size::Fill, Size::Px(40.0)).gap(8.0), |ui| {
//!         ui.frame(tile());
//!         ui.frame(tile());
//!     });
//! });
//! # }
//! ```
//!
//! # State shared between handlers
//!
//! A handler is a closure that has to own what it uses, so it cannot borrow a local variable. When
//! several handlers need the same data, give it to the window: [`Ui::add_state`] keeps it and
//! returns a [`SharedState`](states::SharedState), a handle that derefs to a `RefCell`. Clone it
//! into each handler and `borrow_mut` it:
//!
//! ```no_run
//! use yoru_core::{App, raw_elements::frame::Frame, utils::{Color, Size}};
//!
//! let mut app = App::new();
//! app.setup(|ui| {
//!     let count = ui.add_state(0);
//!     let mut add = Frame::new(Size::Px(120.0), Size::Px(36.0), Color::hex(0xFFB454));
//!     add.set_on_click(move |_, _| *count.borrow_mut() += 1);
//!     ui.frame(add);
//! });
//! app.run().unwrap();
//! ```
//!
//! The window owns the state, so it is dropped with the window or with [`Ui::remove_state`]. The
//! handle has an `id` that is `Copy`, and [`Ui::state_mut`] gets the state back by it with a plain
//! `&mut`, checked by the borrow checker and not at runtime, once the handles are dropped. For
//! data that lives outside the window, `App::setup_with` makes an `Rc<RefCell<_>>` and passes it
//! in, and each handler clones it:
//!
//! ```no_run
//! use yoru_core::{App, raw_elements::frame::Frame, utils::{Color, Size}};
//!
//! let mut app = App::new();
//! app.setup_with(Vec::<String>::new(), |ui, items| {
//!     let mut add = Frame::new(Size::Px(120.0), Size::Px(36.0), Color::hex(0xFFB454));
//!     add.set_on_click(move |_, _| items.borrow_mut().push("milk".to_string()));
//!     ui.frame(add);
//! });
//! app.run().unwrap();
//! ```
//!
//! # Writing a widget
//!
//! A widget is a function or a builder that adds elements to a `Ui` and hands back the ids it
//! made, or a small handle that can change them. See [`raw_elements`] for an example. The widgets
//! in `yoru::widgets` are written exactly this way, with nothing the core does not also give you.
//! Two methods exist for them: [`Ui::at_root`] adds a popup that no parent clips or moves, and
//! [`Ui::area`] reads where a node ended up.
//!
//! # Where to look next
//!
//! - [`Ui`] has the rest: timers and animations (`after`, `every`, `animate`), window-wide input
//!   (`on_keyboard_event`, `on_file_drop`), more windows (`open_window`), window controls
//!   (`set_fullscreen`, `set_cursor`) and GPU access (`gpu`).
//! - [`utils`] has colors, sizes, vectors, easing and cursors, and [`input`] the event types.
//! - [`DebugApp`] is an [`App`] with an overlay that shows each node's box and what input goes
//!   where (F12), and `Ui::debug_tree` and `Ui::debug_at` print the same as text. `App::new_any_thread`
//!   builds an app off the main thread, for tests.
//! - The `yoru` crate's `examples/` run from a hover test to a todo app with a quarter of a million
//!   elements.
//!
//! # Platforms
//!
//! Linux (Wayland and X11, with a Vulkan driver), Windows 11 and macOS. macOS support is new, and has
//! not been run on a Mac yet.

#[cfg(any(feature = "accessibility", doc))]
pub mod access;
mod app;
pub mod clipboard;
mod dnd;
pub use app::*;
mod error;
mod gpu;
pub use error::UiError;
mod handles;
mod shared;
mod shortcut;
#[cfg(feature = "tray")]
mod tray;
pub use handles::*;
pub use shared::{Shared, Styled};
#[cfg(feature = "tray")]
pub use tray::Tray;
#[cfg(feature = "headless")]
mod headless;
#[cfg(feature = "headless")]
pub use headless::*;
pub mod raw_elements;
mod renderer;
/// Internals for the tests of `yoru`'s widgets. Not part of the API.
#[cfg(feature = "testing")]
#[doc(hidden)]
pub mod testing {
    pub use crate::{
        gpu::{Gpu, Transform},
        raw_elements::{Element, events::Interest},
        renderer::{render_tree::RenderTree, scene::Target},
    };

    /// A tree with an offscreen GPU, or `None` where there is none to test on.
    pub fn tree_with_gpu(width: u32, height: u32) -> Option<RenderTree> {
        let mut tree = RenderTree::new();
        tree.gpu = Some(Gpu::offscreen(width, height, 1.0).ok()?);
        tree.window.physical = [width, height];
        tree.apply_fonts();
        Some(tree)
    }
}
#[cfg(all(
    feature = "accessibility",
    any(target_os = "linux", windows, target_os = "macos")
))]
mod screen_reader;
mod ui;
mod window;
pub use raw_elements::node_id::NodeId;
pub use ui::*;
pub use window::{WindowId, WindowOptions};
/// Whether the system is light or dark, see `Ui::system_theme`.
pub use winit::window::Theme;
/// Over or under the other windows, see `WindowOptions::level`.
pub use winit::window::WindowLevel;
pub mod utils;
/// Rows, columns and grids, added with `Ui::stack` and `Ui::grid`.
pub mod layout {
    pub use crate::raw_elements::layout::{Align, Axis, GridLayout, Justify, Padding, StackLayout};
}
/// What `yoru` and `yoru-glass` share with the core. Not API: it can change at any time.
#[doc(hidden)]
pub mod __private {
    use crate::{
        Ui,
        utils::{self, Color, ColorId},
    };

    pub use crate::utils::words::{block_at, extend_words, word_at};

    pub const WIDGET_IDS: u32 = utils::WIDGET_IDS;
    pub const GLASS_IDS: u32 = utils::GLASS_IDS;
    pub const BUILTIN_IDS: u32 = utils::BUILTIN_IDS;

    pub const fn color(id: u32, fallback: Color) -> Color {
        Color::builtin(id, fallback)
    }

    pub const fn color_id(id: u32) -> ColorId {
        ColorId::builtin(id)
    }

    /// The number of a variable, `None` for a plain color.
    pub const fn color_number(color: Color) -> Option<u32> {
        color.id()
    }

    /// Enables smooth scrolling where the app has not said either way.
    pub fn default_smooth_scrolling(ui: &mut Ui) {
        ui.default_smooth_scrolling();
    }
}

/// What handlers receive.
pub mod input {
    pub use crate::dnd::DragOut;
    pub use crate::raw_elements::events::{
        Drag, DragPhase, DropEvent, DropPhase, FileDrop, MouseEvent, MouseKind, Pinch, Pointer,
        TextEvent, TouchpadEvent, TouchpadKind,
    };
    pub use crate::shortcut::Shortcut;
    pub use winit::event::{ElementState, KeyEvent, MouseButton, TouchPhase};
    pub use winit::keyboard::{Key, KeyCode, ModifiersState, NamedKey, PhysicalKey};
}
mod gpu_config;
pub use gpu_config::*;

#[doc(hidden, no_inline)]
pub use unicode_segmentation;
/// The version of wgpu yoru draws with, for the textures `Image::set_gpu_texture` and `Canvas` use.
#[doc(hidden, no_inline)]
pub use wgpu;
/// The version of winit Yoru runs on, for `Ui::raw_window`.
#[doc(hidden, no_inline)]
pub use winit;
pub mod mutable;
pub mod states;

/// Compiles the example in the README with the doc tests.
#[cfg(doctest)]
#[doc = include_str!("../README.md")]
struct Readme;
