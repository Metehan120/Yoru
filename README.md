# Yoru

A small GPU-accelerated GUI framework in Rust, retained from the ground up with immediate-style capabilities. Built as a learning project.

## Features

- Retained element tree with parent/child nesting
- Frames with rounded corners, drawn with SDF instancing
- `Fill` and fixed (`Px`) sizing, plus vertical and horizontal layouts with gaps
- Text labels (shaped with glyphon, Turkish and CJK glyphs work)
- Images, batched through a texture atlas
- Scroll areas with clipping
- Automatic layering: children draw above their parents
- Click callbacks that can edit any other element by `NodeId`
- `on_draw` hooks for animations and per-frame updates
- Waking the UI from other threads
- Builder-style setup API
- Redraws only when needed

## Example

```rust
use std::sync::Arc;

use yoru::{
    app::App,
    elements::{frame::Frame, text::Label},
    utils::{Color, Size, Vec2},
};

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

        let mut button = Frame::new(Size::Px(200.0), Size::Px(48.0), Color::hex(0x7C5CFF))
            .radius(12)
            .at(Vec2::new(20.0, 60.0));

        // the callback gets the UI (for other elements) and its own style/geometry
        button.set_on_click(move |ui, (style, _)| {
            style.color = Color::hex(0x1F7A5C);
            if let Some(label) = ui.text_mut(status) {
                label.text = Arc::new("clicked".to_string());
            }
        });

        ui.frame(button);
    });

    app.run().unwrap();
}
```

More in `examples/`: a sidebar with pages, and a scroll area.

## Running

```sh
cargo run --release --example scroll
```

Built on [winit](https://github.com/rust-windowing/winit), [wgpu](https://github.com/gfx-rs/wgpu) and [glyphon](https://github.com/grovesNL/glyphon). Developed on Linux (Wayland).

## Roadmap

- [x] Relative positioning and layout
- [x] Text
- [x] Images
- [x] Clipping and scrolling
- [ ] Hover and keyboard input
- [ ] Gradients
- [ ] Scrollbars
- [ ] Text input and focus

## AI use

AI was used for learning, examples and review.
