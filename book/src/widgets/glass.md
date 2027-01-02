# Glass widgets

[`yoru-glass`](https://crates.io/crates/yoru-glass) has the widgets again as glass: see-through, blurred, bent and animated. It is a crate of its own, next to `yoru`:

```toml
[dependencies]
yoru = "0.2"
yoru-glass = "0.2"
```

## Using them

A glass widget is built like one of `yoru`, with `Glass` in front of its name. Glass shows what is behind it, so put something there:

```rust,ignore
use yoru::{raw_elements::frame::Frame, utils::{Color, Size, Vec2}};
use yoru_glass::{GlassButton, GlassPanel, GlassSlider, GlassToggle};

// something to see through the glass
ui.frame(
    Frame::new(Size::Px(220.0), Size::Px(220.0), Color::hex(0xFFB454))
        .circle()
        .at(Vec2::new(40.0, 30.0)),
);

let panel = GlassPanel::new(Size::Px(320.0), Size::Px(220.0)).at(Vec2::new(100.0, 90.0));

panel.build(ui, |ui| {
    GlassButton::new("Play", 120.0, 40.0)
        .at(Vec2::new(24.0, 24.0))
        .on_click(|_| println!("play"))
        .build(ui);

    GlassToggle::new()
        .at(Vec2::new(24.0, 88.0))
        .on_change(|_, on| println!("sound: {on}"))
        .build(ui);

    GlassSlider::new(260.0)
        .value(0.4)
        .at(Vec2::new(24.0, 148.0))
        .on_change(|_, value| println!("volume: {value}"))
        .build(ui);
});
```

## Popups and messages

```rust,ignore
// a card over a shade, built closed
let modal = GlassModal::new(320.0, 160.0).build(ui, |ui| {
    GlassCheckbox::new("Do not ask again", 260.0)
        .at(Vec2::new(30.0, 60.0))
        .build(ui);
});

// a list that opens under a button, or on a right click
let menu = GlassMenu::new(180.0).item("Copy").item("Paste").build();

// short messages that go away by themselves
let toasts = GlassToasts::new();

let open = GlassButton::new("Open", 100.0, 40.0)
    .on_click(move |ui| modal.open(ui))
    .build(ui);

let more = GlassButton::new("More", 100.0, 40.0)
    .at(Vec2::new(0.0, 50.0))
    .build(ui);
more.set_on_click(ui, move |ui| {
    menu.open_below(ui, more.root.id);
    toasts.show(ui, "Menu opened");
});

GlassTooltip::new("Opens the dialog").attach(ui, open.root);
```

## What there is

| Kind | Widgets |
|---|---|
| Buttons and values | `GlassButton`, `GlassToggle`, `GlassSlider`, `GlassCheckbox`, `GlassRadioGroup`, `GlassProgressBar` |
| Tabs | `GlassTabBar`, `GlassTabs` |
| Text | `GlassText`, `GlassTextInput`, `GlassPasswordInput`, `GlassNumberInput`, `GlassMarkdown` |
| Pickers and menus | `GlassDropdown`, `GlassComboBox`, `GlassMenu`, `GlassDatePicker`, `GlassColorPicker` |
| Popups and feedback | `GlassModal`, `GlassPopover`, `GlassToasts`, `GlassTooltip`, `GlassSpinner` |
| Containers and lists | `GlassPanel`, `GlassCollapsible`, `GlassSplitter`, `GlassScrollArea`, `GlassVirtualList`, `GlassTreeView`, `GlassTable` |
| Windows and fun | `GlassTitleBar`, `GlassLoupe`, a magnifying glass to drag around |

Shapes, images, canvases, hover areas, plain panels and plain text have no glass look. They are there under `Plain` names, such as `PlainRect` and `PlainImage`.

## The look

Glass has a theme of its own, apart from the one of `yoru`:

```rust,ignore
// light() is the default, and there are dark(), frosted() and clear()
GlobalGlassTheme::set_theme(GlassTheme::dark());

// the light one, with green sliders
GlobalGlassTheme::set_theme(
    GlassTheme::light().color(GlassColor::Accent.on(Widget::Slider), Color::hex(0x2F9E5B)),
);
```

Its colors change at once. Opacity, blur, shine, rim and shadow are taken when a widget is built. To change those later, restyle the widgets, many at once with [shared looks](../shared-looks.md).

Every widget also takes a `GlassStyle` of its own with `style`, and most handles with `set_style`:

```rust,ignore
let clear = GlassStyle {
    tint: Color::rgba(255, 255, 255, 30),
    radius: 12,
    ..GlassStyle::default()
};

GlassPanel::new(Size::Px(240.0), Size::Px(120.0))
    .style(clear)
    .build(ui, |_| {});
```

A `GlassStyle` has the colors of the parts too. One left `None` is the theme's:

```rust,ignore
let warm = GlassStyle {
    accent: Some(Color::hex(0xFF9F43)),
    text: Some(Color::hex(0x3A2A1A)),
    ..GlassStyle::default()
};

GlassSlider::new(240.0).style(warm).build(ui);
```

The colors are `text`, `faint`, `accent`, `on_accent`, `highlight`, `knob` and `track`.

A widget made of more than one piece of glass styles the others apart: `list_style` on a dropdown or combo box, `calendar_style` on a date picker and `button_style` on a title bar.

Those that give back a plain handle, or one of `yoru`, are changed through their type, as in `GlassPanel::set_style(ui, panel, warm)`. The text inputs, table, scroll area, virtual list, tree view, markdown, spinner, loupe, splitter and color picker do the same. Text is styled when it is built.

## Layers

Glass sees only the layers **below** its own. The widgets sit one layer above their parent, so they see what the parent drew. Widgets inside a `GlassPanel` or `GlassModal` are only tinted, with nothing behind them blurred: give one a higher `.layer(..)` to have that. Each layer with glass in it adds a render pass, so keep them few. See [Drawing with the GPU](../gpu-drawing.md).

## Trying it

The studio shows every widget live, with the code that builds it:

```sh
cargo run --release -p yoru-glass --example studio --features profile
```

The `basic` and `more` examples are smaller.
