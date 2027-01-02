# Feedback

## Spinner

A turning ring, for work that takes an unknown time:

```rust,ignore
let spinner = Spinner::new(24.0).build(ui);

// hide it once the work is done
spinner.set_visible(ui, false);
```

`build` gives a `SpinnerHandle`, whose `set_style` changes the color, the thickness and the time of a turn.

Frames are drawn as long as it turns. When it or a parent is hidden it stops, and goes on once it is shown again. One that is only scrolled out of view keeps turning.

## Tooltip

A tooltip is attached to something that is already there:

```rust,ignore
let delete = Button::new("Delete", 100.0, 36.0).build(ui);

// shows after the mouse rests on the button
Tooltip::new("This cannot be undone")
    .side(Direction::Down)
    .delay(Duration::from_millis(300))
    .attach(ui, delete.root);
```

It shows after the pointer rests on the target, and goes away on a press, the wheel, or when the pointer leaves. If it does not fit on the asked side, it goes to the other. It uses the target's hover and leave handlers, so setting those on the target afterwards replaces it.

## Toast

Short messages at the edge of the window that go away by themselves. Build one for the window, and show as many messages as you need:

```rust,ignore
// build it once, and show messages with it
let toast = Toast::new().duration(Duration::from_secs(3)).build(ui);

toast.show(ui, "Saved");

// one with a red border
let error = ToastStyle {
    border_color: Color::hex(0xE5484D),
    ..ToastStyle::default()
};
toast.show_styled(ui, "Could not save", error);
```

They stack up at the bottom right unless you set `align` or `top(true)`. A click takes a message away early, `clear` takes all of them, and `show` returns the id of the message for `ui.remove_element`.
