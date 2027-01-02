# Themes

Yoru does not come with a theme or a list of colors your app has to fill in. You add a color of your own to a window, and get a `ColorId` for it:

```rust
// a color of your own, used for the background
let canvas = ui.add_color(Color::hex(0x181A20));
ui.frame(Frame::new(Size::Fill, Size::Fill, canvas.color()));

// changing it later changes everything drawn in it
Button::new("Light", 100.0, 36.0)
    .on_click(move |ui| {
        let _ = ui.set_color(canvas, Color::hex(0xF4F4F6));
    })
    .build(ui);
```

`canvas.color()` goes wherever a color does: a style, a frame, a gradient, a span. `set_color` can be called at any time, and everything that has the color follows on the next frame. `None` goes back to the color it was added with. Each window has its own colors, and `remove_color` drops one. Both return `Result`, which is an error for a color that was removed.

A color for all windows is made without a `Ui`, once, and `set_global_colors` changes it everywhere. `set_color` goes over that for one window:

```rust,ignore
static CANVAS: LazyLock<ColorId> = LazyLock::new(|| ColorId::new(Color::hex(0x181A20)));

set_global_colors(ColorLayer::App, [(*CANVAS, Color::hex(0xF4F4F6))]);
```

Each call replaces what its layer had, so give all of them at once. The other layers belong to the themes. An id of `ui.add_color` only works in its window.

## The widgets' own

The default styles are made of built-in colors, named by `WidgetColor`. A color is set for all widgets, or for one kind of them:

```rust
let blue = Color::hex(0x4C8DFF);
let green = Color::hex(0x40C878);

// every accent is blue
let _ = ui.set_color(WidgetColor::Accent, blue);
// except on sliders
let _ = ui.set_color(WidgetColor::Accent.on(Widget::Slider), green);
```

## A theme for the whole app

`GlobalWidgetTheme` colors every window. `yoru-glass` has a theme of its own, `GlobalGlassTheme`. Yoru comes with its dark look and a white one, and you can make your own:

```rust
let green = Color::hex(0x2F9E5B);

// yoru's white theme
GlobalWidgetTheme::set_theme(WidgetTheme::light());

// the white theme, with green sliders
GlobalWidgetTheme::set_theme(
    WidgetTheme::light().color(WidgetColor::Accent.on(Widget::Slider), green),
);

// a theme of your own, from nothing
GlobalWidgetTheme::set_theme(
    WidgetTheme::new()
        .color(WidgetColor::Accent, Color::hex(0x4C8DFF))
        .color(WindowColor::Background, Color::hex(0x101820)),
);

// back to the dark one
GlobalWidgetTheme::set_theme(None);
```

Call it on the UI thread, before the app runs or from a handler. The theme belongs to that thread. `WindowColor::Background` is what shows where you draw nothing, and `WindowColor::ScrollBar` the scrollbar thumbs.

A color set this way is for one `WidgetColor`. `change_all` sets it for every kind of widget too, over what the theme had for single kinds:

```rust,ignore
let theme = WidgetTheme::light()
    .change_all(WidgetColor::Accent, Color::hex(0x2F9E5B))
    .change_all(WidgetColor::AccentHover, Color::hex(0x3CB371));

GlobalWidgetTheme::set_theme(theme);
```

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

A color can also stand for another: `ui.set_color(WidgetColor::Accent, brand.color())` keeps the widgets on your own `brand`. The `theme` example switches between dark and light.

What such a color stands for is only known to the window. To animate between two, use `ui.mix(from, to, t)` and not `Color::lerp`, and to read one, `ui.color(color)`. `canvas.color().alpha(90)` is the same color, more see-through.

A theme is about colors. To change radius, font or backdrop on widgets that are already built, use `set_style` on a handle, or [shared looks](../shared-looks.md) for many at once.

`color.lighten(0.2)` is the color a fifth of the way to white, and it follows the theme as well.
