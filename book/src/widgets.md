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

Widgets with moving parts return a **handle**. It holds the handles of the widget's parts, and has methods to change the widget later, such as `set_text`, `set_value` or `set_on_change`, without knowing what it is made of. Simple ones return the handle of their one element: `TextHandle` for `Text`, and `FrameHandle` for `Panel`, `Image` and the shapes. A handle is a `NodeId` with its kind in the type: every `Ui` method takes it, and `get_mut(ui)` changes its element.

## Options

Between `new` and `build` you can chain options. Common ones:

- `.at(Vec2::new(x, y))`: where it sits in its parent. Inside a row, column or grid, the layout places it and you do not need this.
- `.style(..)`: colors and sizes, such as `ButtonStyle { radius: 12, ..ButtonStyle::default() }`.
- `.backdrop(..)`: makes it [glass](widgets/images-and-shapes.md#backdrops), on widgets with a surface.
- `.on_click(..)`, `.on_change(..)`, `.on_hover(..)` and so on: what happens.

The default styles use an amber accent. `yoru::widgets::ACCENT`, `ACCENT_HOVER` and `ON_ACCENT` (the dark text that goes on it) are public, so your own styles can match.

## The widgets

| Chapter | Widgets |
|---|---|
| [Text](widgets/text.md) | `Text` |
| [Markdown](widgets/markdown.md) | `Markdown` |
| [Text input](widgets/text-input.md) | `TextInput`, `PasswordInput`, `NumberInput` |
| [Buttons and values](widgets/controls.md) | `Button`, `Checkbox`, `Toggle`, `RadioGroup`, `Slider`, `ProgressBar`, `ColorPicker` |
| [Pickers and menus](widgets/pickers.md) | `Dropdown`, `ComboBox`, `DatePicker`, `Menu`, `MenuBar` |
| [Feedback](widgets/feedback.md) | `Spinner`, `Tooltip`, `Toast` |
| [Containers](widgets/containers.md) | `Panel`, `ScrollArea`, `Splitter`, `Collapsible`, `Tabs`, `HoverArea` |
| [Popups](widgets/popups.md) | `Modal`, `Popover` |
| [Lists and tables](widgets/lists.md) | `VirtualList`, `TreeView`, `Table` |
| [Images and shapes](widgets/images-and-shapes.md) | `Image`, `Svg`, `Canvas`, `Rect`, `Circle`, `Ellipse`, `Triangle`, `Polygon`, `Star`, `Ring` |
| [Title bars](window-looks.md) | `TitleBar` |

All of them are built from the [four elements](custom-widgets.md) of `yoru-core` and use only its public API, so your own widgets can do the same things.

## Animations

The widgets of `yoru` animate: hover colors fade, checkmarks and radio dots grow in, toggles and progress bars slide, and lists, popups, tooltips, toasts and pages move into place. A widget's state changes at once, and the animation only plays up to it. To turn them off for every window:

```rust,ignore
GlobalWidgetTheme::set_animations(false);
```

One widget can go its own way with `animated`, which is on the builder of every widget listed above. It goes over the global switch:

```rust,ignore
// slower than the others, also when animations are off
Toggle::new().animated(Duration::from_millis(300)).build(ui);

// none for this one
Button::new("Save", 120.0, 36.0).animated(None).build(ui);
```

In [`Headless`](debugging.md), time only passes with `advance`, so call it before a screenshot to see where an animation ends.
