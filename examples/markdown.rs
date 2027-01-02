//! A `Markdown` in a scroll area. Run it as `cargo run --release --example markdown [file.md]`
//! to show a file of your own.

use std::sync::Arc;

use yoru::{
    App,
    utils::{Size, Vec2},
    widgets::{Markdown, MarkdownImage, ScrollArea},
};

const SAMPLE: &str = "# Markdown in Yoru

Text with **bold**, *italic*, ~~strikethrough~~, `inline code` and a [link](https://github.com/metehan120/yoru).

## Lists

- one
- two
  - nested
- [x] a task done
- [ ] a task to do

1. first
2. second

> A quote, set apart from the text around it.

```rust
fn main() {
    println!(\"hello\");
}
```

## Tables

| name | count |
|:-----|------:|
| milk |     2 |
| eggs |    12 |

## Alerts, terms and notes

> [!TIP]
> Alerts are written as on GitHub.

Yoru
: A GUI framework, this one.

A claim that wants a source[^1].

![a gradient, made by the example](gradient)

---

The end.

[^1]: And here it is.
";

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let source = match std::env::args().nth(1) {
        Some(path) => std::fs::read_to_string(path)?,
        None => SAMPLE.to_string(),
    };

    let mut app = App::new().set_app_title("markdown");
    app.setup(move |ui| {
        ScrollArea::new(Size::Fill, Size::Fill)
            .at(Vec2::ZERO)
            .build(ui, |ui| {
                Markdown::new(&source)
                    .width(Size::Px(640.0))
                    .at(Vec2::new(24.0, 24.0))
                    .on_link(|_, url| println!("link: {url}"))
                    // a real app would read and decode a file here
                    .images(|url| (url == "gradient").then(gradient))
                    .build(ui);
            });
    });
    app.run()
}

fn gradient() -> MarkdownImage {
    let (width, height) = (320u32, 120u32);
    let rgba = (0..height)
        .flat_map(|y| (0..width).map(move |x| (x, y)))
        .flat_map(|(x, y)| [(x * 255 / width) as u8, (y * 255 / height) as u8, 220, 255])
        .collect();
    MarkdownImage {
        rgba: Arc::new(rgba),
        width,
        height,
    }
}
