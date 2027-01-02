# yoru-glass

Glass widgets for [Yoru](https://crates.io/crates/yoru): `GlassPanel`, `GlassButton`,
`GlassToggle`, `GlassSlider`, `GlassTitleBar`, `GlassMenuBar`, `GlassTabBar`, `GlassTabs`, `GlassDropdown`, `GlassMenu`, `GlassLoupe`, `GlassCheckbox`, `GlassRadioGroup`,
`GlassProgressBar`, `GlassModal`, `GlassToasts`, `GlassTooltip`, `GlassTextInput`, `GlassComboBox`, `GlassDatePicker`,
`GlassNumberInput`, `GlassPasswordInput`, `GlassTable`, `GlassColorPicker`, `GlassSpinner`, `GlassSplitter`, `GlassText`, `GlassScrollArea`, `GlassVirtualList`, `GlassTreeView` and, with the `markdown` feature (on by default), `GlassMarkdown`. Shapes, images, canvases, hover areas, plain panels and plain text have no glass look and are here under `Plain` names, such as `PlainRect` and `PlainImage`. There are also `GlassPopover` and
`GlassCollapsible`. They use only the public API of `yoru-core` and `yoru`, and have no shader of their own.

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

The system tray of `yoru` is there too, with the `tray` feature, see [Windows](https://yoru-gui.dev/book/windows.html).

With the `headless` feature, on by default, the studio runs without a window and does what its arguments say, in order, see [Debugging](https://yoru-gui.dev/book/debugging.html):

```sh
cargo run -p yoru-glass --example studio --features profile -- --click 81,84 --wait 600 --screenshot studio.png
```

## One widget, another look

Most widgets take a `GlassStyle` with `style` when built, and another one later with `set_style`, on the handle or as a function of the widget, such as `GlassSpinner::set_style(ui, spinner, style)`.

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
yoru-glass = "0.2"
```

Like those of `yoru`, they say nothing to a screen reader by themselves. Turn on the `accessibility` feature to describe them with `ui.access`, by the ids in their handles, see [Screen readers](https://yoru-gui.dev/book/accessibility.html).

```toml
yoru-glass = { version = "0.2", features = ["accessibility"] }
```

`clipboard-image` and `thread-pool` are passed on to `yoru` the same way.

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
