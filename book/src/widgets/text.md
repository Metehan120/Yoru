# Text

```rust,ignore
let title = Text::new("Merhaba, 世界 👋")
    .font_size(28.0)
    .bold()
    .color(Color::hex(0xFFFFFF))
    .build(ui);

Text::set_text(ui, title, "Changed");
```

Text is shaped with cosmic-text, so Turkish, CJK, emoji and right-to-left scripts work.

## Wrapping and alignment

A text wraps at words inside its box and is cut off outside it. `.width(..)` and `.height(..)` set the box, and `.align(TextAlign::Center)` or `.centered(true)` places the lines in it.

## Rich text

A text can mix colors, fonts and styles, one `Span` for each:

```rust,ignore
let line = Text::rich([
    Span::new("error: ").color(Color::hex(0xE5484D)).bold(),
    Span::new("file not found").italic(),
])
.build(ui);

Text::set_rich(ui, line, [Span::new("fixed")]);
```

## Selecting and copying

A `Text` can be selected with the mouse and copied: a double click takes a word, a triple click a block. `.selectable(false)` turns that off. `.selection_color(..)` changes the highlight, and `ui.selected_text()` reads it.

## Fonts

`Font` is `SansSerif`, `Serif`, `Monospace`, a font by name, or `Default`. You can set one per text, change what `Default` means for the app, or load your own files:

```rust,ignore
if let Some(font) = ui.load_font(std::fs::read("assets/Inter.ttf").unwrap_or_default()) {
    ui.set_default_font(font);
}
Text::new("in the new font").build(ui);
```

## Measuring

`ui.text_width` and `ui.text_layout` shape a text without showing it, for placing things around it. A layout knows where each line, caret position and selection rect is. Both return `None` before the window exists.
