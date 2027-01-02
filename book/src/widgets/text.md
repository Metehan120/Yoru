# Text

```rust,ignore
let title = Text::new("Merhaba, 世界 👋")
    .font_size(28.0)
    .bold()
    .color(Color::WHITE)
    .build(ui);

title.set_text(ui, "Changed");
```

Text is shaped with cosmic-text, so Turkish, CJK, emoji and right-to-left scripts work.

## Wrapping and alignment

A text wraps at words inside its box and is cut off outside it. `.width(..)` and `.height(..)` set the box, and `.align(..)` places the lines in it: `Left`, `Center`, `Right`, or `Justify`, which stretches every line of a paragraph but the last to the full width. `.wrap(Wrap::Glyph)` breaks between any two letters, and `Wrap::None` never breaks.

To cut a text short, `.max_lines(n)` shows at most `n` lines and ends the last in "…" if there is more, and `.ellipsis()` does the same at the last line that fits the box. Without a `.height(..)`, a text with `max_lines` is made that many lines high:

```rust,ignore
// three lines at most, 220 wide
Text::new(&synopsis)
    .width(Size::Px(220.0))
    .max_lines(3)
    .build(ui);
```

A text is one line high unless set. `Size::Auto` sizes the box to the text instead: an `Auto` width is its widest line, unwrapped, and an `Auto` height is all of its lines, wrapped to its width. A `Fill` width with an `Auto` height wraps to the width the layout gives it, so a note in a column takes as many lines as it needs:

```rust,ignore
// as high as its lines
Text::new(&notes).height(Size::Auto).build(ui);
```

## Style

`.weight(Weight::SEMIBOLD)` picks how heavy the font is, from `THIN` to `BLACK`, and `.bold()` is `Weight::BOLD`. `.italic()`, `.underline()` and `.strikethrough()` do what they say. `.letter_spacing(px)` adds room after every letter, and `.line_height(1.5)` sets the distance between lines as a multiple of the font size, 1.25 by default. `.style(..)` sets all of it at once from a `text::Style`, which is also what the text's handlers change.

## Rich text

A text can mix colors, fonts and styles, one `Span` for each. A span can set its color, font, size, weight, italic, underline, strikethrough and a background, and what it leaves out follows the text:

```rust,ignore
let red = Color::hex(0xE5484D);

let line = Text::rich([
    Span::new("error: ").color(red).bold(),
    Span::new("file not found").italic(),
])
.build(ui);

line.set_rich(ui, [Span::new("fixed")]);
```

### Links

`.link(..)` makes a span clickable, with a hand cursor over it. The text's `on_link` gets what the link holds, a URL or anything else that tells the spans apart:

```rust,ignore
let link = Span::new("changelog")
    .underline()
    .color(Color::hex(0x7AA2F7))
    .link("https://example.com/changelog");

Text::rich([Span::new("read the "), link])
    .on_link(|_, url| println!("open {url}"))
    .build(ui);
```

## Icons

Yoru comes with 170 common icons from [Lucide](https://lucide.dev/icons), as the `Icon` enum. They are drawn as text, so they take a text's color, handlers and animations, and stay sharp at any size:

```rust,ignore
// on its own
Text::icon(Icon::Search, 20.0).color(Color::WHITE).build(ui);

// inside a line
Text::rich([Span::icon(Icon::Star), Span::new(" 4.8")]).build(ui);

// on a button
let play = Button::new("Play", 100.0, 36.0).icon(Icon::Play).build(ui);
play.set_icon(ui, Icon::Pause);
```

A `Button` with an empty label shows its icon alone. `Icon::ALL` lists them, and the `icons` example shows them with their names. They add 58 KB and are behind the `icons` feature, which is on by default. If your app ships them, include Lucide's license, `core/assets/icons/LICENSE`.

## Selecting and copying

A `Text` can be selected with the mouse and copied: a double click takes a word, a triple click a block. `.selectable(false)` turns that off. `.selection_color(..)` changes the highlight, and `ui.selected_text()` reads it.

Selecting can go on from one text into the next. To keep it inside one text:

```rust,ignore
ui.set_global_select(false);
```

## Fonts

`Font` is `SansSerif`, `Serif`, `Monospace`, a font by name, or `Default`. You can set one per text, change what `Default` means for the app, or load your own files:

```rust,ignore
if let Ok(file) = std::fs::read("assets/Inter.ttf")
    && let Some(font) = ui.load_font(file)
{
    ui.set_default_font(font);
}

Text::new("in the new font").build(ui);
```

## Measuring

`ui.text_width` and `ui.text_layout` shape a text without showing it, for placing things around it. A layout knows where each line, caret position and selection rect is. Both return `None` before the window exists.
