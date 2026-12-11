# Input

## On elements

Elements take handlers for click, hover, leave, move, drag, wheel, key, focus and blur. Many widgets offer them as builder methods.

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

## The wheel

A wheel handler returns whether it used the movement. If it returns `false`, the movement goes on to what scrolls behind it.

## Focus

Clicking focuses a text input, and anything marked `focus_on_click`. Everything else with a key handler is focused from code with `ui.focus(id)`. Escape unfocuses unless the element asks to stay focused. `ui.focused()` tells you who has it.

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
