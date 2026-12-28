# Windows and app settings

## The app

```rust,ignore
fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut app = App::new()
        .set_app_title("Player")
        .set_app_id("dev.example.player")
        .set_window_size(960.0, 540.0)
        .set_min_window_size(480.0, 270.0)
        .set_resizable(true)
        .with_wgpu_config(WgpuConfig::LOW_LATENCY.with_memory(MemoryHint::Efficiency));

    app.setup(|ui| {
        Text::new("hello").build(ui);
    });
    app.run()
}
```

## Presenting frames

`WgpuConfig` sets how frames reach the screen:

| Preset | Meaning |
|---|---|
| `LOW_LATENCY` | Vsync with one frame queued. The default |
| `HIGH_THROUGHPUT` | Vsync with two frames queued: smoother under load, one frame later on screen |
| `NO_BLOCKING` | Mailbox: draws without waiting for the display, which shows the newest frame |

## More than one window

`ui.open_window` opens another window and the closure builds it. Each window has its own tree, so ids from one mean nothing in another. To change the first window from the second, queue the work with `ui.in_window`:

```rust,ignore
let status = Text::new("waiting").build(ui);
ui.open_window(WindowOptions::new("Settings").size(320.0, 200.0), move |ui| {
    Button::new("Done", 120.0, 36.0)
        .on_click(move |ui| {
            ui.in_window(WindowId::MAIN, move |ui| Text::set_text(ui, status, "done"));
            ui.close();
        })
        .build(ui);
});
```

`ui.close()` closes the current window, and closing the main one quits the app. Fonts loaded in one window are available in the others.

## Window controls

```rust,ignore
ui.set_title("Player");
ui.set_fullscreen(!ui.is_fullscreen());
ui.set_maximized(true);
ui.set_minimized(false);
ui.set_decorations(false);
ui.set_resizable(false);
```

`ui.window_size()` and `ui.scale_factor()` describe the window. Before the window exists, in `setup` or the `open_window` closure, `window_size` is the size asked for, or `WindowOptions::DEFAULT_SIZE` (800 by 600). The window manager can still pick another size, so a layout built from it should follow `ui.on_resize`.

`ui.system_theme()` is whether the system is set to light or dark, and `ui.on_system_theme` runs a closure with it before the first frame and after each change. Windows and macOS tell. On Linux it is `None` and the closure never runs, so build with the colors that should be there without it.

For an overlay that shows each node's box and what input goes where, see [Debugging](debugging.md).

## Memory

Removing elements frees their space in the tree for reuse. `ui.shrink_memory()` gives back the unused end of it after removing a lot.

## Reaching winit

For anything else, `unsafe { ui.raw_window() }` returns the winit window. It is `unsafe` by contract, not because it can break memory: Yoru does not watch what you do to the window, and assumes you leave the cursor, the input method area and closing to it. Read the safety notes on the method first.

## Scale

`ui.scale_factor()` is how many physical pixels one logical pixel is, which sizes and input are in. It follows the display, and again when the window moves to another one. `ui.set_scale_factor(1.5)` overrides that at run time, like a zoom setting: everything is half as big again, the window has less logical room, and text and edges stay sharp since they are drawn at full resolution. The value stays when the window moves to another display, until `ui.reset_scale_factor()`. `ui.display_scale_factor()` is always the display's own. Values outside 0.25 to 8.0, and NaN, are ignored.

```rust,ignore
// Ctrl and + or - as a zoom, for example
ui.set_scale_factor((ui.scale_factor() + 0.25).min(4.0));
```

It can be set in `setup`, before the window exists. A layout that follows `ui.on_resize` is told, since the logical size changes with the scale.
