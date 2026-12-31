# yoru-glass

Glass widgets for [Yoru](https://crates.io/crates/yoru): `GlassPanel`, `GlassButton`,
`GlassToggle`, `GlassSlider`, `GlassTabBar`, `GlassDropdown`, `GlassMenu`, `GlassLoupe`, `GlassCheckbox`, `GlassRadioGroup`,
`GlassProgressBar`, `GlassModal`, `GlassToasts`, `glass_tooltip`, `GlassTextInput`, `GlassComboBox`, `GlassDatePicker`,
`GlassNumberInput`, `glass_password_input`, `glass_table` and `glass_color_picker`. There are also `GlassPopover` and
`GlassCollapsible`. They use only the public API of `yoru-core` and `yoru`, and have no shader of their own.

```toml
[dependencies]
yoru = "0.2"
yoru-glass = "0.2"
```

Like those of `yoru`, they say nothing to a screen reader by themselves. With the `accessibility` feature of `yoru` you can describe them with `ui.access`, see [Screen readers](https://metehan120.github.io/Yoru/book/accessibility.html).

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

The `studio` example shows every widget:

```sh
cargo run --release -p yoru-glass --example studio
cargo run --release -p yoru-glass --example basic
cargo run --release -p yoru-glass --example more
```
