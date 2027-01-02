<h1 align="center"><img src="website/img/logo.svg" alt="" width="44" align="absmiddle"> Yoru</h1>

<p align="center">A GPU-accelerated, cross-platform GUI framework in Rust.</p>

<p align="center">
  <a href="https://yoru-gui.dev/"><b>Website</b></a> &nbsp;·&nbsp;
  <a href="https://yoru-gui.dev/book/getting-started.html"><b>Get started</b></a> &nbsp;·&nbsp;
  <a href="https://crates.io/crates/yoru"><b>crates.io</b></a> &nbsp;·&nbsp;
  <a href="https://yoru-gui.dev/book/introduction.html"><b>Read the book</b></a> &nbsp;·&nbsp;
  <a href="ARCHITECTURE.md"><b>Architecture</b></a> &nbsp;·&nbsp;
  <a href="CONTRIBUTING.md"><b>Contribute</b></a>
</p>

You build the window once, in plain Rust, and Yoru keeps it as a tree of elements. From then on, any callback can change any part of it by id. There is no markup language, no view function that runs again and again, and no message type between your code and what is on screen. When nothing changes, nothing is drawn.

## Status

Yoru is at 0.2, and its API can still change.

- **Platforms:** Linux (Wayland and X11, with a Vulkan driver), Windows 11 and macOS. macOS support is new: it compiles, but has not been run on a Mac yet, so reports are welcome.
- **Accessibility:** widgets say nothing to screen readers by themselves. You can build the tree yourself with `Ui::access`, behind the `accessibility` feature, see [Screen readers](https://yoru-gui.dev/book/accessibility.html). Only Linux has been tried so far.
- **Dependencies:** windowing is a beta of [winit](https://github.com/rust-windowing/winit) (0.31), used for its Wayland drag and drop. Drawing is [wgpu](https://github.com/gfx-rs/wgpu), and text is shaped by [cosmic-text](https://github.com/pop-os/cosmic-text).

## Getting started

You need Rust 1.96 or newer. Yoru is on [crates.io](https://crates.io/crates/yoru), so add it to your `Cargo.toml`:

```toml
[dependencies]
yoru = "0.2"
```

A window with a label and a button:

```rust
use yoru::{
    App,
    utils::Vec2,
    widgets::{Button, Text},
};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut app = App::new().set_app_title("Counter");

    app.setup(|ui| {
        let status = Text::new("not clicked yet").at(Vec2::new(20.0, 20.0)).build(ui);

        let mut clicks = 0;
        Button::new("Click me", 200.0, 48.0)
            .at(Vec2::new(20.0, 60.0))
            .on_click(move |ui| {
                clicks += 1;
                status.set_text(ui, &format!("clicked {clicks} times"));
            })
            .build(ui);
    });

    app.run()
}
```

`setup` runs once. `.build(ui)` adds an element and returns its id, or a handle for widgets with more to change. The click handler gets `ui` again, and uses the label's id to change it. Yoru draws a new frame because something changed.

## The studio

The best way to see Yoru is to run the studio. Pick any widget to try it live, with the code that builds it beside it, ready to copy. A second tab has them all on one screen.

```sh
git clone https://github.com/Metehan120/Yoru
cd Yoru
cargo run --release --example studio
```

The source of each example is in [`examples/studio/code.rs`](examples/studio/code.rs). There is one for [glass](glass) too:

```sh
cargo run --release -p yoru-glass --example studio --features profile
```

It also runs without a window, with the `headless` feature, on by default: `Headless` takes clicks and keys, and saves a screenshot or prints the tree. See [Debugging](https://yoru-gui.dev/book/debugging.html).

## Documentation

The [website](https://yoru-gui.dev/) is the place to start for documentation, examples and widgets you can try in the browser.

- **[The book](https://yoru-gui.dev/book/introduction.html)** teaches Yoru from a first window to widgets, layout, input, animation and drawing with the GPU.
- **[The API reference](https://docs.rs/yoru)** has an example on most items. `cargo doc --open` builds the same offline.
- **[What is new](UPDATES.md)** in each version.
- **[Migrating from 0.1.2 to 0.2](MIGRATION.md)**: what no longer builds or behaves differently, with code before and after.
- **[ARCHITECTURE.md](ARCHITECTURE.md)** explains how it works inside, for people who want to change it.

## Benchmarks

Yoru is a middle ground: it keeps a tree, and you can still rebuild parts of it. A todo app with 36,000 rows, as CPU time per frame and memory:

| Test | Yoru | Iced | GPUI | egui |
|---|---|---|---|---|
| Scroll, virtual list | **0.27 ms**, 92 MiB | | 0.53 ms, 101 MiB | 0.41 ms, 94 MiB |
| Scroll, every row | **1.46 ms**, 223 MiB | 62 ms, 613 MiB | 591 ms, 1183 MiB | 149 ms, 486 MiB |
| Toggle, virtual list | 0.43 ms, 93 MiB | | 0.56 ms, 101 MiB | **0.42 ms**, 94 MiB |
| Rebuild every row | 71 ms, 224 MiB | **57 ms**, 613 MiB | 602 ms, 1192 MiB | 145 ms, 486 MiB |

One Linux machine, three runs each. [BENCHMARKS.md](BENCHMARKS.md) has the rest.

## Showcase

<table>
  <tr>
    <td width="360">
      <a href="https://github.com/Metehan120/zanui"><img src="website/img/yoru-home-dark.webp" alt="The home page of ZanUI"></a>
      <h3><a href="https://github.com/Metehan120/zanui">ZanUI</a></h3>
      <p>Anime and manga discovery, local library tracking and manga reading, powered by Yoru. The app Yoru was first developed for.</p>
    </td>
  </tr>
</table>

## Custom widgets should not be a luxury

The `liquid_glass` example recreates Apple's "Liquid Glass" look: a tab bar, search, menu, slider and magnifier that bend, blur and magnify whatever is under them, text and other glass included. It has no shader of its own. Each piece of glass is a few frames, and one of them has a backdrop:

```rust
Panel::new(Size::Px(320.0), Size::Px(64.0), Color::rgba(20, 20, 30, 90))
    .radius(32)
    .layer(5)
    .backdrop(Backdrop::blur(16.0).bend(1.0))
    .build(ui, |ui| {
        Text::new("glass").build(ui);
    });
```

With the frame rate uncapped, it runs at around 3,200 FPS on a Ryzen 5 5600X and an RX 6600 XT, for about 0.3 ms of CPU time per frame. Most of that is wgpu and the driver recording and submitting the frame: Yoru's own part, with the animations, layout and painting, is about 0.02 ms.

Most built-in widgets take a backdrop too, and an app that uses none does not pay for it.

```sh
cargo run --release --example liquid_glass
```

## How it works

**You own your data, Yoru owns the UI, and you write the line that connects them.** For a label that line is `set_text`. For a list it is `list.set_count`, or clearing the children and building them again.

Rows, columns and grids are closures that run once, and data that several callbacks use can live in the window:

```rust
app.setup(|ui| {
    let todos = ui.add_state(Vec::<String>::new());

    ui.stack(StackLayout::vertical(Size::Fill, Size::Fill).gap(8.0).padding(16.0), |ui| {
        let count = Text::new("nothing to do").build(ui);
        Button::new("Add", 120.0, 36.0)
            .on_click(move |ui| {
                let mut todos = todos.borrow_mut();
                todos.push("milk".to_string());
                count.set_text(ui, &format!("{} to do", todos.len()));
            })
            .build(ui);
    });
});
```

The design has a name, **F.R.A.M.E.**:

| | |
|---|---|
| **Framed** | Every element is a box with a size, offset, layer, rotation and clip, so one set of rules covers layout and input |
| **Retained** | The tree stays between frames, and an app that is not changing sleeps |
| **Adaptive** | Sizes are `Px`, `Fill`, `Percent` or `Auto`, and grids wrap to the width they get |
| **Mutable** | Any callback can change any element by its `Copy` id, in place |
| **Elements** | Everything is made of four: `Frame`, `RawText`, `StackLayout` and `GridLayout`. The built-in widgets use the same public API you do |

## Features

- **Widgets:** buttons, checkboxes, toggles, radio groups, dropdowns, searchable combo boxes, date pickers, number fields, sliders, color pickers, progress bars, spinners, tabs, tooltips, toasts, menus and a menu bar, popovers, modals, collapsibles, splitters, tables, tree views, scroll areas, a title bar and, with the `svg` feature, SVG pictures
- **Looks:** a style per widget, changed later through its handle, and shared looks that change many frames, texts and widgets at once
- **Text input:** single and multi-line, passwords, selection, clipboard, undo and redo, and input methods for CJK
- **Text:** wrapping, rich spans, links, right-to-left and mixed scripts, emoji, custom fonts, and selection across several texts
- **Long lists:** `VirtualList` builds only the rows near the view, and rows can differ in height. `Table` adds columns to sort and resize
- **Drawing:** rounded corners, clips that follow them, borders, gradients, shadows, shapes, rotation, images, and backdrops that blur and bend what is behind
- **Your own GPU work:** show a wgpu texture, or draw into a `Canvas`
- **System tray:** an icon with a menu, hiding the window, and running on in the background when it is closed
- **Windows:** several at once, sharing one GPU device, with or without decorations, see-through and blurred where the desktop allows it, always on top or bottom, title bars of your own, HiDPI, zoom, and the light or dark theme of the system
- **Input:** click, hover, drag, wheel, pinch, touchpad, key and focus handlers on elements, touchpad scrolling that glides on, shortcuts for the whole window, drag and drop inside the window and out to other apps, and file drop
- **Time:** timers, eased animations, and hooks that run on every frame drawn
- **Threads:** send messages from any thread to a handler on the UI thread
- **Debugging:** `DebugApp` has an overlay (F12) with element bounds and what the pointer would hit

| Cargo feature | Default | What it adds |
|---|---|---|
| `icons` | yes | 170 [Lucide](https://lucide.dev) icons, drawn as text |
| `markdown` | yes | The `Markdown` widget |
| `svg` | no | The `Svg` widget |
| `tray` | no | An icon with a menu in the system tray |
| `clipboard-image` | yes | Images on the clipboard |
| `thread-pool` | no | Image uploads on a thread of their own |
| `accessibility` | no | A screen reader tree you build yourself |
| `headless` | yes | Screenshots, input and the tree of a UI without a window |
| `profile` | no | The CPU time of each part of a frame, and the GPU time of all of it |

If you want none of the widgets, depend on `yoru-core`, from the same repository. `yoru` re-exports its types, so the two work together.

## Is it for you?

| | What you write | When your data changes |
|---|---|---|
| **Yoru** | A tree, built once, in Rust | Your callback edits the elements |
| [egui](https://github.com/emilk/egui) | UI code that runs for every frame drawn | The next frame reads the new data |
| [iced](https://github.com/iced-rs/iced) | State, messages, `update` and `view` | `view` describes the UI again |
| [Slint](https://github.com/slint-ui/slint) | Markup in its own language | Bindings update what depends on it |
| Qt Widgets, GTK, the DOM | A tree of objects | Your code edits the objects |

A tree you change in place is an old idea. What Yoru adds is that wiring two widgets together is only capturing an id, and that per-frame code, such as a game or a spring, runs on the same tree.

The price is that keeping the UI in step with your data is your job. In return, you decide what changes and when, and nothing runs behind your back to work it out.

Yoru does not restrict you to that. If you want reactive widgets, which update themselves when your data changes, you can build them on top: the built-in widgets use only the public API, so yours can do everything they do. The [trade-offs](https://yoru-gui.dev/book/contributing/limits.html) behind the design are in the book.

## Examples

Clone the repository and run one with `cargo run --release --example <name>`:

| Example | What it shows |
|---|---|
| `studio` | **Start here.** Every widget, live and with its code, frame times, and a switch to the white theme |
| `todo` | A todo app. Pass `36k` or `250k` for a very long list |
| `table` | 100,000 rows to sort, select and resize the columns of |
| `round_clip` | What a rounded clip cuts: texts, images, rotated and nested boxes |
| `editor` | A small code editor with highlighting, undo, and open and save |
| `windows` | Several windows that send each other messages |
| `duel` | **Lantern Duel**, a card battle against the computer: a fanned hand, dragging, springs and sparks, all from Yoru's public API |
| `screen_reader` | A screen reader tree built by hand, with `--features accessibility` |
| `theme` | Yoru's white theme, with a switch back to the dark one |
| `shared_looks` | One switch that changes frames, texts, buttons and a layout gap |
| `app_shell` | A menu bar with shortcuts, a tree and SVG icons, with `--features svg` |
| `drag_and_drop` | Cards dragged between boxes, text and files dragged out to other apps, and files dropped in |
| `tray` | An app that stays in the system tray when closed, with `--features tray` |
| `liquid_glass` | Apple's "Liquid Glass" look, bending what is behind it, with no shader of its own |
| `bad_apple` | A video where every pixel is a `Frame`, as a stress test. Needs `ffmpeg` and a video: `-- bad_apple.mp4 [columns]` |

The [book](https://yoru-gui.dev/book/examples.html) covers the others, and [`apps/yoru-media-player`](apps/yoru-media-player) is a video player demo that keeps frames on the GPU from decoder to screen.

## Glass and themes

[`yoru-glass`](glass) has the widgets again as glass: see-through, blurred and bent, with animations of their own.

Colors are themed for the whole app, with a white theme to start from, or for one window, or one kind of widget:

```rust,ignore
GlobalWidgetTheme::set_theme(WidgetTheme::light());
let _ = ui.set_color(WidgetColor::Accent.on(Widget::Slider), Color::hex(0x40C878));
```

A [shared look](book/src/shared-looks.md) changes what several things have in common, such as radius or backdrop: frames, texts, widgets, or anything a closure applies.

```rust,ignore
// frames and texts of your own
let card = ui.create_shared();
card.attach(ui, sidebar)?;
card.attach(ui, heading)?;
card.set_backdrop(ui, Backdrop::blur(14.0))?;
card.set_style_text(ui, title_style)?;

// widgets
let buttons = ui.create_shared();
buttons.attach_widget(ui, &save)?;
buttons.attach_widget(ui, &cancel)?;
buttons.set_value(ui, ButtonStyle { radius: 12, ..ButtonStyle::default() })?;
```

## AI use

Yoru is built together with AI. The widgets and examples are written by AI, and much of the renderer is AI-assisted and audited by me. Architecture, design direction, testing and benchmarking are mine. AI-assisted contributions are welcome on the terms in [CONTRIBUTING.md](CONTRIBUTING.md).

## License

[MIT](LICENSE)
