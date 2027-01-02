# yoru-glass

Glass widgets for [Yoru](https://crates.io/crates/yoru): `GlassPanel`, `GlassButton`,
`GlassToggle`, `GlassSlider`, `GlassTitleBar`, `GlassMenuBar`, `GlassTabBar`, `GlassTabs`, `GlassDropdown`, `GlassMenu`, `GlassLoupe`, `GlassCheckbox`, `GlassRadioGroup`,
`GlassProgressBar`, `GlassModal`, `GlassToasts`, `GlassTooltip`, `GlassTextInput`, `GlassComboBox`, `GlassDatePicker`,
`GlassNumberInput`, `GlassPasswordInput`, `GlassTable`, `GlassColorPicker`, `GlassSpinner`, `GlassSplitter`, `GlassText`, `GlassScrollArea`, `GlassVirtualList`, `GlassTreeView` and, with the `markdown` feature (on by default), `GlassMarkdown`. Shapes, images, canvases, hover areas, plain panels and plain text have no glass look and are here under `Plain` names, such as `PlainRect` and `PlainImage`. There are also `GlassPopover` and
`GlassCollapsible`. They use only the public API of `yoru-core` and `yoru`, and have no shader of their own.

![The glass studio: widgets on see-through, blurred panels over colored circles](https://raw.githubusercontent.com/Metehan120/Yoru/main/img/glass-light.png)

With `GlassTheme::dark()`:

![The same studio in the dark theme](https://raw.githubusercontent.com/Metehan120/Yoru/main/img/glass-dark.png)

## A first window

Glass shows what is behind it, so put something there:

```rust,no_run
use yoru::{
    App,
    raw_elements::frame::Frame,
    utils::{Color, Size, Vec2},
};
use yoru_glass::{GlassButton, GlassPanel};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut app = App::new().set_app_title("Glass");

    app.setup(|ui| {
        ui.frame(
            Frame::new(Size::Px(240.0), Size::Px(240.0), Color::hex(0xFFB454))
                .circle()
                .at(Vec2::new(40.0, 40.0)),
        );

        GlassPanel::new(Size::Px(300.0), Size::Px(160.0))
            .at(Vec2::new(140.0, 120.0))
            .build(ui, |ui| {
                let mut count = 0;
                let button = GlassButton::new("Click me", 180.0, 44.0)
                    .at(Vec2::new(60.0, 58.0))
                    .build(ui);
                let label = button.clone();
                button.set_on_click(ui, move |ui| {
                    count += 1;
                    label.set_text(ui, &format!("Clicked {count} times"));
                });
            });
    });

    app.run()
}
```

You need Rust 1.96 or newer. It runs on Linux (Wayland and X11, with a Vulkan driver), Windows 11 and macOS, which compiles but has not been run on a Mac yet.

## The studio

Start here. Pick any widget to try it live, with the code that builds it under it, ready to copy. A second tab has them on one screen, and frame times are in the corner.

```sh
git clone https://github.com/Metehan120/Yoru
cd Yoru
cargo run --release -p yoru-glass --example studio --features profile
```

The source of each example is in `glass/examples/studio/code.rs`. There are two smaller examples too:

```sh
cargo run --release -p yoru-glass --example basic
cargo run --release -p yoru-glass --example more
```

With the `headless` feature, on by default, the studio runs without a window and does what its arguments say, in order, see [Debugging](https://yoru-gui.dev/book/debugging.html):

```sh
cargo run -p yoru-glass --example studio --features profile -- --click 81,84 --wait 600 --screenshot studio.png
```

## One widget, another look

Most widgets take a `GlassStyle` with `style` when built, and another one later with `set_style`, on the handle or as a function of the widget, such as `GlassSpinner::set_style(ui, spinner, style)`.

A [shared look](https://yoru-gui.dev/book/shared-looks.html) changes many widgets at once:

```rust,ignore
let buttons = ui.create_shared();
buttons.attach_widget(ui, &save)?;
buttons.attach_widget(ui, &cancel)?;
buttons.set_value(ui, GlassStyle { radius: 8, ..GlassStyle::default() })?;
```

What is built on a widget of `yoru`, such as `GlassTextInput`, gives the handle of that widget. Wrap it, as in `AsGlass(name)`, for it to take a `GlassStyle`.

## A window without decorations

```rust,ignore
let app = App::new().set_window_options(WindowOptions::new("Player").decorations(false));
// and in it
GlassTitleBar::new("Player").build(ui);
```

It minimizes, maximizes, closes and moves the window. It does not resize it from its edges.

## Using it

```toml
[dependencies]
yoru = "0.2"
yoru-glass = "0.1"
```

Like those of `yoru`, they say nothing to a screen reader by themselves. Turn on the `accessibility` feature to describe them with `ui.access`, by the ids in their handles, see [Screen readers](https://yoru-gui.dev/book/accessibility.html).

```toml
yoru-glass = { version = "0.1", features = ["accessibility"] }
```

Glass has a theme of its own, apart from the one of `yoru`:

```rust,ignore
GlobalGlassTheme::set_theme(GlassTheme::dark()); // light() is the default, or frosted(), or clear()
GlobalGlassTheme::set_theme(
    GlassTheme::light().color(GlassColor::Accent.on(Widget::Slider), Color::hex(0x2F9E5B)),
);
```

Its colors change at once. Opacity, blur, shine, rim and shadow are taken when a widget is built.

Glass sees the layers **below** its own. The widgets sit one layer above their parent, so they
see what the parent drew. Widgets built inside a `GlassPanel` or `GlassModal` are tinted only, with no
backdrop of their own, as that would add passes for little to see. Give one a higher `.layer(..)` to see siblings too. Each layer with glass
in it adds a render pass.

## Features

| Feature | Default | What it adds |
|---|---|---|
| `icons` | yes | The `Icon` enum, and icons on buttons |
| `markdown` | yes | `GlassMarkdown` |
| `headless` | yes | [Screenshots and input](https://yoru-gui.dev/book/debugging.html) without a window |
| `clipboard-image` | yes | Images on the clipboard |
| `thread-pool` | no | Image uploads on a thread of their own |
| `tray` | no | An icon in the system tray, with `ui.set_tray` |
| `accessibility` | no | A screen reader tree you build yourself |
| `profile` | no | The CPU time of each part of a frame |

## License

[MIT](https://github.com/Metehan120/Yoru/blob/main/LICENSE).
