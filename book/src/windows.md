# Windows

## The app

```rust,ignore
use yoru::{App, MemoryHint, WgpuConfig, widgets::Text};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    // vsync, and less GPU memory held
    let gpu = WgpuConfig::LOW_LATENCY.with_memory(MemoryHint::Efficiency);

    let mut app = App::new()
        .set_app_title("Player")
        .set_app_id("dev.example.player")
        .set_window_size(960.0, 540.0)
        .set_min_window_size(480.0, 270.0)
        .set_resizable(true)
        .with_wgpu_config(gpu);

    app.setup(|ui| {
        Text::new("hello").build(ui);
    });

    app.run()
}
```

## More than one window

`ui.open_window` opens another window and the closure builds it. Each window has its own tree, so ids from one mean nothing in another. To change the first window from the second, queue the work with `ui.in_window`:

```rust,ignore
let status = Text::new("waiting").build(ui);
let settings = WindowOptions::new("Settings").size(320.0, 200.0);

ui.open_window(settings, move |ui| {
    Button::new("Done", 120.0, 36.0)
        .on_click(move |ui| {
            // `status` is in the main window, so change it there
            ui.in_window(WindowId::MAIN, move |ui| status.set_text(ui, "done"));
            ui.close();
        })
        .build(ui);
});
```

`ui.close()` closes the current window, and closing the main one quits the app. Fonts loaded in one window are available in the others.

## How a window opens

`WindowOptions` says it: `size`, `min_size`, `max_size`, `position`, `resizable`, `maximized`, `fullscreen`, `decorations`, `transparent`, `blur`, `level` and `icon`. `ui.open_window` takes one, and `App::set_window_options` gives one to the main window, in place of what was set before it:

```rust,ignore
let window = WindowOptions::new("Panel")
    .size(420.0, 640.0)
    .decorations(false)
    .transparent(true)
    .level(WindowLevel::AlwaysOnTop);

let app = App::new().set_window_options(window);
```

Not every desktop does all of it. Wayland lets a window choose neither its `position` nor its `level`, and takes the icon from the app's `.desktop` file, as macOS does from its bundle.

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

These can be called in `setup` or the `open_window` closure too, and take effect when the window opens.

`ui.window_size()` and `ui.scale_factor()` describe the window. Before the window exists, in `setup` or the `open_window` closure, `window_size` is the size asked for, or `WindowOptions::DEFAULT_SIZE` (800 by 600). The window manager can still pick another size, so a layout built from it should follow `ui.on_resize`.

`ui.system_theme()` is whether the system is set to light or dark, and `ui.on_system_theme` runs a closure with it before the first frame and after each change. Windows and macOS tell. On Linux it is `None` and the closure never runs, so build with the colors that should be there without it.

For an overlay that shows each node's box and what input goes where, see [Debugging](debugging.md).

## Hiding and the system tray

`ui.set_window_visible(false)` hides the window and keeps the app running, and `true` brings it back. The OS window is closed and a new one made, as Wayland can not hide one. What you set while it ran is kept: title, size, maximized, fullscreen, decorations, resizable, level and size limits.

With the `tray` feature, `ui.set_tray` puts an icon with a menu in the system tray, which is what brings a hidden window back:

```rust,ignore
let tray = Tray::new(rgba, 32, 32)
    .tooltip("Player")
    .item("Show")
    .item("Quit")
    // closing the window leaves the app running in the tray
    .run_in_background()
    .on_click(|ui| ui.set_window_visible(true))
    .on_select(|ui, item| match item {
        0 => ui.set_window_visible(true),
        _ => ui.close(),
    });
ui.set_tray(tray)?;
```

With `run_in_background`, closing the window that set the icon hides it, and only `ui.close()` quits. Its `on_close` handlers are still asked first.

If the system will not take the icon, that is only known once the app runs. `Tray::on_error(|ui, reason| ..)` is told, and without it the reason goes to standard error.

A window can also do this without an icon, with `unsafe { ui.set_run_in_background(true) }`. It is `unsafe` not for memory, but because you promise a way back: something that shows the window again or quits, such as a timer or a message from another thread.

On Linux the icon is a StatusNotifierItem, over D-Bus and without GTK. KDE, COSMIC and most panels show it, GNOME only with an extension. Where nothing shows it a hidden window can not be brought back. Some panels open the menu on a left click and report no click, so keep a "Show" item in the menu.

The icon of the app itself, in the taskbar and the launcher, is not this: on Linux the `.desktop` file names it, and on Windows it is built into the `.exe`, with a crate such as `winresource`.

## Scale

`ui.scale_factor()` is how many physical pixels one logical pixel is, which sizes and input are in. It follows the display, and again when the window moves to another one. `ui.set_scale_factor(1.5)` overrides that at run time, like a zoom setting: everything is half as big again, the window has less logical room, and text and edges stay sharp since they are drawn at full resolution. The value stays when the window moves to another display, until `ui.reset_scale_factor()`. `ui.display_scale_factor()` is always the display's own. Values outside 0.25 to 8.0, and NaN, are ignored.

```rust,ignore
// zoom in by a quarter, up to four times
let bigger = (ui.scale_factor() + 0.25).min(4.0);
ui.set_scale_factor(bigger);
```

It can be set in `setup`, before the window exists. A layout that follows `ui.on_resize` is told, since the logical size changes with the scale.

## Reaching winit

For anything else, `unsafe { ui.raw_window() }` returns the winit window. It is `unsafe` by contract, not because it can break memory: Yoru does not watch what you do to the window, and assumes you leave the cursor, the input method area and closing to it. Read the safety notes on the method first.
