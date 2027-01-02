# Application state

Yoru is retained. You build the tree once, and it stays: nothing runs your UI code again when your data changes. That is what makes it cheap, and it is also why state needs some thought. In a framework that rebuilds the UI on every change, the screen is a function of your data. Here the screen is a pile of elements that you changed on purpose, and your data is somewhere else. Two things now hold the truth, and keeping them in step is the job this chapter is about.

The rule from the rest of the book still applies: **you own your data, Yoru owns the UI, and you write the line that connects them.** What follows is how to hold the data, and how to write that line.

## Where state can live

| Where | Use it for | Cost |
|---|---|---|
| In the widget | Things a widget already knows: a checkbox's checked flag, a text input's text, a slider's value. Read them in the handler, do not copy them. | Nothing to keep in step. |
| In the window: `ui.add_state` | Your own data that several handlers use: a todo list, a selection, a counter. | One handle to clone, or one `Copy` id. |
| Outside the window: `App::setup_with` | Data that lives longer than the window or is built before it. | An `Rc<RefCell<_>>` to clone. |
| In another thread | Work that must not block the UI: loading, decoding, talking to a server. | A channel, and a way to wake the window. |

Most apps need the first two, and most of the first is free: do not store what the widget already stores.

## One source of truth

The usual mistake is keeping the same fact in two places: a `bool` in your data and a checkbox that shows it, with a handler that tries to keep them equal. Pick one owner for each fact.

- If a widget owns it, read it from the widget's handler (`on_change` gives the new value) and keep nothing of your own.
- If your data owns it, change the data first, then change the elements to match, in the same handler, in one place.

## A function that shows the data

When the UI is built from a collection, put the line that connects the two in a function and call it after every change. It is the closest thing to a render function that a retained UI has, and you decide when it runs.

```rust,ignore
use yoru::{
    App, FrameHandle, Ui,
    utils::{Color, Size},
    widgets::{Panel, Text, TextInput},
};

/// Draws the list again from the data.
fn show(ui: &mut Ui, list: FrameHandle, todos: &[String]) {
    let _ = list.clear(ui);
    list.add(ui, |ui| {
        for todo in todos {
            Text::new(todo).build(ui);
        }
    });
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut app = App::new();

    app.setup(|ui| {
        let todos = ui.add_state(Vec::<String>::new());

        let list = Panel::new(Size::Px(320.0), Size::Px(240.0), Color::hex(0x181A20))
            .scrollable(true)
            .build(ui, |_| {});

        TextInput::new(240.0)
            .placeholder("New todo")
            .on_submit(move |ui, text| {
                // first change the data, then show it
                todos.borrow_mut().push(text.to_string());
                show(ui, list, &todos.borrow());
            })
            .build(ui);
    });

    app.run()
}
```

The data is in the window's state. The handler changes it, then calls `show` and updates the counter. Nothing else ever touches `list` or `count`, so they cannot disagree with the data.

For a list that can get long, rebuilding every row is the wrong tool. `VirtualList` builds only the rows in view and asks you for each one, and you tell it how many there are with `set_count`. See [Lists and tables](widgets/lists.md).

## Changing only what changed

Rebuilding is simple, and it is fine for a few dozen elements. For more, change the element that is affected and leave the rest:

- A label: `id.set_text(ui, "..")`.
- A color or a size: `ui.frame_mut(id)` or `ui.text_mut(id)`, and write the field. Yoru notices what you wrote.
- One row of a list: keep the row's handle next to the item in your data, and change that node.

