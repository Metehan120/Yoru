# Yoru

A small GPU-accelerated GUI framework in Rust, retained from the ground up with immediate-style capabilities.

You describe the UI once, in plain Rust that reads like a declaration, and Yoru keeps it as a tree. From then on you change the nodes you care about, from any callback, by id. There is no markup language, view function, diffing, message type or reactive system between your code and what is on screen.

It aims to keep what immediate mode is good at (wiring anything to anything, per-frame logic, dynamic UI with no bookkeeping) and what retained mode is good at (an idle app costs nothing, text input and selection keep their state, big trees stay cheap).

- [Lantern Duel](#lantern-duel) and [Yoru Media Player](#yoru-media-player)
- [Example](#example) and [features](#features)
- [What retained GUIs usually get wrong](#what-retained-guis-usually-get-wrong)
- [F.R.A.M.E.](#frame), the architecture, and [how Yoru works](#how-yoru-works)
- [Compared to other toolkits](#compared-to-other-toolkits)
- [Performance](#performance) and [benchmarks](#benchmarks)
- [ARCHITECTURE.md](ARCHITECTURE.md) for the details

## Lantern Duel

A playable card battle against the computer, built with nothing but Yoru's public API:

```sh
cargo run --release --example duel
```

A fanned hand that lifts under the pointer, cards that tilt as you drag them, attack lunges, screen shake, spell sparks and floating damage numbers, all out of frames, text and springs in a draw hook. Drag cards up to play them, drag a creature onto an enemy to attack, and put their lantern out before they put out yours.

The whole game is about 1,600 lines ([`examples/duel`](examples/duel)), with the rules kept apart from the UI and tested on their own.

## Yoru Media Player

A video player in [`apps/yoru-media-player`](apps/yoru-media-player), its own crate on top of Yoru's public API and libmpv:

```sh
cd apps/yoru-media-player
cargo run --release -- video.mkv
```

A seek bar, play and pause, volume, a file picker, Space and the arrow keys. mpv decodes with VA-API and renders with OpenGL into a texture that is imported into Yoru's Vulkan device as a dmabuf (`Image::set_gpu_texture_in_place`), so a frame stays on the GPU from decoder to screen. It needs libmpv, a VA-API driver and Vulkan on Linux. If the linker cannot find `libmpv.so`, set `MPV_LIB_DIR` to the folder that has it. It is about 1,000 lines.

It is written by AI, and is a demo of what Yoru can do, not an optimized or finished player, and not meant for everyday use.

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

Widgets return a handle with mutators (`save.set_text(ui, "Saved")`), so a callback can change a widget without knowing its inner parts. Everything else, from timed tasks to fonts and extra windows, has examples in the API docs:

```sh
cargo doc --open
```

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
- Window focus (`ui.on_window_focus`) and dropped files (`ui.on_file_drop`, on Wayland and X11)
- Adding and removing elements at runtime
- Redraws only when needed
- Frame profiling behind the `profile` feature: CPU time per stage (average, 1% low and max), printed on exit and read with `ui.get_recordings()`; without it nothing is compiled in
- A missing display or GPU is an error from `app.run()`, not a panic
- Configurable present mode and frame latency (`WgpuConfig`), and window size, minimum size, resizable and the app id (`set_app_id`, for the taskbar) in the app builder

## What retained GUIs usually get wrong

Retained GUIs (Qt Widgets, GTK, the DOM) have well-known problems, and immediate mode (egui, Dear ImGui) exists because of them. Yoru keeps the tree and tries to avoid the problems one by one:

| The usual problem | What Yoru tries |
|---|---|
| Widgets are objects with owners, so wiring one to another means `Rc<RefCell<..>>`, parent pointers and borrow checker fights | A node is plain data in an arena, reached by a `Copy` id. A closure captures the id, and `ui.frame_mut(id)` gets you the node |
| A callback cannot touch the tree it belongs to | A handler is taken out of its node while it runs and lent the whole tree as `&mut Ui`, so it can add, remove or restyle anything, itself included |
| Dangling references to removed widgets | Ids carry a generation. A stale id finds nothing, calls on it do nothing, and removing a node removes its children, tasks and animations |
| Dynamic UI (popups, tooltips, lists) means add-and-remove bookkeeping | Nodes are added and removed on the live tree, `ui.clear_children` rebuilds a list, and `VirtualList` builds only the visible rows |
| Per-frame logic (animation, dragging, physics) does not fit event callbacks | Draw hooks, animations and `on_update` run each frame on the same tree, with no second mode |
| Custom widgets are second-class | Four public elements, and the built-in widgets use nothing else. Even `VirtualList` is written against the public `Ui` |
| Invalidation is easy to get wrong: stale pixels, missed marks, partial repaint bugs | One dirty flag per window. Writing through `frame_mut` marks it, reading does not, and a change redoes the whole visible tree, so there is no region to get wrong |
| Big trees are slow to lay out | Sizes are cached and dropped with one increment, off-screen subtrees are skipped, and hit targets come out of the layout |

And the other way around, it tries to cover what immediate mode struggles with: an idle Yoru app sleeps and redraws the last frame's layers without any layout or upload, text input and selection keep their state on the node instead of in a widget id, and a layout can use the size it had last frame.

What it does not solve: keeping the UI in step with your data is still your job, a change costs in proportion to what is on screen (there is no partial repaint), and there is no accessibility or custom GPU drawing yet. [ARCHITECTURE.md](ARCHITECTURE.md) has the full list.

## How Yoru works

## F.R.A.M.E.

Yoru is built on **F.R.A.M.E.** architecture (named by me shush)

| | How it works | Why |
|---|---|---|
| **Framed** | Every element has a box with size, offset, layer, rotation and clip, which is what gets laid out and hit-tested | One set of rules for position, clipping, scrolling and input, whatever is inside the box |
| **Retained** | A tree of nodes that keeps its sizes until something changes, skips what is off screen, and draws an idle frame from the last frame's cached layers | An app that is not changing should cost close to nothing |
| **Adaptive** | `Fill`, `Px`, `Percent` and `Auto` sizing, grids that wrap to the width, `on_resize`, and lists that follow the window | The window's size is not known when the UI is written |
| **Mutable** | Widgets return handles with mutators (`set_text`, `set_style`, `set_on_click`...), so callbacks change a widget without knowing its parts | A change should cost one line, not a rebuild of the description |
| **Elements** | Everything is built from a small set of elements (frames, texts and layouts), and widgets are made of those | A small core to optimize, and no wall between built-in widgets and your own |

### Declared once, changed in place

Builders and closures nest the way the UI does:

```rust
Panel::new(Size::Fill, Size::Fill, Color::hex(0x0F1014)).build(ui, |ui| {
    ui.stack(StackLayout::vertical(Size::Fill, Size::Auto).gap(8.0), |ui| {
        let status = Text::new("idle").build(ui);
        Button::new("Save", 120.0, 36.0)
            .on_click(move |ui| Text::set_text(ui, status, "saved"))
            .build(ui);
    });
});
```

It looks declarative, but it is ordinary code that runs once. The closures are not view functions: nothing calls them again when your data changes. What is left behind is a tree of nodes, and `build` gives you a `NodeId` or a handle to reach into it later.

So the rule is simple: **you own your data, Yoru owns the UI, and you write the line that connects them.** For a label that is `set_text`. For a list that is `list.set_count`, or `ui.clear_children` and building the rows again.

### Four elements

Every node is one of these:

| Element | What it is |
|---|---|
| `Frame` | A box: color, shape, border, gradient, shadow, texture, input handlers |
| `Text` | Shaped text, selectable, with input handlers |
| `StackLayout` | Places its children in a row or column |
| `GridLayout` | Places its children in a wrapping grid |

All four share one `Geometry`: the size asked for, the offset, layer, rotation, clipping and scrolling, and where the last layout put it. A circle is a frame with a shape, an image is a frame with a texture, and a scroll area is a node whose geometry scrolls. Widgets are not a fifth kind. A `Button` is a frame with a text child and three handlers, and anything the widgets do, your own code can do through `yoru::raw_elements`. Even `VirtualList`, which builds only the rows you can see, never reaches into the tree: it is made of the same `Ui` calls you have.

### Nodes, ids and changes

Nodes live in a generational arena. A `NodeId` is a slot number and a generation, 8 bytes and `Copy`, so closures capture it freely. Looking it up is an array index, and the id of a removed node finds nothing, even after its slot is used again. Each node also keeps its root, so `ui.root_of(id)` does not walk up the tree.

`Ui` is the only way in: a borrow of the window's tree plus the parent that new nodes go under. `ui.frame_mut(id)` hands out a `FrameMut` that derefs to the element. Reading through it marks nothing, and the first write marks the tree as changed. `borrow_mut_style()` and `borrow_mut_geometry()` borrow one part and mark by what it can change: a frame's style only repaints, which keeps the cached sizes. `no_relayout()` writes without marking, for code that calls `ui.relayout()` once afterwards.

A `FrameMut` holds `&mut` to its element next to `&mut` to the tree, using `unsafe` inside. Miri reports no UB there under Stacked Borrows or Tree Borrows. You cannot remove a node you still hold, as the wrapper keeps the `Ui` borrowed.

> Ah also after fighting borrow checker I decided I know rust aliasing better and went for it and I was right...

### Callbacks

A handler is a `FnMut` stored on its node. When it runs, Yoru takes it out of the node, lends it the whole tree as `&mut Ui`, and puts it back afterwards unless it was replaced or the node is gone. That is why a callback can add, remove or restyle anything, including itself, with no reference counting between widgets.

Handlers such as `on_click` and `on_hover` on a raw element also get copies of its own style and geometry to edit, as `StyleMut` and `GeometryMut`. Reading them costs nothing. Writing to one marks the tree, and the copies are written back when the handler returns. A handler that only reads causes no redraw, and one that only changes a frame's style repaints without dropping the cached sizes.

Input goes to the topmost node under the cursor that wants it: higher layers first, then the one drawn last. It does not bubble up to parents, except that a wheel can pass through to what is behind. Hit targets are collected during layout, so finding one never walks the tree.

State that several callbacks need is yours to share. `Cell` and `Rc<RefCell<_>>` do it, and `setup_with` wraps one up for you.

### A frame

Nothing is drawn until something asks for it. The event loop sleeps until there is input, a window event, a due task or a `Waker`, and keeps asking for frames only while an animation runs. A frame then goes:

1. **Draw hooks** (`add_on_draw`), so what they change is part of this frame
2. **Animations**, so what the hooks started already moves
3. **Update handlers** (`on_update`)
4. **Layout**, only if something changed
5. **GPU**: upload if the layout is new, one render pass, present

A draw hook runs when a frame is drawn and does not cause one. Something that has to keep moving from a hook asks for the next frame with a `Waker`, which is what Lantern Duel does.

### Layout and painting

A change sets one dirty flag for the window, and a change that can affect a size also drops the cached sizes. If the flag is set, Yoru lays the tree out again from the roots, in one walk that places each node and writes its draw items. Two things keep that cheap: the size a node asks for is cached until a change that can affect sizes, and a node outside its clip is skipped together with its children. Grids and scroll positions can depend on the result, so a layout may take up to three passes.

There is no partial repaint. A change redoes the walk over everything visible and uploads it again; an unchanged tree skips both and draws what is already on the GPU.

Painting produces layers. Children of a frame sit one layer above it, and `.layer(n)` raises a node further. Each layer is drawn as rects, then images, then text, with one instanced draw call for each. Because of that order, overlapping siblings in the same layer do not cover each other the way you may expect; give the one on top a higher layer.

- **Rects** are instanced quads whose corners, borders, shadows, gradients and shapes are signed distance fields in the fragment shader, so they stay sharp at any scale
- **Text** is shaped and wrapped by [cosmic-text](https://github.com/pop-os/cosmic-text) and drawn by Yoru. A shaped text is kept while it is on screen, and glyphs live in an atlas that drops the least recently used ones
- **Images** share a texture atlas, and their space is freed when the node that holds them goes away

### Windows

Each window has its own tree, and all of them share one GPU device. A callback holds only its own window's tree, so work for another window is queued with `ui.in_window` and runs right after.

The rest, with the data structures and the reasons behind them (the arena, the size version counter, how a layout settles, the GPU buffers, the aliasing rules and how to check them with Miri), is in [ARCHITECTURE.md](ARCHITECTURE.md).

## Compared to other toolkits

None of the ideas here are new. A tree of objects that you change in place is how Qt Widgets, GTK and the browser's DOM have worked for decades.

| | What you write | When your data changes |
|---|---|---|
| **Yoru** | A tree, built once, in Rust | Your callback edits the nodes |
| [egui](https://github.com/emilk/egui) | UI code that runs for every frame drawn | The next frame reads the new data |
| [iced](https://github.com/iced-rs/iced) | State, messages, `update` and `view` | `view` describes the UI again from the state |
| [Slint](https://github.com/slint-ui/slint) | Markup in its own language, with property bindings | Bindings update what depends on the property |
| Qt Widgets, GTK, DOM | A tree of objects | Your code edits the objects |

What sets Yoru apart is the combination:

- **Ids instead of widget objects.** Nodes are reached by a `Copy` id into an arena, not through shared references, so wiring one widget to another is just capturing it in a closure
- **One layer under the widgets.** Four elements, all public, so a custom control is not a second-class citizen
- **Immediate-style when you want it.** Draw hooks, springs and rebuilding a subtree work on the same retained tree, without a second mode
- **Cost follows what you do.** Nothing runs behind your back to find out what changed

The price is that keeping the UI in step with your data is your job. If you would rather have it derived from state automatically, iced, egui or Slint will suit you better. Yoru also has no accessibility support yet, and is developed on Linux (Wayland) only.

## Performance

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

Your own wgpu drawing and textures from other APIs go through `Canvas`, `Image::set_gpu_texture` and `Image::set_gpu_texture_in_place`, see [ARCHITECTURE.md](ARCHITECTURE.md#the-gpu).

Built on [winit](https://github.com/rust-windowing/winit) 0.31 (a beta, used for its Wayland drag-and-drop; Yoru does its own drawing, so winit is mostly windowing and input and a beta should rarely cause trouble), [wgpu](https://github.com/gfx-rs/wgpu) and [cosmic-text](https://github.com/pop-os/cosmic-text). Developed on Linux (Wayland).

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
- [x] Dirty tracking and hit targets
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
- [x] Custom GPU drawing (your own wgpu texture or a `Canvas` to render into, for viewports, video and shader effects)
- [ ] Accessibility (not in the near future, but still dont trust me)

## AI use

Yoru is built collaboratively with AI: the widgets and examples are written by AI, and much of the renderer is AI-assisted. Architecture, design direction, testing and benchmarking are mine.

Also, a small addition about the latest commit: the Yoru rewrite was handled by AI while I handled the direction of the AI. It’s not like I just said “rewrite Yoru”. It’s the same method used by established projects like Linux, Ladybird (browser engine), etc.
