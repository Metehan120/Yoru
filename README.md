# Yoru

A small GPU-accelerated GUI framework in Rust, retained from the ground up with immediate-style capabilities. Built as a learning project.

## Features

- Retained element tree with parent/child nesting, and adding or removing elements at runtime
- Frames with rounded corners, borders, linear gradients, circles and triangles, drawn with SDF instancing
- `Fill`, `Px` and `Auto` (as big as the content) sizing
- Vertical, horizontal and grid layouts with gaps; grids wrap to fit by minimum cell width or use a fixed column count
- Text labels, optionally centered (shaped with glyphon, Turkish and CJK glyphs work)
- Images, batched through a texture atlas
- Scroll areas with clipping, draggable scrollbars, and skipping of anything off screen
- Keyboard input with click-to-focus (and Escape to unfocus), enough to build text fields
- Focus and blur callbacks, plus text measuring for placing carets
- Basic widgets for every element: `Text`, `Rect`, `Circle`, `Triangle`, `Image` and `Panel` (a frame that takes children)
- Widgets built from the same parts, each with a style struct (colors, radius, borders, sizes, fonts) and nothing hard-coded: `Button`, `Checkbox`, `Toggle`, `Slider`, `ProgressBar`, `Tabs`, `HoverArea`, a `VirtualList` that only builds the visible rows (rows can differ in height, and it follows the window size) and a `TextInput` with a blinking caret, editing at the caret, word jumps, click-to-place, drag and shift selection, copy/cut/paste, input method (IME) composition for CJK, alignment and sideways scrolling
- Visibility toggles on every element, layouts included
- Automatic layering: children draw above their parents
- Click, hover, leave, move (cursor position inside the element) and drag callbacks that can edit any other element by `NodeId`
- `on_draw` hooks for animations and per-frame updates, per-node `on_update` handlers that go away with their node, and `on_resize` for reacting to the window size
- Waking the UI from other threads
- Builder-style setup API; every builder returns the new `NodeId`, which callbacks use to edit it later
- Widgets return a handle with mutators (`set_text`, `set_style`, `set_on_click`...) that are safe to call from the widget's own click handler
- Redraws only when needed, and a frame where nothing changed is drawn from the last frame's layers without touching the tree
- Input only looks at what is on screen, so hover, click and scroll cost the same on a list of 50 or 50,000 elements
- Configurable present mode and frame latency (`WgpuConfig`), and window size, minimum size and resizable in the app builder

## Architecture

Yoru is built on **F.R.A.M.E.** architecture (named by me shush)

- **Framed**: every element has a frame, a box with size, offset, layer and clip, which is what gets laid out and hit-tested
- **Retained**: a tree of nodes with per-node dirty flags, so only what changed is laid out, and an idle frame is drawn from the last frame's cached layers (0.33 ms at 36k nodes in my profiling)
- **Adaptive**: `Fill`, `Px` and `Auto` sizing, grids that wrap to the width, `on_resize`, and lists that follow the window
- **Mutable**: widgets return handles with mutators (`set_text`, `set_style`, `set_on_click`...), so callbacks change a widget without knowing its parts
- **Elements**: everything is built from a small set of elements (frames, labels and layouts), and widgets are made of those

## Example

```rust
use yoru::{
    App,
    utils::{Color, Vec2},
    widgets::{Button, ButtonStyle, Text},
};

fn main() {
    let mut app = App::new().set_app_title("yoru".to_string());

    app.setup(|ui| {
        let status = Text::new("idle").at(Vec2::new(20.0, 20.0)).build(ui);

        let mut clicks = 0;
        Button::new("Click me", 200.0, 48.0)
            .at(Vec2::new(20.0, 60.0))
            .style(ButtonStyle {
                radius: 12,
                border_width: 2.0,
                border_color: Color::hex(0x5B3FE0),
                ..ButtonStyle::default()
            })
            .on_click(move |ui| {
                clicks += 1;
                Text::set_text(ui, status, &format!("clicked {clicks} times"));
            })
            .build(ui);
    });

    app.run().unwrap();
}
```

Widgets return a handle with mutators, so a callback can change a widget without knowing its inner parts:

```rust
let save = Button::new("Save", 120.0, 36.0).build(ui);

save.set_text(ui, "Saved");
save.set_style(ui, ButtonStyle { radius: 20, ..ButtonStyle::default() });
```

A grid that fits as many 150px cells as the width allows, and wraps on resize:

```rust
ui.grid(
    GridLayout::new(Size::Fill, Size::Auto).min_cell(150.0).gap(16.0),
    |ui| {
        for _ in 0..12 {
            ui.frame(Frame::new(Size::Px(150.0), Size::Px(200.0), Color::hex(0x7C5CFF)).radius(10));
        }
    },
);
```

## Running

```sh
cargo run --release --example anime
```

A sidebar, a wrapping grid of cards with hover and click, inside a scroll area.

```sh
cargo run --release --example todo
```

A todo app built from the widgets: text input, tabs, checkboxes and a virtual list.

Built on [winit](https://github.com/rust-windowing/winit), [wgpu](https://github.com/gfx-rs/wgpu) and [glyphon](https://github.com/grovesNL/glyphon). Developed on Linux (Wayland).

## Roadmap

- [x] Relative positioning and layout
- [x] Text
- [x] Images
- [x] Clipping and scrolling
- [x] Hover support
- [x] Borders
- [x] Keyboard input and focus
- [x] Scrollbars
- [x] Focus ring and caret
- [x] Grid layout
- [x] Gradients
- [x] Text input widget (caret, editing, scrolling)
- [x] Dirty flags and hit targets
- [x] Virtualized list
- [x] Text selection, clipboard and IME

## AI use

AI was used for learning, examples, math and review. The UI math and WGPU render path is AI-assisted. The widgets, dirty-state tracking, hit targets, virtual list and the renderer split are AI-assisted too.
