# Yoru

A small GPU-accelerated GUI framework in Rust, retained from the ground up with immediate-style capabilities.

## Lantern Duel

A playable card battle against the computer, built with nothing but Yoru's public API:

```sh
cargo run --release --example duel
```

A fanned hand that lifts under the pointer, cards that tilt as you drag them, attack lunges, screen shake, spell sparks and floating damage numbers, all out of frames, text and springs in a draw hook. Drag cards up to play them, drag a creature onto an enemy to attack, and put their lantern out before they put out yours.

The whole game is about 1,600 lines ([`examples/duel`](examples/duel)), with the rules kept apart from the UI and tested on their own.

## Features

**Drawing and layout**

- Frames with rounded corners (each its own radius), borders, multi-stop linear gradients and drop shadows, as rects, circles, ellipses, triangles, polygons, stars, rings and pie slices, drawn with SDF instancing
- `Fill`, `Px`, `Percent` and `Auto` (as big as the content) sizing
- Vertical, horizontal and grid layouts with gaps and padding, which can scroll and clip; rows and columns also align and justify their children, and grids wrap to fit by minimum cell width or use a fixed column count
- Text with alignment and wrapping (shaped with cosmic-text, Turkish, CJK and emoji work), bold, italic and rich text with per-span color and font
- Right-to-left and mixed-direction text, with carets, selection and clicking that follow it (layouts are not mirrored)
- Fonts per text or widget style (sans-serif, serif, monospace or by name), an app-wide default, and your own font files with `ui.load_font`
- Images with stretch, cover and contain fitting, source rects, tint and pixelated scaling, batched through a texture atlas, freed when their node is removed or their pixels replaced (or by hand with `ui.load_texture` and `ui.unload_texture`)
- Scroll areas on one or both axes (`scrollable`, `scrollable_x`) with clipping and draggable scrollbars; Shift and the wheel scrolls sideways
- Multiple windows (`ui.open_window`, `ui.in_window`, `ui.close_window`), each with its own tree and a shared GPU device; closing the main one quits
- Rotation on any element, which carries its children, clipping and input along
- Automatic layering: children draw above their parents (raise one further with `.layer(n)`), and visibility toggles on every element
- HiDPI: sizes and input are in logical pixels and follow the display scale, with text and edges drawn at full resolution (`ui.scale_factor()` for sizing images)

**Widgets**, each configurable, with nothing hard-coded

- Basics: `Text`, `Rect`, `Circle`, `Ellipse`, `Triangle`, `Polygon`, `Star`, `Ring`, `Image`, `Panel` (a frame that takes children) and `ScrollArea` (a column or row that scrolls)
- Controls: `Button`, `Checkbox`, `Toggle`, `Dropdown`, `Slider`, `ProgressBar`, `Tabs` and `HoverArea`, plus a `Tooltip` for any frame or text; any frame can block input to what is behind it (`block_input`), for popups and modals
- `VirtualList`: builds only the visible rows, which can differ in height, and follows the window size
- `TextInput`: single or multi-line, selection, word jumps, copy/cut/paste, IME composition for CJK and alignment, with `PasswordInput` for passwords; combined emoji and accents are edited as one character
- `Text` can be selected and copied unless `.selectable(false)`; double click takes a word, triple click everything up to the blank lines around it

**Input and updates**

- Click, hover, leave, move, drag, wheel, key, focus and blur callbacks that can edit any other element by `NodeId`
- `Text`, `Panel`, `Image` and the shapes take `on_hover`, `on_leave`, `on_move`, `on_drag` and `on_wheel` as builders
- Raw mouse input on every widget (`on_mouse`) and on raw frames and text (`set_on_mouse`): every button, moves and both wheel axes
- Window-wide `ui.on_keyboard_event` and `ui.on_mouse_event`, whatever is focused or under the cursor
- Clicking focuses text inputs (and anything marked `focus_on_click`, which widgets can be, with `on_key` for its key events); everything else with a key handler is focused from code with `ui.focus`, `ui.blur` and `ui.focused`, and Escape unfocuses (unless `stay_focused_on_escape`)
- Mouse cursors: clickable widgets show a hand and text shows an I-beam
- Timed tasks on the UI thread that sleep without a thread and go away with their node
- Animations (`ui.animate(id, duration, Ease::Out, |ui, id, t| ..)`) that run once per frame, stop with `ui.cancel` and go away with their node, with `lerp` on `Color` and `Vec2`
- Draw hooks (`ui.add_on_draw`), per-node `on_update` handlers, and `on_resize` for reacting to the window size
- Waking the UI from other threads
- A close handler that can keep the window open (`ui.on_close`), and `ui.close()`
- Window focus (`ui.on_window_focus`) and dropped files (`ui.on_file_drop`, not on Wayland, since winit does not support it there)
- Adding and removing elements at runtime
- Redraws only when needed
- Frame profiling behind the `profile` feature: CPU time per stage (average, 1% low and max), printed on exit and read with `ui.get_recordings()`; without it nothing is compiled in
- A missing display or GPU is an error from `app.run()`, not a panic
- Configurable present mode and frame latency (`WgpuConfig`), and window size, minimum size, resizable and the app id (`set_app_id`, for the taskbar) in the app builder

