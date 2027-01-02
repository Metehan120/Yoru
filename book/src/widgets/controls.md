# Buttons and values

## Button

```rust,ignore
let status = Text::new("Not saved").build(ui);

Button::new("Save", 120.0, 36.0)
    .at(Vec2::new(0.0, 30.0))
    .on_click(move |ui| status.set_text(ui, "Saved"))
    .build(ui);
```

`.hover_border(color)` gives the border another color under the mouse, next to the `hover` of its style.

## Checkbox and Toggle

```rust,ignore
let wrap = Checkbox::new("Wrap lines", 160.0)
    .checked(true)
    .on_change(|_, checked| println!("{checked}"))
    .build(ui);

let dark = Toggle::new()
    .at(Vec2::new(0.0, 40.0))
    .animated(Duration::from_millis(120))
    .on_change(|_, on| println!("{on}"))
    .build(ui);

// the handles change them later, here from a button
Button::new("Reset", 100.0, 36.0)
    .at(Vec2::new(0.0, 80.0))
    .on_click(move |ui| {
        wrap.set_checked(ui, false);
        dark.set_on(ui, false);
    })
    .build(ui);
```

The knob slides by default, and `animated` sets how long it takes. See [Animations](../widgets.md#animations) to turn them off.

## Slider and ProgressBar

Values go from 0 to 1:

```rust,ignore
let progress = ProgressBar::new(240.0).value(0.25).build(ui);

// the bar follows the slider
Slider::new(240.0)
    .at(Vec2::new(0.0, 24.0))
    .value(0.25)
    .on_change(move |ui, value| progress.set(ui, value))
    .build(ui);
```

For work that cannot tell how far it is, a part of a progress bar runs across it, until the next `set`:

```rust,ignore
let bar = ProgressBar::new(240.0).indeterminate(true).build(ui);

// once it is known
bar.set(ui, 0.25);
// and back
bar.set_indeterminate(ui);
```

`GlassProgressBar` does the same.

## RadioGroup

Round options, one under the other, of which one is chosen by clicking it:

```rust,ignore
RadioGroup::new(["Small", "Medium", "Large"], 200.0)
    .selected(1) // Medium
    .on_change(|_, index| println!("picked {index}"))
    .build(ui);
```

Nothing is selected until the user clicks or you call `.selected(..)`. `set_text` renames one option, and `set_style` changes colors and sizes.

## ColorPicker

A square for the saturation and brightness, a bar for the hue, and a field for the hex code:

```rust,ignore
ColorPicker::new(240.0)
    .value(Color::hex(0xFFB454))
    .on_change(|_, color| println!("{:?}", color.get_color()))
    .build(ui);
```

Colors are opaque and an alpha you pass in is ignored, unless you add `.alpha(true)`: that shows a bar for how see-through the color is, and the field takes `#RRGGBBAA`. The knobs stick out by half their size at the edges, so leave them some room inside anything that clips. To open it from a button, put it in a [`Popover`](popups.md#popover).
