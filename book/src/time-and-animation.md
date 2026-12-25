# Time and animation

Everything here runs on the UI thread, with no thread or sleep of its own.

## Tasks

```rust,ignore
let save = Button::new("Saved", 120.0, 36.0).build(ui);

// once, after two seconds
ui.after(save.root, Duration::from_secs(2), move |ui, _| save.set_text(ui, "Save"));

// every half second, until cancelled
let blink = ui.every(save.root, Duration::from_millis(500), |_, _| {});
ui.cancel(blink);
```

A task from `after` or `every` belongs to an element and is dropped with it. For one that belongs to the window, use `timeout` and `interval`:

```rust,ignore
ui.timeout(Duration::from_secs(2), |ui| ui.set_title("still here"));
let autosave = ui.interval(Duration::from_secs(60), |_| println!("saved"));
ui.cancel(autosave);
```

## Animations

`ui.animate` calls your closure once per frame for the duration, with the progress `t` from 0 to 1, shaped by an easing (`Linear`, `In`, `Out`, `InOut` or `Back`):

```rust,ignore
let card = Rect::new(Size::Px(100.0), Size::Px(100.0), Color::hex(0xFFB454)).build(ui);
ui.animate(card, Duration::from_millis(300), Ease::Out, |ui, id, t| {
    if let Some(mut frame) = ui.frame_mut(id) {
        frame.geometry.offset = Vec2::ZERO.lerp(Vec2::new(200.0, 0.0), t);
    }
});
```

`Color` and `Vec2` have `lerp`. Frames are drawn as long as an animation runs, and not otherwise. `ui.cancel` stops one.

## Per-frame code

For things that move on their own, like a game or a spring, use a draw hook:

```rust,ignore
let hook = ui.add_on_draw(|ui| {
    // runs at the start of every frame that is drawn
});
ui.remove_on_draw(hook);
```

`on_update` does the same for one element. An element can have several, and `remove_on_update` takes one off again. A hook runs when a frame is drawn and does not cause one. To keep it running, ask for the next frame with a `Waker`.

## After layout

Use a layout hook when you need geometry from the current layout, rather than the previous one:

```rust,ignore
let hook = ui.add_on_layout(move |ui| {
    if let Some(position) = ui.position_of(node) {
        println!("{position:?}");
    }
});
// When no longer needed:
ui.remove_on_layout(hook);
```

It runs once after layout, before drawing, and skips frames that reuse the previous layout. If the hook changes the tree, the change is laid out on the next frame. Only write when something has actually changed to avoid requesting another frame every time the hook runs.

## From other threads

Do slow work on another thread, and send the result back with a message. `ui.on_message` registers a handler that runs on the UI thread for each message, and returns a `Mailbox` that is `Send` and `Clone`. Sending wakes an idle window, and messages arrive in the order they were sent:

```rust,ignore
enum Loaded {
    Done(String),
    Failed(String),
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut app = App::new();
    app.setup(|ui| {
        let status = Text::new("loading").build(ui);
        let mailbox = ui.on_message(move |ui, message: Loaded| match message {
            Loaded::Done(text) => Text::set_text(ui, status, &text),
            Loaded::Failed(error) => Text::set_text(ui, status, &error),
        });
        std::thread::spawn(move || {
            mailbox.send(Loaded::Done("loaded".to_string())).ok();
        });
    });
    app.run()
}
```

Only the message has to be `Send`: the handler stays on the UI thread and can use `ui` and anything it captured. It runs until `ui.cancel(mailbox.task())` or until the window closes, and after that `send` returns the message as an `Err`. [Application state](state.md#state-from-another-thread) shows it with your own state.

For a thread that only needs a frame, `app.waker()` gives a `Waker` you can send to another thread. `request_redraw()` on it wakes the event loop, and your draw hook can pick up the result:

```rust,ignore
fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut app = App::new();
    let waker = app.waker();
    let (send, receive) = std::sync::mpsc::channel::<String>();

    std::thread::spawn(move || {
        if send.send("loaded".to_string()).is_ok() {
            waker.request_redraw();
        }
    });

    app.setup(move |ui| {
        let status = Text::new("loading").build(ui);
        ui.add_on_draw(move |ui| {
            if let Ok(message) = receive.try_recv() {
                Text::set_text(ui, status, &message);
            }
        });
    });
    app.run()
}
```

## A hidden window

With vsync, the system stops asking a window you cannot see for frames. Its animations, draw hooks and update handlers wait until it is visible again. Tasks keep running.