## Architecture

Yoru is built on **F.R.A.M.E.** architecture (named by me shush)

- **Framed**: every element has a frame, a box with size, offset, layer and clip, which is what gets laid out and hit-tested
- **Retained**: a tree of nodes that keeps its sizes until something changes, skips what is off screen, and draws an idle frame from the last frame's cached layers
- **Adaptive**: `Fill`, `Px`, `Percent` and `Auto` sizing, grids that wrap to the width, `on_resize`, and lists that follow the window
- **Mutable**: widgets return handles with mutators (`set_text`, `set_style`, `set_on_click`...), so callbacks change a widget without knowing its parts
- **Elements**: everything is built from a small set of elements (frames, texts and layouts), and widgets are made of those

On a Ryzen 5 5600X, in a release build, an idle frame takes about 0.2 ms and a scrolling frame about 1.7 ms with 252k elements and no virtualization (see [`examples/todo.rs`](examples/todo.rs), run with `cargo run --release --example todo -- 250k plain`). Hover, click and scroll lookups take about a microsecond, because hit targets are rebuilt only when the tree changes, so a lookup never walks the tree.

Rebuilding 10,000 visible elements costs about 0.65 ms of CPU for rects, 1 ms for rects with a radius, border, gradient and shadow, and 2.7 ms for two-letter texts (layout and upload, GPU time not included). Off-screen elements cost about 15 ns each.

Nodes live in a generational arena, so a `NodeId` is an array index instead of a hash lookup, and an id of a removed node finds nothing. At 250k elements this removed an insane amount of time:

| | before | after |
|---|---|---|
| `frame_mut` on random nodes | ~280 ns | ~35 ns |
| Full rebuild | 162 ms | 62 ms |
| First build | 141 ms | 77 ms |
| Peak memory | 153 MB | 135 MB |

The arena keeps its slots for reuse. After removing a lot of nodes, `ui.shrink_memory()` gives back the empty ones at the end and returns the bytes freed.

## Example

```rust
use yoru::{
    App,
    utils::{Color, Vec2},
    widgets::{Button, ButtonStyle, Text},
};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut app = App::new().set_app_title("yoru");

    app.setup(|ui| {
        let status = Text::new("idle").at(Vec2::new(20.0, 20.0)).build(ui);

        let mut clicks = 0;
        Button::new("Click me", 200.0, 48.0)
            .at(Vec2::new(20.0, 60.0))
            .style(ButtonStyle {
                radius: 12,
                border_width: 2.0,
                border_color: Color::hex(0x5B3FE0),
                ..ButtonStyle::default()
            })
            .on_click(move |ui| {
                clicks += 1;
                Text::set_text(ui, status, &format!("clicked {clicks} times"));
            })
            .build(ui);
    });

    app.run()
}
```

For state that several handlers share, `setup_with` wraps it in an `Rc<RefCell<_>>`:

```rust
app.setup_with(Vec::new(), |ui, todos| {
    let list = todos.clone();
    Button::new("Add", 120.0, 36.0)
        .on_click(move |_| list.borrow_mut().push("milk"))
        .build(ui);
    Button::new("Count", 120.0, 36.0)
        .at(Vec2::new(0.0, 44.0))
        .on_click(move |_| println!("{}", todos.borrow().len()))
        .build(ui);
});
```

Designing setup_with somehow took a while... Deciding on RefCell use was hard because borrow_mut isn’t convenient and rust changed over updates, so as I said adding this took a while thanks to my boomer brain.

