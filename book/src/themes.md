# Themes

A theme is the style of every widget plus the window's background. Give one at start, or change it from any callback while the app runs.

```rust,ignore
use yoru::{App, Palette, Theme, utils::Color, widgets::Button};

let mut app = App::new();
app.set_theme(Theme::light());

app.setup(|ui| {
    Button::new("Dark", 120.0, 36.0)
        .on_click(|ui| ui.set_theme(Theme::dark()))
        .build(ui);
});
```

`Theme::dark()` is what an app looks like without a theme.

## Your own colours

A `Palette` is a handful of colours, a corner radius and a font. Every widget's style is made from it, and any single field can still be changed afterwards.

```rust,ignore
let mut theme = Theme::new(Palette {
    accent: Color::hex(0x00A884),
    ..Palette::dark()
});
theme.button.radius = 20;
ui.set_theme(theme);
```

| Palette field | Used for |
|---|---|
| `background` | the window behind everything |
| `surface` | fields, boxes, lists, tooltips |
| `hover` | a surface under the mouse |
| `accent` | buttons and everything switched on |
| `text` | text and the text input caret |
| `muted` | placeholders and tabs that are not open |
| `border` | edges, and the tracks of sliders, toggles and progress bars |
| `radius`, `font` | corners and text of the widgets |

Text on the accent colour is black or white, whichever reads better.

## What follows

- A widget built **without** `.style(..)` follows the theme. One built with it keeps its own.
- `set_style` on a handle also stops that widget from following.
- A `Text` follows for its colour, font and selection colour, each only if you did not set it.
- A theme applies to all windows.

To build on the theme and keep following it, don't copy a style into `.style(..)`. Change the theme itself, as `theme.button.radius` above.

Switching closes an open dropdown list. The rows of a `VirtualList` are yours, so they follow only as far as what is in them does.

## Your own elements

Frames and shapes take the colours you give them. `themed` runs a closure now and again on every change, for as long as its owner is there:

```rust,ignore
let card = ui.frame(Frame::new(Size::Px(200.0), Size::Px(80.0), Color::hex(0)));
ui.themed(card, move |ui, theme| {
    if let Some(mut frame) = ui.frame_mut(card) {
        frame.style.color = theme.dropdown.list;
    }
});
```

It runs after the widgets have taken the new theme, so what it changes on a widget stays. A custom widget does the same inside its `build`, and its users get themes for free.
