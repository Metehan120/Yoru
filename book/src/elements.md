# Elements and handles

Every element has a `NodeId`. It is small and `Copy`, so a closure can capture it freely. If the element is removed, the id finds nothing: calls on it do nothing, and they cannot reach something new that reused its place.

```rust,ignore
let title = Text::new("Hello").build(ui);

// change it
if let Some(style) = title.get_style(ui) {
    style.color = Color::hex(0xFFB454);
}

// remove it: the handle then finds nothing
let _ = title.remove(ui);
assert!(title.get_mut(ui).is_none());
```

`ui.frame_mut(id)`, `ui.text_mut(id)`, `ui.stack_mut(id)` and `ui.grid_mut(id)` give you the element itself to read or change.

What adds an element gives back a **handle**: the `NodeId` with the kind of the element in its type.

| Added with | Handle |
|---|---|
| `ui.frame(..)`, `Panel`, `Image`, `Canvas`, the shapes | `FrameHandle` |
| `ui.text(..)`, `Text` | `TextHandle` |
| `ui.stack(..)` | `StackHandle` |
| `ui.grid(..)` | `GridHandle` |

Every `Ui` method that takes a `NodeId` takes a handle too, and the common ones are on the handle itself:

| On a handle | Does |
|---|---|
| `get_mut(ui)` | The element, to read or change |
| `get_geometry(ui)`, `get_style(ui)` | Only its geometry or its style, to change. `get_style` is on frames and texts |
| `remove`, `is_stale`, `is_shown` | Takes it away, and whether it is there and shown |
| `area`, `position`, `wanted_size`, `scroll_to` | Where it is |
| `focus`, `set_tab_stop`, `set_keeps_tab`, `set_focus_ring`, `set_cursor` | Focus and cursor |
| `after`, `every`, `animate`, `on_update`, `on_drop` | Timers and callbacks, which are given the handle |
| `add`, `clear`, `children`, `scroll`, `set_scroll` | Children, on frames, stacks and grids |
| `set_handlers(ui)` | All the handlers, on frames and texts |
| `set_text`, `set_rich` | On texts |

What can fail, such as `focus` or `set_tab_stop`, returns `Result<(), UiError>`, which says why. Where it does not matter, write `let _ = ..`.

To keep different kinds in one list, use their `id`:

```rust,ignore
let title = Text::new("Hello").build(ui);
let card = Rect::new(Size::Px(100.0), Size::Px(40.0), Color::hex(0x181A20)).build(ui);

// different kinds of handle, one kind of id
let all = [title.id, card.id];

for id in all {
    let _ = ui.remove_element(id);
}
```

## Changing the tree later

```rust,ignore
let list = Panel::new(Size::Px(240.0), Size::Px(320.0), Color::hex(0x181A20))
    .scrollable(true)
    .build(ui, |_| {});

// add a row
list.add(ui, |ui| {
    Text::new("added later").build(ui);
});

// remove every row
let _ = list.clear(ui);
```

`child_of` adds under an existing element, `clear_children` empties it, and `remove_element` removes an element with everything under it, along with their tasks and animations. An id you kept may outlive its element: `ui.is_stale(id)` tells whether it is gone.