Most of what you need is at `yoru::` (`App`, `Ui`, `NodeId`, windows), `yoru::widgets`, `yoru::layout` (stacks and grids), `yoru::input` (keys, mouse and drag events) and `yoru::utils` (colors, sizes, vectors, `Shape`, `Fit`). `yoru::raw_elements` is the layer the widgets are built from, for when you want to build your own.

Widgets return a handle with mutators, so a callback can change a widget without knowing its inner parts:

```rust
let save = Button::new("Save", 120.0, 36.0).build(ui);

save.set_text(ui, "Saved");
save.set_style(ui, ButtonStyle { radius: 20, ..ButtonStyle::default() });
```

Timed tasks and cursors:

```rust
save.set_text(ui, "Saved");
ui.after(save.root, Duration::from_secs(2), move |ui, _| save.set_text(ui, "Save"));

let blink = ui.every(save.root, Duration::from_millis(500), |_, _| {});
ui.cancel(blink);

save.change_cursor(ui, Cursor::Normal);
```

Raw mouse input, alongside the other handlers:

```rust
Panel::new(Size::Px(300.0), Size::Px(200.0), Color::hex(0x181A20))
    .on_mouse(|_, _, event| {
        if let MouseKind::Press(MouseButton::Right) = event.kind {
            println!("right click at {:?}", event.local.get());
        }
    })
    .build(ui, |_| {});
```

Window-wide input, for things like shortcuts. These see everything and take nothing away from other handlers, except that a key press which moved focus stops there:

```rust
let search = TextInput::new(240.0).build(ui);

ui.on_keyboard_event(move |ui, event| {
    let k = event.logical_key == Key::Character("k".into());
    if k && ui.shortcut() && event.state == ElementState::Pressed {
        search.focus(ui);
    }
});

let tracker = ui.on_mouse_event(|_, event| println!("{:?} at {:?}", event.kind, event.cursor.get()));
ui.remove_event(tracker);
```

Closing the window can be refused, for example with unsaved changes:

```rust
let mut warned = false;
ui.on_close(move |_| std::mem::replace(&mut warned, true));
```

Here the first close request is ignored and the second one closes. `ui.close()` closes without asking.

Fonts. `Font::Default`, which everything uses unless told otherwise, follows `set_default_font`:

```rust
if let Ok(data) = std::fs::read("Inter.ttf")
    && let Some(inter) = ui.load_font(data)
{
    ui.set_default_font(inter);
}

Text::new("let x = 1;").font(Font::Monospace).build(ui);
Button::new("Save", 120.0, 36.0)
    .style(ButtonStyle { font: Font::named("DejaVu Serif"), ..ButtonStyle::default() })
    .build(ui);
```

Rich text, one `Span` per style:

```rust
Text::rich([
    Span::new("error: ").bold().color(Color::hex(0xFF5C5C)),
    Span::new("expected "),
    Span::new("u32").font(Font::Monospace).italic(),
])
.build(ui);
```

Textures on any frame, as RGBA pixels:

```rust
let frame = ui.frame(Frame::new(Size::Px(64.0), Size::Px(64.0), Color::hex(0x181A20)));

ui.load_texture(frame, vec![255; 64 * 64 * 4], 64, 64);
ui.unload_texture(frame);
```

Shapes, and an image cropped to its frame:

```rust
let progress = Ring::new(64.0, 8.0, Color::hex(0x7C5CFF)).sweep(0.0, 90.0).build(ui);
Ring::set_sweep(ui, progress, 0.0, 180.0);

Image::new(pixels, 640, 360)
    .size(Size::Px(96.0), Size::Px(96.0))
    .fit(Fit::Cover)
    .corners(16, 16, 0, 0)
    .build(ui);
```

Rows and columns, and a hook that runs before each frame is drawn:

```rust
ui.stack(
    StackLayout::horizontal(Size::Fill, Size::Px(48.0)).gap(8.0).padding(8.0),
    |ui| {
        Button::new("Open", 100.0, 32.0).build(ui);
        Button::new("Save", 100.0, 32.0).build(ui);
    },
);

let hook = ui.add_on_draw(|ui| println!("drawing at {:?}", ui.window_size().get()));
ui.remove_on_draw(hook);
```

A grid that fits as many 150px cells as the width allows, and wraps on resize:

