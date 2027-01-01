# Input

## On elements

Elements take handlers for click, hover, leave, move, drag, wheel, pinch, touchpad, key, focus and blur. Many widgets offer them as builder methods.

Input goes to the topmost element under the cursor that wants it. It does **not** bubble up to parents.

## Dragging

```rust,ignore
Rect::new(Size::Px(40.0), Size::Px(40.0), Color::hex(0xFFB454))
    .on_drag(|_, drag| {
        if drag.phase == DragPhase::Move {
            println!("moved by {:?}, {:?} in total", drag.delta, drag.total);
        }
    })
    .build(ui);
```

A drag starts on a press and keeps going to the same element, even when the pointer leaves it.

## Drag and drop

Give a drag something to carry with `ui.set_drag_data`, and make a frame or a text a target with `ui.on_drop`:

```rust,ignore
let mut card = Frame::new(Size::Px(80.0), Size::Px(40.0), Color::hex(0xFFB454));
card.set_on_drag(|ui, _, drag| {
    if drag.phase == DragPhase::Start {
        let _ = ui.set_drag_data(7_usize);
    }
});
ui.frame(card);

ui.on_drop(bin, |_, _, event| {
    if event.phase == DropPhase::Drop
        && let Some(card) = event.data::<usize>()
    {
        println!("dropped {card}");
    }
});
```

The target hears `Enter`, `Over`, `Leave` and `Drop`. A node that follows the pointer while dragged needs `block_under(false)`, or to be inside the dragged one, so it does not hide the targets.

## Dragging to other apps

`ui.start_drag` drags text or files out of the window. Call it with the left button down, usually once the pointer has moved a little:

```rust,ignore
let mut file = Frame::new(Size::Px(80.0), Size::Px(40.0), Color::hex(0xFFB454));
file.set_on_drag(|ui, _, drag| {
    if drag.phase == DragPhase::Move && drag.total.abs().max_element() > 4.0 {
        let _ = ui.start_drag(DragOut::files(["report.pdf"]).on_end(|_, dropped| {
            println!("dropped: {dropped}");
        }));
    }
});
```

`DragOut::text` drags text, and `.icon(rgba, width, height)` puts a picture at the cursor. The desktop takes over the pointer, so the drag inside the window ends there, along with what it carried. The target is only offered a copy.

It works on Wayland, Windows and macOS. winit has no drag out for X11, where `on_end` hears `false` at once. Files dropped back on a window of the app arrive at `on_file_drop`.

Files dragged in from other apps come through `on_file_drop`, below.

## The wheel

A wheel handler returns whether it used the movement. If it returns `false`, the movement goes on to what scrolls behind it.

## The touchpad

Two fingers scroll in any direction. When they are lifted, the scrolling goes on and slows down, until it reaches the end or you scroll again, click, press a key or lay two fingers on the touchpad. macOS and Windows do this themselves, and on Wayland Yoru does it. X11 does not tell a touchpad from a wheel, so there it stops with the fingers. A wheel handler gets this movement too.

`on_pinch` gets a pinch. Multiply your zoom by `pinch.scale`:

```rust,ignore
let mut zoom = 1.0;
Panel::new(Size::Fill, Size::Fill, Color::hex(0x181A20))
    .on_pinch(move |_, _, pinch| {
        zoom *= pinch.scale;
        println!("{zoom} around {:?}", pinch.local);
        true
    })
    .build(ui, |_| {});
```

Like a wheel handler, it returns whether it used the pinch, and `false` passes it on to what is behind. Pinches work on macOS and Wayland. winit does not report them on Windows and X11.

`on_touchpad` gets everything the fingers do on macOS and Wayland, alongside the handlers above:

```rust,ignore
Rect::new(Size::Px(200.0), Size::Px(200.0), Color::hex(0xFFB454))
    .on_touchpad(|ui, id, event| {
        if let TouchpadKind::Rotate { degrees } = event.kind
            && let Some(mut frame) = ui.frame_mut(id)
        {
            frame.geometry.rotation += degrees;
        }
    })
    .build(ui);
```

| `event.kind` | | macOS | Wayland |
|---|---|---|---|
| `Scroll` | two fingers scrolling, without the glide | yes | yes |
| `Pinch` | what to multiply the zoom by | yes | yes |
| `Rotate` | degrees, clockwise | yes | yes |
| `Pan` | how far the middle of a pinch moved | no | yes |
| `Hold` | fingers resting | no | yes |
| `DoubleTap` | a double tap with two fingers | yes | no |

`event.phase` says whether the gesture started, moved, ended or was cancelled. The element it started on gets all of it.

## Focus

Clicking focuses a text input, and anything marked `focus_on_click`. Everything else with a key handler is focused from code with `ui.focus(id)`. Escape unfocuses unless the element asks to stay focused. `ui.focused()` tells you who has it. A [screen reader](accessibility.md) is told of the focus when the node is in the tree you built for it.

## Window-wide input

These run for every event, whatever is focused or under the cursor:

```rust,ignore
ui.on_keyboard_event(|ui, event| {
    if event.state == ElementState::Pressed && event.logical_key == Key::Named(NamedKey::Escape) {
        ui.close();
    }
});

ui.on_file_drop(|_, drop| {
    if let FileDrop::Drop(path) = drop {
        println!("dropped {}", path.display());
    }
});
```

There is also `on_mouse_event`, `on_window_focus`, and `on_close`, which keeps the window open by returning `false`. Each returns an id for `ui.remove_event`. The types are in `yoru::input`.

While a handler runs, `ui.shift()`, `ui.ctrl()`, `ui.shortcut()` and `ui.clicks()` describe what is held and how many clicks in a row this is.

## The mouse cursor

Clickable widgets show a hand and text shows an I-beam. `.change_cursor(..)` sets what an element shows, and `ui.set_cursor(Cursor::Hidden)` sets it from code. There are resize, grab, wait, zoom and other cursors in `yoru::utils::Cursor`.

## The clipboard

```rust,ignore
yoru::clipboard::set("copied");
let pasted = yoru::clipboard::get();
```

Images can be copied too, with `get_image` and `set_image`. They are behind the `clipboard-image` feature, which is on by default.
