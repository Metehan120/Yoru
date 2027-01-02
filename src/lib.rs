//! Yoru: a GPU-accelerated, cross-platform GUI framework. This crate is what most programs
//! depend on: it re-exports all of [`yoru-core`](https://crates.io/crates/yoru-core)
//! (the elements, layout, input, the renderer, `App` and `Ui`) and adds the ready-made
//! [`widgets`].
//!
//! Yoru is *retained mode*: you build the interface once, as a tree of elements, and change the
//! parts you care about from any callback, by id. You do not describe the whole screen again every
//! frame, and a window with nothing happening uses almost no CPU or GPU.
//!
//! # Three crates
//!
//! - **`yoru`** (this one) has the [`widgets`] and everything of the core at its root: `yoru::App`,
//!   `yoru::Ui`, `yoru::NodeId`, [`utils`], [`layout`], [`input`] and [`raw_elements`].
//! - **`yoru-core`** is the core alone, with no widgets. Depend on it to build your own widgets or a
//!   library of them. Its types are the ones re-exported here, so the two work together.
//! - **`yoru-glass`** adds widgets on glass: see-through, blurred and bent.
//!
//! The widgets use only the public API of the core, so a widget you write is the same kind of thing
//! as the built-in ones, see [`raw_elements`].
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
//!                 label.set_text(ui, &count.to_string());
//!             })
//!             .build(ui);
//!     });
//!
//!     app.run()
//! }
//! ```
//!
//! # Builders and handles
//!
//! A widget is made in two steps: `Widget::new(..)` describes it and `.build(ui)` adds it. What
//! `build` returns is a **handle** for a widget with moving parts (`set_value`, `set_text`,
//! `set_on_change`, ...). A plain one gives the handle of its element: [`TextHandle`] for `Text`, and
//! [`FrameHandle`] for `Panel`, `Image` and the shapes. Each is a [`NodeId`]
//! with its kind, which is `Copy` and finds nothing once its element is removed, so a handler can
//! keep it without keeping the element alive.
//!
//! ```
//! # use yoru::widgets::{Button, Slider, Text};
//! # fn demo(ui: &mut yoru::Ui) {
//! let volume = Slider::new(240.0).value(0.8).build(ui);
//! Button::new("Mute", 120.0, 36.0)
//!     .on_click(move |ui| volume.set_value(ui, 0.0))
//!     .build(ui);
//! # }
//! ```
//!
//! # Layout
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
//! several handlers need the same data, give it to the window: `Ui::add_state` keeps it and
//! returns a `SharedState`, a handle that derefs to a `RefCell`. Clone it into each handler and
//! `borrow_mut` it:
//!
//! ```no_run
//! use yoru::{App, widgets::{Button, Text}};
//!
//! let mut app = App::new();
//! app.setup(|ui| {
//!     let items = ui.add_state(Vec::<String>::new());
//!     let shown = Text::new("0 items").build(ui);
//!     Button::new("Add", 120.0, 36.0)
//!         .on_click(move |ui| {
//!             let mut items = items.borrow_mut();
//!             items.push("milk".to_string());
//!             shown.set_text(ui, &format!("{} items", items.len()));
//!         })
//!         .build(ui);
//! });
//! app.run().unwrap();
//! ```
//!
//! The window owns the state, so it is dropped with the window or with `Ui::remove_state`. The
//! handle has an `id` that is `Copy`, and `Ui::state_mut` gets the state back by it with a plain
//! `&mut`, checked by the borrow checker and not at runtime, once the handles are dropped. For
//! data that lives outside the window, `App::setup_with` makes an `Rc<RefCell<_>>` and passes it
//! in:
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
//!             shown.set_text(ui, &format!("{} items", items.len()));
//!         })
//!         .build(ui);
//! });
//! app.run().unwrap();
//! ```
//!
//! # Where to look next
//!
//! - [`widgets`] lists every widget and what it is for.
//! - [`Ui`] has timers and animations (`after`, `every`, `animate`), window-wide input, more
//!   windows (`open_window`), window controls and GPU access (`gpu`).
//! - [`raw_elements`] are the four elements everything is made of, for writing your own widget.
//! - [`utils`] has colors, sizes, vectors, easing and cursors, and [`input`] the event types.
//! - [`DebugApp`] is an [`App`] with an overlay that shows each node's box and what input goes
//!   where (F12).
//! - The repository's `examples/` run from a hover test to a todo app with a quarter of a million
//!   elements, and `cargo run --release --example panes` shows the layout widgets.
//!
//! # Platforms
//!
//! Linux (Wayland and X11, with a Vulkan driver), Windows 11 and macOS. macOS support is new, and has
//! not been run on a Mac yet.

pub use yoru_core::*;

/// Takes the place of the one of `yoru_core`, which the line above would hand on to apps.
///
/// ```compile_fail
/// yoru::__private::color_id(0);
/// ```
#[doc(hidden)]
pub mod __private {
    pub use crate::widgets::motion::Motion;
    pub use crate::widgets::progress_bar::run_across;
    use crate::widgets::{GlobalWidgetTheme, WidgetTheme};

    /// A theme for the widgets of `yoru`, unless the app chose one.
    pub fn set_default_theme(theme: WidgetTheme) {
        GlobalWidgetTheme::set_default(theme);
    }
}

pub mod widgets;