```rust
ui.grid(
    GridLayout::new(Size::Fill, Size::Auto).min_cell(150.0).gap(16.0),
    |ui| {
        for _ in 0..12 {
            ui.frame(Frame::new(Size::Px(150.0), Size::Px(200.0), Color::hex(0x7C5CFF)).radius(10));
        }
    },
);
```

A dropdown, a tooltip, a panel that scrolls both ways, and a second window that reports back to the first:

```rust
Dropdown::new(["Low", "Medium", "High"], 200.0)
    .selected(1)
    .on_change(|_, index| println!("picked {index}"))
    .build(ui);

let save = Button::new("Save", 120.0, 36.0).build(ui);
Tooltip::new("Writes the file to disk")
    .side(Direction::Right)
    .attach(ui, save);

Panel::new(Size::Px(400.0), Size::Px(300.0), Color::hex(0x181A20))
    .scrollable(true)
    .scrollable_x(true)
    .build(ui, |ui| {
        Rect::new(Size::Px(900.0), Size::Px(700.0), Color::hex(0x7C5CFF)).build(ui);
    });

let status = Text::new("waiting").build(ui);
ui.open_window(WindowOptions::new("Settings").size(320.0, 200.0), |ui| {
    Button::new("Done", 120.0, 36.0)
        .on_click(move |ui| {
            ui.in_window(WindowId::MAIN, move |ui| Text::set_text(ui, status, "done"));
            ui.close();
        })
        .build(ui);
});
```

## Running

```sh
cargo run --release --example anime
```

A sidebar, a wrapping grid of cards with hover and click, inside a scroll area.

```sh
cargo run --release --example todo
```

A todo app built from the widgets: text input, tabs, checkboxes and a virtual list.

To stress test it, pass `36k` or `250k` (elements without virtualization), and `plain` to turn the virtual list off:

```sh
cargo run --release --example todo -- 250k plain
cargo run --release --example todo -- --help
```

```sh
cargo run --release --example widgets
```

Most of the widgets on one screen, including a multi-line text input and a dropdown.

```sh
cargo run --release --example windows
```

Opens more windows, which send messages back to the first.

```sh
cargo run --release --example editor -- src/ui.rs
```

A small code editor in a monospace font: Rust highlighting, line numbers, soft wrap, a scrollbar, selection, clipboard, undo/redo, Ctrl+O to open and Ctrl+Shift+S to save as with the system file dialog, and Ctrl+S to save. Closing with unsaved changes warns once. It does not handle right-to-left text.

With the `profile` feature, the CPU time of each part of a frame is printed on exit, and `ui.get_recordings()` returns it while running:

```sh
cargo run --release --features profile --example duel
```

