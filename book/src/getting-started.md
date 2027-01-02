# Getting started

This chapter builds a small app in four steps. Each step is a whole `main.rs` you can run.

> **Used other Rust GUI toolkits?** The short version: `setup` runs once and builds a tree that stays. Adding an element returns a `Copy` handle. Handlers capture handles and change elements directly, and nothing is re-rendered. Skim to [step 4](#4-take-some-input), then read [Elements and handles](elements.md).

## Set up

```sh
cargo new hello-yoru
cd hello-yoru
```

```toml
# Cargo.toml
[dependencies]
yoru = "0.2"
```

`yoru` has the widgets and re-exports the core, so this one line is all you need. (To build your own widgets instead, depend on `yoru-core`, see [custom widgets](custom-widgets.md).)

## 1. Open a window

Put this in `src/main.rs` and run it with `cargo run --release`:

```rust,ignore
use yoru::{App, widgets::Text};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut app = App::new().set_app_title("Hello");

    app.setup(|ui| {
        Text::new("Hello, Yoru").build(ui);
    });

    app.run()
}
```

- `App::new()` makes the app, and `app.run()` opens the window and runs until it is closed. A missing display or GPU is an `Err` from `run`, not a panic.
- `app.setup` runs **once** and builds the first window. `ui` is how you add and change what is in it.
- `Text::new(..)` only describes a text. `.build(ui)` adds it to the window.

## 2. Make something happen

Add a button that counts:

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
                label.set_text(ui, &count.to_string());
            })
            .build(ui);
    });

    app.run()
}
```

- `.build(ui)` returns a **handle**: here a `TextHandle`, which is the id of the text. It is `Copy`, so the closure can take it.
- `.on_click(..)` runs on every click. It gets `ui` again, changes the text through the handle, and Yoru draws a new frame because something changed.
- `.at(..)` puts an element at a position.

> `setup` is not called again when `count` changes. Nothing is "re-rendered": the handler edits the label itself. That is the whole model, and everything else in Yoru builds on it.

## 3. Let Yoru place things

Positions by hand get old quickly. A **stack** places its children for you, in a column or a row:

```rust,ignore
use yoru::{
    App,
    layout::{Align, Justify, StackLayout},
    utils::Size,
    widgets::{Button, Text},
};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut app = App::new().set_app_title("Counter");

    app.setup(|ui| {
        // a column as big as the window, with everything in the middle
        let page = StackLayout::vertical(Size::Fill, Size::Fill)
            .gap(12.0)
            .align(Align::Center)
            .justify(Justify::Center);

        ui.stack(page, |ui| {
            let label = Text::new("0").build(ui);

            let mut count = 0;
            Button::new("Add one", 160.0, 40.0)
                .on_click(move |ui| {
                    count += 1;
                    label.set_text(ui, &count.to_string());
                })
                .build(ui);
        });
    });

    app.run()
}
```

- What is built inside the closure of `ui.stack` becomes a child of the stack, in order.
- `Size::Fill` takes all the room there is. Resize the window and the column follows.
- `align` places children across the column, here left to right, and `justify` along it, top to bottom.

Stacks inside stacks get you most interfaces. [Layout](layout.md) has the rest.

## 4. Take some input

Widgets report what the user did to their handlers. A text input gives the text when Enter is pressed:

```rust,ignore
use yoru::{
    App,
    layout::{Align, Justify, StackLayout},
    utils::Size,
    widgets::{Text, TextInput},
};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut app = App::new().set_app_title("Greeter");

    app.setup(|ui| {
        let page = StackLayout::vertical(Size::Fill, Size::Fill)
            .gap(12.0)
            .align(Align::Center)
            .justify(Justify::Center);

        ui.stack(page, |ui| {
            let greeting = Text::new("Who are you?").build(ui);

            TextInput::new(240.0)
                .placeholder("Your name, then Enter")
                .on_submit(move |ui, name| {
                    greeting.set_text(ui, &format!("Hello, {name}!"));
                })
                .build(ui);
        });
    });

    app.run()
}
```

The shape is the same as the counter: keep the handles you will change, and change them from a handler. Every widget works this way.

## When is a frame drawn?

Only when something changed: a handler edited the window, a timer or animation ran, or another thread asked for it with a `Waker` or sent a message with `ui.on_message`. A window with nothing happening uses almost no CPU or GPU.

## Where next

| To | Read |
|---|---|
| change, remove and add elements | [Elements and handles](elements.md) |
| arrange bigger interfaces | [Layout](layout.md) |
| react to the mouse and keyboard | [Handlers](handlers.md) |
| keep your own data, such as a todo list | [Application state](state.md) |
| see what is ready to use | [Widgets](widgets.md) |
