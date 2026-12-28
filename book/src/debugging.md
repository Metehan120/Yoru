# Debugging

## The overlay

`DebugApp` is an `App` with a debug overlay. It is the same type with `DEBUG` set (`App<true>`), so an `App` has none of its code and pays nothing for it. Use `DebugApp::debug()` where you would use `App::new()`, and press F12, or call `ui.set_debug_overlay(true)`. `app.get_as_debug_overlay()` turns an app you have already set up into a `DebugApp`, keeping its title, window size, fonts and what `setup` built. It draws over the window:

- an outline around every visible node: frames blue, text green, stacks orange, grids purple
- the topmost node under the pointer, filled
- the node hit testing picks there, ringed in magenta, which can be a different one
- a label with that node, which node a click, hover, drag, raw mouse event, the wheel, a pinch and a raw touchpad event go to, and where the cursor comes from

Boxes come from the tree after each layout, so the layout records nothing. A rotated node is outlined by the upright box around it. The overlay follows the pointer, so each frame is uploaded again while it is on.

## Reports

`ui.debug_tree()` prints the tree, a node a line and indented by depth. Each line shows the node's box as of the last layout, the size it asked for, and what it takes (`click`, `hover`, `select`, `cursor=…`). `HIDDEN` marks a node that is not visible, and `ZERO-SIZE` one with no width or height. The layer is shown for the nodes that are hit targets.

`ui.debug_tree()` and `ui.debug_at(pos)` are on `Ui`, so they work in an `App` too. Only the overlay needs a `DebugApp`.

`ui.debug_at(pos)` explains a point. It lists the boxes there and the hit targets, topmost first, and which node each kind of input goes to. It also shows what blocks input there and where the cursor comes from.

## In tests

`App::new()` makes winit's event loop, which panics off the main thread, and `cargo test` runs every test on another one. `App::new_any_thread()` (and `DebugApp::debug_any_thread()`) allow it. A test can then run `setup` and read the tree with `debug_tree`:

```rust,no_run
use yoru::{App, widgets::Text};

#[test]
fn builds_the_title() {
    let mut app = App::new_any_thread();
    app.setup(|ui| {
        Text::new("hello").build(ui);
        assert!(ui.debug_tree().contains("hello"));
    });
}
```

Without a window nothing is laid out, so every node is at 0, 0 with no size. A test can check what is in the tree, what each node asked for and what it listens to, but not where it ended up. It also needs a display to connect to, and on macOS the loop cannot leave the main thread at all.

To use the overlay in your tests and not in a release, pick the app with `cfg`:

```rust,ignore
#[cfg(test)]
type Yoru = yoru::DebugApp;
#[cfg(not(test))]
type Yoru = yoru::App;
```

`cfg(test)` is only set for a crate's own unit tests. `cfg(debug_assertions)` is on in every build without `--release`.
