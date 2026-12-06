# Yoru

A small GPU-accelerated GUI framework in Rust, retained from the ground up with immediate-style capabilities. Built as a learning project.

## Features

- Retained element tree with parent/child nesting, and adding or removing elements at runtime
- Frames with rounded corners, borders, linear gradients, circles and triangles, drawn with SDF instancing
- `Fill`, `Px` and `Auto` (as big as the content) sizing
- Vertical, horizontal and grid layouts with gaps; grids wrap to fit by minimum cell width or use a fixed column count
- Text labels (shaped with glyphon, Turkish and CJK glyphs work)
- Images, batched through a texture atlas
- Scroll areas with clipping, draggable scrollbars, and culling of anything off screen
- Keyboard input with click-to-focus (and Escape to unfocus), enough to build text fields
- Focus and blur callbacks, plus text measuring for placing carets
- Visibility toggles on every element, layouts included
- Automatic layering: children draw above their parents
- Click, hover, leave and drag callbacks that can edit any other element by `NodeId`
- `on_draw` hooks for animations and per-frame updates
- Waking the UI from other threads
- Builder-style setup API; every builder returns the new `NodeId`, which callbacks use to edit it later
- Redraws only when needed
- Configurable present mode and frame latency (`WgpuConfig`)

## Example

```rust
use std::sync::Arc;

use yoru::{
    app::App,
    elements::{frame::Frame, text::Label},
    utils::{Color, Size, Vec2},
};

const IDLE: Color = Color::hex(0x7C5CFF);
const HOVER: Color = Color::hex(0x9479FF);
const EDGE: Color = Color::hex(0x5B3FE0);
const EDGE_HOVER: Color = Color::hex(0xFFFFFF);

fn main() {
    let mut app = App::new();

    app.setup(|ui| {
        let status = ui.text_label(
            Label::new(
                "idle".to_string(),
                Size::Px(200.0),
                Size::Px(24.0),
                16.0,
                Color::rgb(255, 255, 255),
            )
            .at(Vec2::new(20.0, 20.0)),
        );

        let mut button = Frame::new(Size::Px(200.0), Size::Px(48.0), IDLE)
            .radius(12)
            .border(2.0, EDGE)
            .at(Vec2::new(20.0, 60.0));

        // the border changes with the fill
        button.set_on_hover(|_, (style, _)| {
            style.color = HOVER;
            style.border_color = EDGE_HOVER;
        });
        button.set_on_leave(|_, (style, _)| {
            style.color = IDLE;
            style.border_color = EDGE;
        });
        button.set_on_click(move |ui, _| {
            if let Some(label) = ui.text_mut(status) {
                label.text = Arc::new("clicked".to_string());
            }
        });

        ui.frame(button);
    });

    app.run().unwrap();
}
```

A grid that fits as many 150px cells as the width allows, and wraps on resize:

```rust
ui.grid(
    GridLayout::new(Size::Fill, Size::Auto).min_cell(150.0).gap(16.0),
    |ui| {
        for _ in 0..12 {
            ui.frame(Frame::new(Size::Px(150.0), Size::Px(200.0), IDLE).radius(10));
        }
    },
);
```

## Running

```sh
cargo run --release --example anime
```

A sidebar, a wrapping grid of cards with hover and click, inside a scroll area.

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
- [ ] A proper text input widget (selection, IME)

## AI use

AI was used for learning, examples, math and review. The UI math and WGPU render path is AI-assisted.
