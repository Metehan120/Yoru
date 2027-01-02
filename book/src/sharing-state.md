# Sharing state

A handler has to own what it uses, so it cannot borrow a local variable. When several handlers need the same data, give it to the window. `ui.add_state` keeps a value in the window and returns a `SharedState`, a handle that derefs to a `RefCell`. Clone it into each handler and `borrow_mut` it:

```rust,ignore
use yoru::{
    App,
    utils::Vec2,
    widgets::{Button, Text},
};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut app = App::new();

    app.setup(|ui| {
        let items = ui.add_state(Vec::<String>::new());
        let shown = Text::new("0 items").build(ui);

        Button::new("Add", 120.0, 36.0)
            .at(Vec2::new(0.0, 32.0))
            .on_click(move |ui| {
                items.borrow_mut().push("milk".to_string());
                shown.set_text(ui, &format!("{} items", items.borrow().len()));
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
// only the id is kept: it is `Copy`, so any handler can take it
let items = ui.add_state(Vec::<String>::new()).id;

Button::new("Add", 120.0, 36.0)
    .on_click(move |ui| {
        if let Some(mut items) = ui.state_mut::<Vec<String>>(items) {
            items.push("milk".to_string());
            println!("{} items", items.len());
        }
    })
    .build(ui);
```

`state_mut` borrows the `Ui` for as long as you hold what it returns, so you cannot call another `ui` method meanwhile: finish with the state first, as `count` does above. It returns `None` if the state was removed, if you ask for another type than the one you stored, or while any `SharedState` for it is alive, as that handle could be borrowed elsewhere. `ui.add_state(0).id` drops the handle at the end of the statement, so the state is free straight away. `ui.shared_state(id)` makes a handle from an id.

- A state belongs to its window. An id from another window finds nothing.
- Code that runs without a `Ui`, such as another thread, cannot reach a state. Send a message and let a handler write it in.
- `remove_state` keeps the value alive until the last handle is dropped.

### `Rc<RefCell<_>>`

`App::setup_with` is still there for state that lives outside the `Ui`. It moves the value into an `Rc<RefCell<_>>` and passes it in; clone it once for each handler that needs it.

## Connecting data to the UI

Yoru does not derive the UI from your data. For a label, the connecting line is `status.set_text`. For a long list it is `list.set_count`, and otherwise `ui.clear_children(id)` and building the rows again. You decide what changes and when, and nothing runs behind your back.
