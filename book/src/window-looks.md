# See-through windows and title bars

## A see-through window

A `transparent` window shows what is behind it where `WindowColor::Background` is see-through. With no color given for it, that is everywhere. A theme with a white window has to be given a see-through one:

```rust,ignore
// black at about half strength
let _ = ui.set_color(WindowColor::Background, Color::rgba(0, 0, 0, 120));
```

It takes a compositor, and a GPU backend that can present with alpha, which DirectX on Windows usually cannot: the window stays opaque there. `blur` asks the compositor to blur what is behind, which only some do. A backdrop, as glass has, only sees what the window draws itself, not the desktop.

## A title bar of your own

Turn the `decorations` off and call `ui.drag_window()` on the press:

```rust,ignore
// pressing on this bar moves the window
Button::new("Player", 400.0, 32.0)
    .on_mouse(|ui, _, event| {
        if event.kind == MouseKind::Press(MouseButton::Left) {
            let _ = ui.drag_window();
        }
    })
    .build(ui);
```

`TitleBar` is one ready made, with buttons to minimize, maximize and close, and `GlassTitleBar` of [`yoru-glass`](https://crates.io/crates/yoru-glass) is the same on glass:

```rust,ignore
TitleBar::new("Player").build(ui);
```

`TitleBarStyle` has its colors, height and font size. The handle changes the title and the style later:

```rust,ignore
let bar = TitleBar::new("Player")
    .maximize(false)
    .style(TitleBarStyle {
        height: 32.0,
        ..Default::default()
    })
    // in place of closing the window
    .on_close(|ui| ui.close())
    .build(ui);

bar.set_text(ui, "Player: paused");
```

Neither resizes the window from its edges.
