# Getting started

Add Yoru to a new project:

```sh
cargo new hello-yoru
cd hello-yoru
```

```toml
# Cargo.toml
[dependencies]
yoru = { git = "https://github.com/metehan120/yoru" }
```

`yoru` has the widgets and re-exports the core, so this one line is all you need. If you only want the core (elements, layout, input and the renderer, with no ready-made widgets), depend on `yoru-core` instead and build your own, see [custom widgets](custom-widgets.md):

```toml
yoru-core = { git = "https://github.com/metehan120/yoru" }
```

## A first window

Put this in `src/main.rs` and run it with `cargo run --release`:

```rust,ignore
use yoru::{
    App,
    utils::Vec2,
    widgets::{Button, Text},
};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut app = App::new().set_app_title("Counter");

    app.setup(|ui| {
        let label = Text::new("0").at(Vec2::new(20.0, 20.0)).build(ui);

        let mut count = 0;
        Button::new("Add one", 160.0, 40.0)
            .at(Vec2::new(20.0, 60.0))
            .on_click(move |ui| {
                count += 1;
                Text::set_text(ui, label, &count.to_string());
            })
            .build(ui);
    });

    app.run()
}
```

## What happened

- `App::new()` makes the app, and `app.run()` opens the window and runs until it is closed. A missing display or GPU is an `Err` from `run`, not a panic.
- `app.setup` runs **once** and builds the first window. `ui` is how you add and change what is in it.
- `Text::new("0")` only describes a text. `.at(..)` puts it at a position, and `.build(ui)` adds it and returns its **id**, a `NodeId`. The code that runs later keeps the id.
- `Button::new(..)` is the same two steps. `.on_click(..)` takes a closure that runs on every click.
- The closure gets `ui` again. It uses the label's id to change the text, and Yoru draws a new frame because something changed.

> The closure passed to `setup` is not called again when `count` changes. Nothing is "re-rendered". The button's handler edits the label directly. That is the whole model.

## When is a frame drawn?

Only when something changed: a handler edited the window, a timer or animation ran, or another thread asked for it with a `Waker` or sent a message with `ui.on_message`. A window with nothing happening uses almost no CPU or GPU.

Next, [Widgets](widgets.md).
