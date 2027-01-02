# yoru-core

The core of [Yoru](https://crates.io/crates/yoru), a GPU-accelerated, retained-mode GUI framework in Rust: the elements, layout, input, the renderer, `App` and `Ui`. It has **no ready-made widgets**.

**Most programs want [`yoru`](https://crates.io/crates/yoru) instead.** It re-exports everything here and adds the widgets: buttons, text inputs, menus, lists and more. Use `yoru-core` directly to build your own widgets, or a library of them, without the built-in ones. The types are the same in both, so a library made for `yoru-core` works in an app made with `yoru`.

```toml
[dependencies]
yoru-core = "0.2"
```

You need Rust 1.96 or newer.

## Four elements

A window is a tree of these, and so is every widget in `yoru`, which uses only what this crate makes public:

| Element | What it is |
|---|---|
| `Frame` | A box: color, shape, border, gradient, shadow, backdrop, image and handlers |
| `RawText` | Shaped text that can be selected, with handlers |
| `StackLayout` | Places its children in a row or a column |
| `GridLayout` | Places its children in a grid that wraps |

## A button from scratch

Adding an element returns a handle, which is its id with its kind (`FrameHandle`, `TextHandle`, ..), and any handler can use it to change the element later:

```rust,no_run
use yoru_core::{
    App,
    raw_elements::{frame::Frame, text::RawText},
    utils::{Color, Size, Vec2},
};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut app = App::new().set_app_title("Counter");

    app.setup(|ui| {
        let label = ui.text(
            RawText::new("0".into(), Size::Px(200.0), Size::Px(24.0), 18.0, Color::WHITE)
                .at(Vec2::new(20.0, 20.0)),
        );

        let mut count = 0;
        let mut button = Frame::new(Size::Px(160.0), Size::Px(40.0), Color::hex(0xFFB454))
            .at(Vec2::new(20.0, 60.0))
            .radius(8);
        button.set_on_hover(|_, (mut style, _)| style.color = Color::hex(0xFFC474));
        button.set_on_leave(|_, (mut style, _)| style.color = Color::hex(0xFFB454));
        button.set_on_click(move |ui, _| {
            count += 1;
            if let Some(mut text) = ui.text_mut(label) {
                text.text = count.to_string().into();
            }
        });
        ui.frame(button);
    });

    app.run()
}
```

The [Yoru website](https://yoru-gui.dev/) has the documentation. Its book has a chapter on [custom widgets](https://yoru-gui.dev/book/custom-widgets.html), and explains [how Yoru works inside](https://yoru-gui.dev/book/internals/overview.html).

## Features

| Feature | Default | What it adds |
|---|---|---|
| `icons` | yes | 170 [Lucide](https://lucide.dev) icons, drawn as text |
| `clipboard-image` | yes | Images on the clipboard |
| `thread-pool` | no | Image uploads on a thread of their own |
| `profile` | no | The CPU time of each part of a frame |
| `headless` | yes | [`Headless`](https://yoru-gui.dev/book/debugging.html): screenshots, input and the tree of a UI without a window |
| `tray` | no | An icon in the system tray, see `Ui::set_tray` |
| `accessibility` | no | A [screen reader tree](https://yoru-gui.dev/book/accessibility.html) you build yourself with `Ui::access` |

`testing` is for Yoru's own tests, and can change at any time.

## Platforms

Linux (Wayland and X11, with a Vulkan driver), Windows 11 and macOS. macOS compiles, but has not been run on a Mac yet.

## License

[MIT](https://github.com/metehan120/yoru/blob/main/LICENSE). The icons are from Lucide, under the [ISC and MIT licenses](https://github.com/metehan120/yoru/blob/main/core/assets/icons/LICENSE).
