# State and handlers

## Handlers

A handler is a closure stored on an element: `on_click`, `on_hover`, `on_change` and so on. When one runs it gets `ui`, so it can add, remove or change **any** element, itself included.

That works because Yoru takes the handler out of the tree while it runs, and puts it back afterwards. Nothing is shared between widgets.

## Ids and handles

Every element has a `NodeId`. It is small and `Copy`, so a closure can capture it freely. If the element is removed, the id finds nothing: calls on it do nothing, and they cannot reach something new that reused its place.

```rust,ignore
let title = Text::new("Hello").build(ui);

if let Some(mut text) = ui.text_mut(title) {
    text.style.color = Color::hex(0xFFB454);
}

ui.remove_element(title);
assert!(ui.text_mut(title).is_none());
```

`ui.frame_mut(id)`, `ui.text_mut(id)`, `ui.stack_mut(id)` and `ui.grid_mut(id)` give you the element itself to read or change.

What adds an element gives back a **handle**: the `NodeId` with the kind of the element in its type.

| Added with | Handle |
|---|---|
| `ui.frame(..)`, `Panel`, `Image`, `Canvas`, `Spinner`, `HoverArea`, the shapes | `FrameHandle` |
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

`set_handlers` looks the element up once for as many handlers as you set. Each is given the handle, and the ones of clicks, hover, focus, moves and drags also the element's style and geometry:

```rust,ignore
if let Some(mut handlers) = card.set_handlers(ui) {
    handlers
        .on_hover(|_, _, (mut style, _)| style.color = Color::hex(0x2E313B))
        .on_leave(|_, _, (mut style, _)| style.color = Color::hex(0x181A20))
        .on_click(|ui, card, _| {
            card.remove(ui);
        });
}
```

What can fail, such as `focus` or `set_tab_stop`, returns `Result<(), UiError>`, which says why. Where it does not matter, write `let _ = ..`.

To keep different kinds in one list, use their `id`:

```rust,ignore
let title = Text::new("Hello").build(ui);
let card = Rect::new(Size::Px(100.0), Size::Px(40.0), Color::hex(0x181A20)).build(ui);

title.set_text(ui, "Welcome");
if let Some(mut frame) = card.get_mut(ui) {
    frame.style.color = Color::hex(0x2E313B);
}

let all = [title.id, card.id];
```

## Changing the tree later

```rust,ignore
let list = Panel::new(Size::Px(240.0), Size::Px(320.0), Color::hex(0x181A20))
    .scrollable(true)
    .build(ui, |_| {});

ui.child_of(list, |ui| {
    Text::new("added later").build(ui);
});
ui.clear_children(list);
```

`child_of` adds under an existing element, `clear_children` empties it, and `remove_element` removes an element with everything under it, along with their tasks and animations. An id you kept may outlive its element: `ui.is_stale(id)` tells whether it is gone.

## Intelligent mutables

You never say what to redraw. Yoru notices what you did:

- Reading marks nothing, so a handler that only reads causes no redraw.
- A write lays the window out again, because a size might have changed.
- A change to a frame's style through `borrow_mut_style()`, or through the style a hover or click handler is given, only repaints and keeps the cached sizes.

```rust,ignore
let mut card = Frame::new(Size::Px(100.0), Size::Px(100.0), Color::hex(0x181A20));
card.set_on_hover(|_, (mut style, _)| style.color = Color::hex(0x2E313B));
ui.frame(card);
```

[Change tracking](internals/changes.md) explains how this works.

## Sharing state

A handler has to own what it uses, so it cannot borrow a local variable. When several handlers need the same data, give it to the window. `ui.add_state` keeps a value in the window and returns a `SharedState`, a handle that derefs to a `RefCell`. Clone it into each handler and `borrow_mut` it:

```rust,ignore
fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut app = App::new();
    app.setup(|ui| {
        let items = ui.add_state(Vec::<String>::new());
        let shown = Text::new("0 items").build(ui);
        Button::new("Add", 120.0, 36.0)
            .at(Vec2::new(0.0, 32.0))
            .on_click(move |ui| {
                let mut items = items.borrow_mut();
                items.push("milk".to_string());
                shown.set_text(ui, &format!("{} items", items.len()));
            })
            .build(ui);
    });
    app.run()
}
```

The window owns the state, so it is dropped with the window or with `ui.remove_state(id)`, and a handler does not keep it alive. Do not hold a `borrow_mut` across a call that runs another handler on the same state, or the `RefCell` panics.

### By id

The handle has an `id`, and it is `Copy`. `ui.state_mut::<T>(id)` gets the state back with a plain `&mut`, checked by the borrow checker and not at runtime, so a handler captures the id and no clone is needed:

```rust,ignore
let items = ui.add_state(Vec::<String>::new()).id;
button.set_on_click(move |ui, _| {
    let count = {
        let mut items = ui.state_mut::<Vec<String>>(items).unwrap();
        items.push("milk".to_string());
        items.len()
    };
    println!("{count} items");
});
```

`state_mut` borrows the `Ui` for as long as you hold what it returns, so you cannot call another `ui` method meanwhile: finish with the state first, as `count` does above. It returns `None` if the state was removed, if you ask for another type than the one you stored, or while any `SharedState` for it is alive, as that handle could be borrowed elsewhere. `ui.add_state(0).id` drops the handle at the end of the statement, so the state is free straight away. `ui.shared_state(id)` makes a handle from an id.

- A state belongs to its window. An id from another window finds nothing.
- Code that runs without a `Ui`, such as another thread, cannot reach a state. Send a message and let a handler write it in.
- `remove_state` keeps the value alive until the last handle is dropped.

### `Rc<RefCell<_>>`

`App::setup_with` is still there for state that lives outside the `Ui`. It moves the value into an `Rc<RefCell<_>>` and passes it in; clone it once for each handler that needs it.

## Connecting data to the UI

Yoru does not derive the UI from your data. For a label, the connecting line is `status.set_text`. For a long list it is `list.set_count`, and otherwise `ui.clear_children(id)` and building the rows again. You decide what changes and when, and nothing runs behind your back.
