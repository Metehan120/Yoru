# Dragging and dropping

## Dragging

```rust,ignore
Rect::new(Size::Px(40.0), Size::Px(40.0), Color::hex(0xFFB454))
    .on_drag(|_, drag| {
        if drag.phase == DragPhase::Move {
            println!("moved {:?}, {:?} in total", drag.delta, drag.total);
        }
    })
    .build(ui);
```

A drag starts on a press and keeps going to the same element, even when the pointer leaves it.

## Drag and drop

Give a drag something to carry with `ui.set_drag_data`, and make a frame or a text a target with `ui.on_drop`:

```rust,ignore
// 1. dragging the card carries its number
let mut card = Frame::new(Size::Px(80.0), Size::Px(40.0), Color::hex(0xFFB454));
card.set_on_drag(|ui, _, drag| {
    if drag.phase == DragPhase::Start {
        let _ = ui.set_drag_data(7_usize);
    }
});
ui.frame(card);

// 2. the bin reads the number when the card is let go on it
let _ = bin.on_drop(ui, |_, _, event| {
    if event.phase == DropPhase::Drop
        && let Some(number) = event.data::<usize>()
    {
        println!("dropped card {number}");
    }
});
```

The target hears `Enter`, `Over`, `Leave` and `Drop`. A node that follows the pointer while dragged needs `block_under(false)`, or to be inside the dragged one, so it does not hide the targets.

## Dragging to other apps

`ui.start_drag` drags text or files out of the window. Call it with the left button down, usually once the pointer has moved a little:

```rust,ignore
let mut file = Frame::new(Size::Px(80.0), Size::Px(40.0), Color::hex(0xFFB454));

file.set_on_drag(|ui, _, drag| {
    // a few pixels first, so that a click is not taken for a drag
    let moved = drag.total.abs().max_element() > 4.0;

    if drag.phase == DragPhase::Move && moved {
        let out = DragOut::files(["report.pdf"])
            .on_end(|_, dropped| println!("dropped: {dropped}"));
        let _ = ui.start_drag(out);
    }
});

ui.frame(file);
```

`DragOut::text` drags text, and `.icon(rgba, width, height)` puts a picture at the cursor. The desktop takes over the pointer, so the drag inside the window ends there, along with what it carried. The target is only offered a copy.

It works on Wayland, Windows and macOS. winit has no drag out for X11, where `on_end` hears `false` at once. Files dropped back on a window of the app arrive at `on_file_drop`.

Files dragged in from other apps come through `on_file_drop`, see [Events](input.md).

The `drag_and_drop` example does all of this: `cargo run --example drag_and_drop`.