Built on [winit](https://github.com/rust-windowing/winit), [wgpu](https://github.com/gfx-rs/wgpu) and [cosmic-text](https://github.com/pop-os/cosmic-text). Developed on Linux (Wayland).

## Benchmarks

The same todo app in yoru, [iced](https://github.com/iced-rs/iced) 0.14 and [egui](https://github.com/emilk/egui) 0.38, on a Ryzen 5 5600X and RX 6600 XT, Linux (Wayland), 180 Hz with vsync, so 180 FPS is the cap. Release builds with fat LTO and one codegen unit, 10 seconds measured after 3 of warmup.

- **Scroll** moves the list every frame; **toggle** ticks or unticks one todo near the top every frame
- **virtual** builds only the visible rows (`VirtualList` in yoru, `ScrollArea::show_rows` in egui)
- **plain** builds every row, as the iced version does, so compare iced with the plain rows

**4 todos**, toggle

| | FPS | CPU ms/frame | Core | p99 frame gap (ms) | Memory (MiB) | First frame (ms) |
|---|--:|--:|--:|--:|--:|--:|
| yoru virtual | 180.0 | 0.322 | 5.8% | 7.11 | 89.3 | 76 |
| iced | 180.0 | 0.322 | 5.8% | 7.11 | 90.5 | 105 |
| egui virtual | 180.0 | 0.339 | 6.1% | 7.06 | 92.7 | 69 |

**5,150 todos (about 36k elements)**, scroll

| | FPS | CPU ms/frame | Core | p99 frame gap (ms) | Memory (MiB) | First frame (ms) |
|---|--:|--:|--:|--:|--:|--:|
| yoru virtual | 180.0 | 0.261 | 4.7% | 7.06 | 90.1 | 78 |
| yoru plain | 180.0 | 0.333 | 6.0% | 7.08 | 105.5 | 88 |
| iced | 180.0 | 4.942 | 88.9% | 7.30 | 164.2 | 185 |
| egui virtual | 180.0 | 0.350 | 6.3% | 7.05 | 93.4 | 69 |
| egui plain | 58.9 | 15.569 | 91.7% | 20.96 | 145.6 | 147 |

**5,150 todos (about 36k elements)**, toggle

| | FPS | CPU ms/frame | Core | p99 frame gap (ms) | Memory (MiB) | First frame (ms) |
|---|--:|--:|--:|--:|--:|--:|
| yoru virtual | 180.0 | 0.394 | 7.1% | 7.05 | 90.2 | 80 |
| yoru plain | 180.0 | 5.069 | 91.3% | 7.47 | 105.9 | 105 |
| iced | 180.0 | 4.636 | 83.5% | 7.32 | 164.1 | 184 |
| egui virtual | 180.0 | 0.372 | 6.7% | 7.04 | 93.2 | 71 |
| egui plain | 59.2 | 15.379 | 91.1% | 21.25 | 145.7 | 144 |

**36,000 todos (about 250k elements)**, scroll

| | FPS | CPU ms/frame | Core | p99 frame gap (ms) | Memory (MiB) | First frame (ms) |
|---|--:|--:|--:|--:|--:|--:|
| yoru virtual | 179.6 | 0.251 | 4.5% | 7.09 | 93.4 | 77 |
| yoru plain | 180.0 | 0.838 | 15.1% | 7.08 | 204.3 | 152 |
| iced | 15.0 | 66.556 | 100.0% | 71.69 | 615.5 | 819 |
| egui virtual | 180.0 | 0.361 | 6.5% | 7.02 | 96.3 | 69 |
| egui plain | 6.7 | 145.441 | 98.1% | 157.38 | 488.4 | 622 |

**36,000 todos (about 250k elements)**, toggle

| | FPS | CPU ms/frame | Core | p99 frame gap (ms) | Memory (MiB) | First frame (ms) |
|---|--:|--:|--:|--:|--:|--:|
| yoru virtual | 180.0 | 0.450 | 8.1% | 7.05 | 94.5 | 78 |
| yoru plain | 19.7 | 50.606 | 99.9% | 58.89 | 205.8 | 262 |
| iced | 16.3 | 61.472 | 100.0% | 67.27 | 615.2 | 814 |
| egui virtual | 180.0 | 0.378 | 6.8% | 7.05 | 96.2 | 70 |
| egui plain | 6.8 | 144.058 | 98.0% | 152.12 | 488.3 | 617 |

Run it with `sh benchmarks/todo/run.sh` (add `36000` for the larger list).

## Roadmap

- [x] Relative positioning and layout
- [x] Text
- [x] Images
- [x] Clipping and scrolling
- [x] Hover support
- [x] Borders
- [x] Keyboard input and focus
- [x] Scrollbars
- [x] Focus ring and caret
- [x] Grid layout
- [x] Gradients
- [x] Text input widget (caret, editing, scrolling)
- [x] Dirty flags and hit targets
- [x] Virtualized list
- [x] Text selection, clipboard and IME
- [x] Multi-line text input
- [x] Timed tasks
- [x] Mouse cursors
- [x] Raw mouse input
- [x] Password text input
- [x] Loading and unloading textures
- [x] Window-wide input, close, window focus and file drop handlers
- [x] Focus from code
- [x] HiDPI scaling
- [x] Custom fonts
- [x] Right-to-left text
- [x] Rotation and shadows
- [x] Two-axis scrolling
- [x] Multiple windows
- [x] Animation helpers
- [ ] Custom GPU drawing (your own texture or render pass, for viewports, video and shader effects)
- [ ] Accessibility (not in the near future, but still dont trust me)

## AI use

Yoru is built collaboratively with AI: the widgets and examples are written by AI, and much of the renderer is AI-assisted. Architecture, design direction, testing and benchmarking are mine.

Also, a small addition about the latest commit: the Yoru rewrite was handled by AI while I handled the direction of the AI. It’s not like I just said “rewrite Yoru”. It’s the same method used by established projects like Linux, Ladybird (browser engine), etc.
