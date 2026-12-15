//! A `Markdown` in a scroll area. Run it as `cargo run --release --example markdown [file.md]`
//! to show a file of your own.

use yoru::{
    App,
    utils::{Size, Vec2},
    widgets::{Markdown, ScrollArea},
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

---

The end.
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
                    .build(ui);
            });
    });
    app.run()
}
