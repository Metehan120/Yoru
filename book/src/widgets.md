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

The default styles use an amber accent. `yoru::widgets::ACCENT`, `ACCENT_HOVER` and `ON_ACCENT` (the dark text that goes on it) are public, so your own styles can match or you can swap them in one place.

## The widgets

| Chapter | Widgets |
|---|---|
| [Text](widgets/text.md) | `Text`, `Markdown` |
| [Text input](widgets/text-input.md) | `TextInput`, `PasswordInput`, `NumberInput` |
| [Controls](widgets/controls.md) | `Button`, `Checkbox`, `Toggle`, `RadioGroup`, `Slider`, `ColorPicker`, `Dropdown`, `ComboBox`, `DatePicker`, `Menu`, `Tabs`, `ProgressBar`, `Spinner`, `Tooltip`, `Toast` |
| [Containers and lists](widgets/containers.md) | `Panel`, `ScrollArea`, `HoverArea`, `Splitter`, `Collapsible`, `Modal`, `Popover`, `VirtualList`, `Table` |
| [Images and shapes](widgets/images-and-shapes.md) | `Image`, `Canvas`, `Rect`, `Circle`, `Ellipse`, `Triangle`, `Polygon`, `Star`, `Ring` |

All of them are built from the [four elements](custom-widgets.md) of `yoru-core` and use only its public API, so your own widgets can do the same things.
