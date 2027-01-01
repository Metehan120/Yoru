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

## How a window opens

`WindowOptions` says it: `size`, `min_size`, `max_size`, `position`, `resizable`, `maximized`, `fullscreen`, `decorations`, `transparent`, `blur`, `level` and `icon`. `ui.open_window` takes one, and `App::set_window_options` gives one to the main window, in place of what was set before it:

```rust,ignore
let app = App::new().set_window_options(
    WindowOptions::new("Panel")
        .size(420.0, 640.0)
        .decorations(false)
        .transparent(true)
        .level(WindowLevel::AlwaysOnTop),
);
```

Not every desktop does all of it. Wayland lets a window choose neither its `position` nor its `level`, and takes the icon from the app's `.desktop` file, as macOS does from its bundle.

## A see-through window

A `transparent` window shows what is behind it where `WindowColor::Background` is see-through. With no color given for it, that is everywhere. A theme with a white window has to be given a see-through one:

```rust,ignore
ui.set_color(WindowColor::Background, Color::rgba(0, 0, 0, 120));
```

It takes a compositor, and a GPU backend that can present with alpha, which DirectX on Windows usually cannot: the window stays opaque there. `blur` asks the compositor to blur what is behind, which only some do. A backdrop, as glass has, only sees what the window draws itself, not the desktop.

## A title bar of your own

Turn the `decorations` off and call `ui.drag_window()` on the press:

```rust,ignore
Button::new("Player", 400.0, 32.0)
    .on_mouse(|ui, _, event| {
        if event.kind == MouseKind::Press(MouseButton::Left) {
            ui.drag_window();
        }
    })
    .build(ui);
```

`TitleBar` is one ready made, with buttons to minimize, maximize and close, and `GlassTitleBar` of [`yoru-glass`](https://crates.io/crates/yoru-glass) is the same on glass:

```rust,ignore
TitleBar::new("Player").build(ui);
```

Neither resizes the window from its edges.

## Window controls

```rust,ignore
ui.set_title("Player");
ui.set_fullscreen(!ui.is_fullscreen());
ui.set_maximized(true);
ui.set_minimized(false);
ui.set_decorations(false);
ui.set_resizable(false);
ui.set_window_level(WindowLevel::AlwaysOnTop);
ui.set_min_window_size(Some(Vec2::new(480.0, 270.0)));
ui.set_max_window_size(None);
ui.request_window_size(Vec2::new(960.0, 540.0));
ui.focus_window();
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
