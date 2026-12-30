# Widgets

The widgets are in the `yoru` crate, as `yoru::widgets`. (The core, `yoru-core`, has none, so it can be used with a different set.) A widget is a builder. It is made in two steps: `Widget::new(..)` describes it, and `.build(ui)` adds it to the window and gives back something to change it with.

```rust,ignore
let volume = Slider::new(240.0).value(0.8).build(ui);

Button::new("Mute", 120.0, 36.0)
    .at(Vec2::new(0.0, 40.0))
    .on_click(move |ui| volume.set_value(ui, 0.0))
    .build(ui);
```

## Handles and ids

Widgets with moving parts return a **handle**. It holds the ids of the widget's parts, and has methods to change the widget later, such as `set_text`, `set_value` or `set_on_change`, without knowing what it is made of. Simple ones, such as `Text`, `Panel`, `Image` and the shapes, return the `NodeId` itself.

## Options

Between `new` and `build` you can chain options. Common ones:

- `.at(Vec2::new(x, y))`: where it sits in its parent. Inside a row, column or grid, the layout places it and you do not need this.
- `.style(..)`: colors and sizes, such as `ButtonStyle { radius: 12, ..ButtonStyle::default() }`.
- `.backdrop(..)`: makes it [glass](widgets/images-and-shapes.md#backdrops), on widgets with a surface.
- `.on_click(..)`, `.on_change(..)`, `.on_hover(..)` and so on: what happens.

The default styles use an amber accent. `yoru::widgets::ACCENT`, `ACCENT_HOVER` and `ON_ACCENT` (the dark text that goes on it) are public, so your own styles can match.

## Themes

Yoru does not come with a theme or a list of colors your app has to fill in. A `Color` can be a **variable** instead: an id of yours, with the color to use until the window is given one.

```rust
enum Paint {
    Canvas,
    Danger,
}
const CANVAS: Color = Color::var(Paint::Canvas as u32, Color::hex(0x181A20));
const DANGER: Color = Color::var(Paint::Danger as u32, Color::hex(0xE5484D));

fn light(ui: &mut Ui) {
    ui.set_color(Paint::Canvas as u32, Color::hex(0xF4F4F6));
    ui.set_color(Paint::Danger as u32, Color::hex(0xC62A2F));
}
```

`CANVAS` goes wherever a color does: a style, a frame, a gradient, a span. `set_color` can be called at setup or at any time after, and everything that has the variable follows on the next frame. `None` goes back to the color it came with. Each window has its own.

### The widgets' own

The default styles are made of such variables, with the ids in `WidgetColor`. A color is set for all widgets, or for one kind of them:

```rust
// everything that is amber is blue
ui.set_color(WidgetColor::Accent, Color::hex(0x4C8DFF));
// but sliders are green, whatever the others are
ui.set_color(WidgetColor::Accent.on(Widget::Slider), Color::hex(0x40C878));
```

### A theme for the whole app

`GlobalWidgetTheme` colors every window. `yoru-glass` has a theme of its own, `GlobalGlassTheme`. Yoru comes with its dark look and a white one, and you can make your own:

```rust
// yoru's white theme
GlobalWidgetTheme::set_theme(WidgetTheme::light());
// the same with green sliders
GlobalWidgetTheme::set_theme(
    WidgetTheme::light().color(WidgetColor::Accent.on(Widget::Slider), Color::hex(0x2F9E5B)),
);
// your own, from nothing
GlobalWidgetTheme::set_theme(
    WidgetTheme::new()
        .color(WidgetColor::Accent, Color::hex(0x4C8DFF))
        .color(WindowColor::Background, Color::hex(0x101820)),
);
// back to the dark one
GlobalWidgetTheme::set_theme(None);
```

Call it on the UI thread, before the app runs or from a handler. `WindowColor::Background` is what shows where you draw nothing, and `WindowColor::ScrollBar` the scrollbar thumbs.

What is drawn is the first of these that is there:

1. the `style` you gave that one widget
2. the color for its kind, `WidgetColor::Accent.on(Widget::Slider)`
3. the color for all, `WidgetColor::Accent`
4. the shade the default style comes with

For 2 and 3, `ui.set_color` of a window goes over the global theme.

| Color | What it is for |
|---|---|
| `Accent`, `AccentHover`, `OnAccent` | what is selected, filled or focused, and what is written on it |
| `Text`, `Faint`, `Disabled`, `Link` | text |
| `Surface`, `SurfaceHover` | fields, boxes, tabs and rows |
| `Card`, `Stripe`, `Selected` | popups, lists and tables |
| `Border` | edges and dividers |
| `Track`, `Knob` | sliders, toggles and progress bars |
| `Highlight` | over a `HoverArea`, so keep it see-through |

Shadows and the dark behind a `Modal` are plain colors, set with the style.

A variable can also stand for another: `ui.set_color(WidgetColor::Accent, BRAND)` keeps the widgets on your own `BRAND`. The `theme` example switches between dark and light.

What a variable stands for is only known to the window. To animate between two, use `ui.mix(from, to, t)` and not `Color::lerp`, and to read one, `ui.color(color)`. `CANVAS.alpha(90)` is the same variable, more see-through. A library should start its ids high, as `WidgetColor` does at `1 << 20`.

## The widgets

| Chapter | Widgets |
|---|---|
| [Text](widgets/text.md) | `Text`, `Markdown` |
| [Text input](widgets/text-input.md) | `TextInput`, `PasswordInput`, `NumberInput` |
| [Controls](widgets/controls.md) | `Button`, `Checkbox`, `Toggle`, `RadioGroup`, `Slider`, `ColorPicker`, `Dropdown`, `ComboBox`, `DatePicker`, `Menu`, `Tabs`, `ProgressBar`, `Spinner`, `Tooltip`, `Toast` |
| [Containers and lists](widgets/containers.md) | `Panel`, `ScrollArea`, `HoverArea`, `Splitter`, `Collapsible`, `Modal`, `Popover`, `VirtualList`, `Table` |
| [Images and shapes](widgets/images-and-shapes.md) | `Image`, `Canvas`, `Rect`, `Circle`, `Ellipse`, `Triangle`, `Polygon`, `Star`, `Ring` |

All of them are built from the [four elements](custom-widgets.md) of `yoru-core` and use only its public API, so your own widgets can do the same things.
