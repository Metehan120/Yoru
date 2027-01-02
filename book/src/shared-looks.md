# Shared looks

A shared look is something that several things have in common: frames and texts, widgets, or anything else a closure applies. You attach them to it, and a change reaches each one:

```rust,ignore
let card = ui.create_shared();
card.set_backdrop(ui, Backdrop::blur(14.0))?;
card.attach(ui, sidebar)?;
card.attach(ui, toolbar)?;

// both change
card.set_backdrop(ui, Backdrop::blur(28.0))?;
```

A `Shared` is `Copy` and belongs to its window. Painting does not look anything up: only a change does work, and only on what is attached.

## Frames and texts

| Set with | Goes into |
|---|---|
| `set_style_frame(ui, frame::Style)` | frames: color, gradient, radius, shape, border and shadow |
| `set_stops(ui, ..)` | frames: the colors in the middle of the gradient |
| `set_backdrop(ui, ..)` | frames |
| `set_style_text(ui, text::Style)` | texts |
| `set_cursor(ui, ..)` | both |

A part that was never set is left as the element has it. `set_style_frame` replaces the whole style, so a shape or a gradient of the element goes too.

## Widgets

A widget works out its own colors, such as under the mouse, so writing into its frames would not last. Attach its handle instead, and give the style of its kind to `set_value`:

```rust,ignore
let sliders = ui.create_shared();
sliders.attach_widget(ui, &volume)?;
sliders.attach_widget(ui, &balance)?;

sliders.set_value(ui, SliderStyle { knob_radius: Some(4), ..SliderStyle::default() })?;
```

Handles of `yoru` take their own style, and those of [glass](widgets/glass.md) widgets a `GlassStyle`. Some glass widgets give back a handle of `yoru`, as `GlassTextInput` does, and a glass panel is a plain frame. Wrap those in `AsGlass` to give them a `GlassStyle`:

```rust,ignore
fields.attach_widget(ui, &AsGlass(name))?;
```

A widget of your own can be attached once it implements `Styled`.

## Any value

`set_value` takes any type, and `attach_with` runs a closure with it, now and on every change. The closure lives as long as the node it is attached to:

```rust,ignore
let spacing = ui.create_shared();
spacing.attach_with(ui, row, move |ui, &gap: &f32| {
    if let Some(mut stack) = ui.stack_mut(row) {
        stack.gap = gap;
    }
})?;

spacing.set_value(ui, 16.0_f32)?;
```

## Letting go

`detach` lets go of one element, and `ui.remove_shared` of the look. Both leave what was attached as it looks. Removed elements drop out by themselves.

## Shared looks or colors

Use a [color variable](widgets/themes.md) for a color: it goes anywhere a color does and changes with one call. Use a shared look for the rest, such as radius, border width, font, shadow and backdrop.