Writing to an element marks the window for a new frame by itself. Reading marks nothing. See [Handlers](handlers.md#intelligent-mutables).

## Handles and ids

`ui.add_state(value)` keeps the value in the window and gives you a `SharedState`. It derefs to a `RefCell`, so you clone it into each handler and `borrow_mut` it, as in the example above. The window owns the value: it is dropped with the window, or with `ui.remove_state(id)`.

The handle also has an `id`, which is `Copy`. `ui.state_mut::<T>(id)` gets the value back with a plain `&mut`, which the borrow checker checks, so there is no runtime borrow flag and nothing to panic. In return, the borrow lasts as long as you hold the result, and you cannot call another `ui` method meanwhile:

```rust,ignore
// the shared handle is dropped at the `;`, and only the id is kept
let count = ui.add_state(0).id;

Button::new("Count", 120.0, 36.0)
    .on_click(move |ui| {
        if let Some(mut count) = ui.state_mut::<i32>(count) {
            *count += 1;
        }
    })
    .build(ui);
```

Use the handle when a handler needs the state and `ui` together, and the id when the handler is short and does one thing. They can be mixed, with one rule: while any handle for a state is alive, `state_mut` finds nothing for it. `ui.add_state(0).id` drops its handle at the end of the statement, so the state is free right away.

`state_mut` also returns `None` for an id that was removed, and for a type other than the one stored. An id from another window finds nothing, as each window has its own states.

## State and elements are separate

Removing an element does not remove your state, and removing a state does not remove the elements that showed it. A removed element makes its id find nothing, and its tasks and animations go with it. A removed state does the same for its id.

If a state belongs to one part of the UI, remove it where you remove that part:

```rust,ignore
Button::new("Close", 100.0, 36.0)
    .on_click(move |ui| {
        let _ = panel.remove(ui);
        let _ = ui.remove_state(todos.id);
    })
    .build(ui);
```

A handle from `shared_state` keeps the value alive until it is dropped, so a closure that still holds one can use the state after `remove_state`, but nothing can find it by id any more.

## State from another thread

A handler runs on the UI thread and cannot wait. Do slow work on another thread, and send the result back. The `Ui` can only be used on its own thread, so the thread sends a message, and a handler on the UI thread applies it to your state and to the elements.

`ui.on_message` registers that handler and returns a `Mailbox`, which is `Send` and `Clone`. Your own enum makes a good message, as `match` makes sure every case is handled:

```rust,ignore
enum Loaded {
    Progress(f32),
    Done(Vec<String>),
    Failed(String),
}

let todos = ui.add_state(Vec::<String>::new());

// what to do with each message, on the UI thread
let mailbox = ui.on_message(move |ui, message: Loaded| match message {
    Loaded::Progress(done) => status.set_text(ui, format!("{:.0}%", done * 100.0)),
    Loaded::Failed(error) => status.set_text(ui, error),
    Loaded::Done(items) => {
        *todos.borrow_mut() = items;
        show(ui, list, &todos.borrow());
    }
});

// the slow work, on another thread
std::thread::spawn(move || {
    let _ = mailbox.send(Loaded::Progress(0.5));

    let result = match read_todos() {
        Ok(items) => Loaded::Done(items),
        Err(error) => Loaded::Failed(error.to_string()),
    };
    let _ = mailbox.send(result);
});
```

- Sending wakes an idle window, and the handler runs on the UI thread with `ui`, so it does what a click handler would: change the state, then show it.
- Messages arrive in the order they were sent, and a burst is handled in one pass, followed by one redraw if anything changed.
- Only the message has to be `Send`. The handler, and what it captures, such as the state handle above, stays on the UI thread.
- The handler stays until `ui.cancel(mailbox.task())` or until the window closes. After that `send` returns the message as an `Err`, which is the thread's cue to stop.
- The queue has no limit. A thread that sends faster than frames are drawn piles messages up, so send what changed, not every step, or let your enum carry only the latest value.

For a thread that only needs a frame, such as after it changed something in a way the UI reads on its own, `App::waker` gives a `Waker`, and `waker.request_redraw()` asks for one.

## Common mistakes

- **Changing the data and forgetting the UI.** The label keeps its old text until you call `set_text`. If a fact shows in two places, put the code that updates them in one function.
- **Holding a `borrow_mut` across a call that runs another handler on the same state.** The `RefCell` panics. Take what you need out of the state, drop the borrow, then call.
- **Holding `state_mut` and calling another `ui` method.** The compiler refuses it. Finish with the state first, as in the counter above, or use the handle.
- **Calling `state_mut` while a handle is alive.** It returns `None`. Drop the handle, or use it.
- **Reading a widget's value from your own copy.** If a text input or a slider already holds the value, read it from its handler. A second copy is one more thing to keep in step.
