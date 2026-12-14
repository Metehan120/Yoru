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

A text wraps at words inside its box and is cut off outside it. `.width(..)` and `.height(..)` set the box, and `.align(..)` places the lines in it: `Left`, `Center`, `Right`, or `Justify`, which stretches every line of a paragraph but the last to the full width. `.wrap(Wrap::Glyph)` breaks between any two letters, and `Wrap::None` never breaks.

To cut a text short, `.max_lines(n)` shows at most `n` lines and ends the last in "…" if there is more, and `.ellipsis()` does the same at the last line that fits the box. Without a `.height(..)`, a text with `max_lines` is made that many lines high:

```rust,ignore
Text::new(&synopsis)
    .width(Size::Px(220.0))
    .max_lines(3)
    .build(ui);
```

A text is one line high unless set. `Size::Auto` sizes the box to the text instead: an `Auto` width is its widest line, unwrapped, and an `Auto` height is all of its lines, wrapped to its width. A `Fill` width with an `Auto` height wraps to the width the layout gives it, so a note in a column takes as many lines as it needs:

```rust,ignore
Text::new(&notes).height(Size::Auto).build(ui);
```

## Style

`.weight(Weight::SEMIBOLD)` picks how heavy the font is, from `THIN` to `BLACK`, and `.bold()` is `Weight::BOLD`. `.italic()`, `.underline()` and `.strikethrough()` do what they say. `.letter_spacing(px)` adds room after every letter, and `.line_height(1.5)` sets the distance between lines as a multiple of the font size, 1.25 by default. `.style(..)` sets all of it at once from a `text::Style`, which is also what the text's handlers change.

## Rich text

A text can mix colors, fonts and styles, one `Span` for each. A span can set its color, font, size, weight, italic, underline, strikethrough and a background, and what it leaves out follows the text:

```rust,ignore
let line = Text::rich([
    Span::new("error: ").color(Color::hex(0xE5484D)).bold(),
    Span::new("file not found").italic(),
    Span::new(" 404 ").font_size(12.0).background(Color::hex(0x3A1D1D)),
])
.build(ui);

Text::set_rich(ui, line, [Span::new("fixed")]);
```

### Links

`.link(..)` makes a span clickable, with a hand cursor over it. The text's `on_link` gets what the link holds, a URL or anything else that tells the spans apart:

```rust,ignore
Text::rich([
    Span::new("read the "),
    Span::new("changelog").underline().color(Color::hex(0x7AA2F7)).link("changelog"),
])
.on_link(|ui, link| open(ui, link))
.build(ui);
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
