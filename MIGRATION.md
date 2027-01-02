# Migrating from 0.1.2 to 0.2

Set the version to `0.2.0`, then build: everything in the first part is a compile error or a warning. The second part compiles as before but behaves differently.

## What no longer builds

### Adding an element gives a handle, not a `NodeId`

`ui.frame`, `ui.text`, `ui.stack`, `ui.grid` and the widgets that returned a `NodeId` (`Text`, `Panel`, `Image`, `Canvas` and the shapes) return `FrameHandle`, `TextHandle`, `StackHandle` or `GridHandle`.

Passing a handle to `Ui` or to a widget works as before. Only where you write the type, or keep different kinds together, do you need a change:

```rust,ignore
// 0.1.2
struct App { list: NodeId }
let all: Vec<NodeId> = vec![title, card];

// 0.2
struct App { list: FrameHandle }
let all: Vec<NodeId> = vec![title.id, card.id];
```

The parts of widget handles, such as `ButtonHandle::root`, `ScrollAreaHandle::content` and `SplitterHandle::first`, are handles too, and so is what `Toast::show`, `TabsHandle::page` and `TitleBarHandle::buttons` give.

`Spinner` and `HoverArea` return handles of their own, `SpinnerHandle` and `HoverAreaHandle`, which are not `Copy`. The frame is their `root`:

```rust,ignore
// 0.1.2
if let Some(mut frame) = ui.frame_mut(area) { /* ... */ }

// 0.2
if let Some(mut frame) = area.root.get_mut(ui) { /* ... */ }
```

Passing one of them by value, as in `Spinner::set_visible(ui, spinner, false)`, now gives it away. Use its own method, which borrows:

```rust,ignore
spinner.set_visible(ui, false);
```

### `Text::set_text` and `Text::set_rich` are on the handle

```rust,ignore
// 0.1.2
Text::set_text(ui, label, "Saved");
Text::set_rich(ui, label, spans);

// 0.2
label.set_text(ui, "Saved");
label.set_rich(ui, spans);
```

### What can fail returns `Result`

`focus`, `change_cursor`, `load_texture` and `scroll_to` returned a `bool`. Now they return `Result<(), UiError>`, which says why.

```rust,ignore
// 0.1.2
if !ui.load_texture(frame, pixels, width, height) {
    println!("could not load");
}
ui.focus(field);

// 0.2
if let Err(error) = ui.load_texture(frame, pixels, width, height) {
    println!("could not load: {error}");
}
let _ = ui.focus(field);
```

Where you only need yes or no, add `.is_ok()`. The `focus` of a widget handle, such as `TextInputHandle`, returns the same.

Removing and cancelling say why they did nothing too: `remove_element`, `clear_children`, `unload_texture`, `cancel`, `remove_event`, `remove_state`, and `remove` and `clear` on a handle.

```rust,ignore
// 0.1.2
if ui.remove_element(row) { /* ... */ }
ui.cancel(blink);

// 0.2
if ui.remove_element(row).is_ok() { /* ... */ }
let _ = ui.cancel(blink);
```

`load_font` returns `Result<Font, UiError>` instead of an `Option`.

### `disable_global_select` is `set_global_select`

It takes whether selecting across texts is on, so the value turns around.

```rust,ignore
// 0.1.2
ui.disable_global_select(true);

// 0.2
ui.set_global_select(false);
```

### `no_relayout` is `no_redraw`

```rust,ignore
// 0.1.2
let frame = ui.frame_mut(card).map(FrameMut::no_relayout);

// 0.2
let frame = card.get_mut(ui).map(FrameMut::no_redraw);
```

### The word helpers are gone

`utils::word_at`, `utils::block_at` and `utils::extend_words` are no longer public. They were what text selection is built from, and have no replacement: if you use them, copy them into your own code.

### `WindowOptions` has new fields

A `WindowOptions { .. }` with every field written out no longer builds. Start from `WindowOptions::new`, or end it with `..Default::default()`.

## What behaves differently

- **Window settings are kept.** `set_title`, `set_fullscreen` and the others like them now work in `setup`, before there is a window, where they did nothing. A window that is hidden and shown again keeps them.
- **Widgets animate.** Hover colors fade, and marks, lists and popups move into place. `GlobalWidgetTheme::set_animations(false)` turns it off and `animated(None)` on a builder does for one widget, and a `Headless` screenshot needs `advance` first to show where an animation ends.
- **Tab moves the focus.** A key handler that wants Tab for itself needs `ui.set_keeps_tab(id, true)`, and `ui.set_tab_focus(false)` turns it off for a window.
- **Enter and Space** click a focused node that has only a click handler.
- **Sliders, radio groups and dropdowns** can be focused without `focus_on_click`.
- **One mouse move per frame.** `on_mouse`, `on_mouse_event`, `on_move` and `on_drag` are called once while frames are being drawn, and a drag has the whole way moved in `delta`. Where every point counts, as in a drawing app, use `ui.set_move_coalescing(false)`.
- **`Ui::shrink_memory` frees only GPU memory.** It no longer shrinks the tree.
- **`ACCENT`, `ACCENT_HOVER` and `ON_ACCENT`** follow the theme. In the default one they draw as before, but they are no longer equal to the plain color.
- **Selected text** in a `Text` has the accent color behind it.

## Worth changing, though the old way still works

`frame_mut`, `text_mut`, `stack_mut` and `grid_mut` are still on `Ui`. A handle does the same without naming the kind:

```rust,ignore
// 0.1.2
if let Some(mut frame) = ui.frame_mut(card) {
    frame.style.color = hover;
}

// 0.2
if let Some(style) = card.get_style(ui) {
    style.color = hover;
}
```

`get_mut` gives the whole element, `get_geometry` and `get_style` only that part.

To set several handlers with one lookup, use `set_handlers` on a frame or a text. Each handler is given the handle, and the ones of clicks, hover, focus, moves and drags also the element's style and geometry:

```rust,ignore
if let Some(mut handlers) = card.set_handlers(ui) {
    handlers
        .on_hover(|_, _, (mut style, _)| style.color = hover)
        .on_leave(|_, _, (mut style, _)| style.color = normal)
        .on_click(|ui, card, _| {
            let _ = card.remove(ui);
        });
}
```
