# Popups

## Modal

A card over a dimmed backdrop that takes all the input, so nothing behind it can be reached while it is open. It is built hidden, and the closure adds the content of the card:

```rust,ignore
let confirm = Modal::new(Size::Px(320.0), Size::Px(120.0)).build(ui, |ui| {
    Text::new("Delete this file?").at((24.0, 24.0)).build(ui);
});

// the button closes the modal, so it is added once there is a handle to it
let closer = confirm.clone();
ui.child_of(confirm.card, |ui| {
    Button::new("Cancel", 100.0, 36.0)
        .at((24.0, 64.0))
        .on_click(move |ui| closer.close(ui))
        .build(ui);
});

confirm.open(ui);
```

A click on the backdrop and Escape close it, unless you turn that off with `close_on_backdrop(false)` or `close_on_escape(false)`. `open`, `close` and `toggle` do not call `on_close` twice. Menus and dropdowns opened from inside it appear above it. `remove` takes it out of the window for good.

## Popover

A box with any content that opens under a button, without a shade over the window:

```rust,ignore
// built once, and hidden until opened
let colors = Popover::new(Size::Px(272.0), Size::Px(270.0)).build(ui, |ui| {
    ColorPicker::new(240.0).at((16.0, 16.0)).build(ui);
});

let button = Button::new("Color", 120.0, 36.0).build(ui);
button.set_on_click(ui, move |ui| colors.open_below(ui, button.root));
```

It goes above the button when only that fits, and stays inside the window. A click outside or Escape closes it and calls `on_close`. The content is built once and keeps its state. For a list of actions, use a [`Menu`](pickers.md).
