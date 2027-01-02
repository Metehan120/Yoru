# Events

## On elements

Elements take handlers for click, hover, leave, move, drag, wheel, pinch, touchpad, key, focus and blur. Many widgets offer them as builder methods.

Input goes to the topmost element under the cursor that wants it. It does **not** bubble up to parents.

## Window-wide input

These run for every event, whatever is focused or under the cursor:

```rust,ignore
// close the window with Escape
ui.on_keyboard_event(|ui, event| {
    let pressed = event.state == ElementState::Pressed;

    if pressed && event.logical_key == Key::Named(NamedKey::Escape) {
        ui.close();
    }
});

// print the files dropped on the window
ui.on_file_drop(|_, drop| {
    if let FileDrop::Drop(path) = drop {
        println!("dropped {}", path.display());
    }
});
```

There is also `on_mouse_event`, `on_window_focus`, and `on_close`, which keeps the window open by returning `false`. Each returns an id for `ui.remove_event`. The types are in `yoru::input`.

While a handler runs, `ui.shift()`, `ui.ctrl()`, `ui.shortcut()` and `ui.clicks()` describe what is held and how many clicks in a row this is.

## Shortcuts

`on_shortcut` runs for a key with its modifiers, whatever has the focus:

```rust,ignore
ui.on_shortcut(Shortcut::cmd('s'), |ui| save(ui));
ui.on_shortcut(Shortcut::cmd('z').shift(), |ui| redo(ui));
ui.on_shortcut(Shortcut::named(NamedKey::F5), |ui| refresh(ui));
```

`cmd` is Ctrl, or Command on macOS. A field to type in keeps the keys it edits with, such as Ctrl+Z and the arrows. Of two handlers for the same keys the newer runs, so a dialog can take one over and give it back with `remove_event`.

## One move per frame

While frames are being drawn, `on_move`, `on_drag`, `on_mouse` and `on_mouse_event` get one move per frame, however often the mouse reports. A drag has the whole way moved in `delta`. Where every point counts, as in a drawing app, turn it off:

```rust,ignore
ui.set_move_coalescing(false);
```

## The mouse cursor

Clickable widgets show a hand and text shows an I-beam. `.change_cursor(..)` sets what an element shows, and `ui.set_cursor(Cursor::Hidden)` sets it from code. There are resize, grab, wait, zoom and other cursors in `yoru::utils::Cursor`.

## The clipboard

```rust,ignore
yoru::clipboard::set("copied");

if let Some(text) = yoru::clipboard::get() {
    println!("{text}");
}
```

Images can be copied too, with `get_image` and `set_image`. They are behind the `clipboard-image` feature, which is on by default.
