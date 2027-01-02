# Markdown

`Markdown` draws formatted text from Markdown source. It is a widget of its own, made of `Text`, frames and stacks, so it wraps to its width, can be selected like any other text, and takes no special support from the core.

```rust,ignore
let source = "# Notes\n\nSome **bold** text and a [link](https://example.com).";

let notes = Markdown::new(source)
    .width(Size::Px(420.0))
    .on_link(|_, url| println!("open {url}"))
    .build(ui);

// replace the whole text
notes.set_source(ui, "# Notes\n\n- milk\n- eggs");
```

- **Supported:** headings 1 to 6, paragraphs, **bold**, *italic*, ~~strikethrough~~, `inline code`, links, fenced and indented code blocks, block quotes and alerts (`> [!NOTE]`, `TIP`, `IMPORTANT`, `WARNING`, `CAUTION`), ordered and unordered lists (nested, with `- [x]` tasks), definition lists, tables, footnotes, images and rules.
- **Tables** have columns of equal width.
- **Footnotes** are numbered as they are referred to, and listed at the end.
- **Images** show their description until `images` gives their pixels, see below.
- **Left out or as text:** front matter and HTML comments are left out, `<br>` breaks the line, and other HTML shows as text. Code is not highlighted.
- **Links** are underlined and colored. A click gives the address as written to `on_link`. Yoru does not open anything itself, so you decide what a link does.
- **It is as high as its text**, so put it in a `ScrollArea` for a long document. `set_source` replaces everything drawn.
- **Style:** `MarkdownStyle` has the colors, fonts, size, spacing and the code block look. Headings are scaled from `font_size`.

Yoru does not read files or fetch anything, so you give an image its pixels by the address written in the source. Where you return `None`, the description shows.

```rust,ignore
Markdown::new("![a cat](cat.png)")
    .images(|address| {
        // `load` is yours: it reads the file and decodes it to RGBA
        let (pixels, width, height) = load(address)?;

        Some(MarkdownImage {
            rgba: Arc::new(pixels),
            width,
            height,
        })
    })
    .build(ui);
```

An image is on a line of its own, at its own size, and smaller where that does not fit. It is asked for each time the Markdown is drawn again, so keep what is slow to decode. When one arrives later, as from the network, `page.set_images` draws it all again.

It is read with [`pulldown-cmark`](https://crates.io/crates/pulldown-cmark), behind the `markdown` feature, which is on by default. Turn default features off and keep `clipboard-image` and `icons` if you do not want the dependency:

```toml
yoru = { version = "0.2", default-features = false, features = ["clipboard-image", "icons"] }
```
