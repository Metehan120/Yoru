<h1 align="center">Yoru</h1>

<p align="center">A GPU-accelerated, cross-platform GUI framework in Rust.</p>

<p align="center">
  <a href="#getting-started"><b>Get started</b></a> &nbsp;·&nbsp; <a href="CONTRIBUTING.md"><b>Contribute</b></a>
</p>

You describe the window once, in plain Rust, and Yoru keeps it as a tree of elements: boxes, text, rows and columns. From then on you change the parts you care about from any callback, by id. There is no markup language, no view function that runs again and again, and no message type between your code and what is on screen.

This style is called **retained mode**. It is what Qt, GTK and the browser's DOM do, as opposed to **immediate mode** (egui, Dear ImGui), where the UI code runs again for every frame. Yoru aims to keep what immediate mode is good at (wiring anything to anything, per-frame logic, dynamic UI with no bookkeeping) and what retained mode is good at (an idle app costs nothing, text input keeps its state, big trees stay cheap).

- [Getting started](#getting-started)
- [Showcase](#showcase)
- [The basics](#the-basics)
- [Examples and demos](#examples-and-demos)
- [Features](#features)
- [How Yoru works](#how-yoru-works) and [F.R.A.M.E.](#frame)
- [Compared to other toolkits](#compared-to-other-toolkits)
- [ARCHITECTURE.md](ARCHITECTURE.md) for the details

## Getting started

You need a recent Rust toolchain and a GPU with a Vulkan driver. Yoru runs on Linux (Wayland and X11) and Windows 11. It has not been tried on macOS.

Yoru is two crates in one repository. **`yoru`** is the one you add: it re-exports the core and has the ready-made widgets. **`yoru-core`** is the core alone (elements, layout, input, the renderer and `Ui`), with no widgets, for building your own on top. See [Crates](#crates).

Add it to your `Cargo.toml`:

```toml
[dependencies]
yoru = { git = "https://github.com/metehan120/yoru" }
```

A window with a button and a label:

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
                border_color: Color::hex(0xD98E2B),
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

What happens here:

- `app.setup` runs once and builds the window's elements. `ui` is how you add and change them.
- `Text::new(..)` describes a text, and `.build(ui)` adds it and returns its id. The code that runs later keeps that id.
- `Button::new(..)` is the same two steps, with options chained in between. `.at(..)` is the position, `.style(..)` the look, and `.on_click(..)` what happens when it is clicked.
- The closure in `on_click` gets `ui` again. It uses the label's id to change the text, and Yoru draws a new frame because something changed.

## Showcase

<table>
  <tr>
    <td width="360">
      <a href="https://github.com/Metehan120/zanui"><img src="website/img/yoru.png" alt="The home page of ZanUI"></a>
      <h3><a href="https://github.com/Metehan120/zanui">ZanUI</a></h3>
      <p>Anime and manga discovery, local library tracking and manga reading, powered by Yoru. The app Yoru was first developed for.</p>
    </td>
  </tr>
</table>

## The basics

**Widgets and handles.** A widget is a builder. `.build(ui)` adds it and gives you back a handle, which has methods to change it later, like `save.set_text(ui, "Saved")`.

**Sizes and layout.** Sizes are `Px(n)` for a fixed size, `Fill` for the space that is left, `Percent` of the parent, and `Auto` for as big as the contents. Rows and columns come from `ui.stack`, wrapping grids from `ui.grid`, and `.at(..)` puts an element at a fixed position:

```rust
ui.stack(StackLayout::vertical(Size::Fill, Size::Auto).gap(8.0), |ui| {
    let status = Text::new("idle").build(ui);
    Button::new("Save", 120.0, 36.0)
        .on_click(move |ui| Text::set_text(ui, status, "saved"))
        .build(ui);
});
```

That reads like a declaration, but it is ordinary code that runs once. The closures are not view functions: nothing calls them again when your data changes. What is left behind is the tree, and the ids let you reach into it.

So the rule is simple: **you own your data, Yoru owns the UI, and you write the line that connects them.** For a label that is `set_text`. For a list it is `list.set_count`, or `ui.clear_children` and building the rows again.

**Sharing state.** A callback has to own what it uses, so it cannot borrow a local variable. For data that several callbacks use, give it to the window: `ui.add_state` keeps it and returns a handle that derefs to a `RefCell`, which you clone into each callback:

```rust
app.setup(|ui| {
    let todos = ui.add_state(Vec::<&str>::new());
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

The window owns the state. The handle's `id` is `Copy`, and `ui.state_mut(id)` gets the state back with a plain `&mut` once the handles are dropped. For data that lives outside the window, `setup_with` wraps it in an `Rc<RefCell<_>>` and hands each callback a clone:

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

**Finding things.** Most of what you need is at `yoru::` (`App`, `Ui`, `NodeId`, windows, all of it from `yoru-core`), `yoru::widgets`, `yoru::layout` (stacks and grids), `yoru::input` (keys, mouse and drag events) and `yoru::utils` (colors, sizes, vectors, `Shape`, `Fit`). `yoru::raw_elements` is the layer the widgets are built from, for when you want to build your own. Timed tasks, animations, fonts and extra windows have examples in the API docs:

```sh
cargo doc --open
```

## Examples and demos

Clone the repository and run them with `cargo run --release --example <name>`:

| Example | What it shows |
|---|---|
| `anime` | A sidebar and a wrapping grid of cards with hover and click, inside a scroll area |
| `todo` | A todo app from the widgets: text input, tabs, checkboxes and a virtual list. Pass `36k` or `250k` for a very large list, and `plain` to turn the virtual list off |
| `icons` | Every built-in icon. Click one for its name |
| `markdown` | A `Markdown` in a scroll area. Pass a `.md` file to show it |
| `panes` | `Splitter`, `RadioGroup`, a right-click `Menu` and a `Modal` confirm in one window |
| `widgets` | Most of the widgets on one screen, including a multi-line text input and a dropdown |
| `mutations` | Adding and removing nodes by id while the app runs, and what a removed id answers |
| `windows` | Opens more windows, which send messages back to the first |
| `editor` | A small code editor: highlighting, line numbers, soft wrap, selection, clipboard, undo and redo, and open and save. Run it as `-- src/ui.rs` |
| `duel` | Lantern Duel, below |
| `bad_apple` | Bad Apple, played as a grid of plain frames. A stress test, below |

With the `profile` feature, the CPU time of each part of a frame is printed on exit, and `ui.get_recordings()` returns it while running:

```sh
cargo run --release --features profile --example duel
```

### Lantern Duel

A playable card battle against the computer, built with nothing but Yoru's public API:

```sh
cargo run --release --example duel
```

A fanned hand that lifts under the pointer, cards that tilt as you drag them, attack lunges, screen shake, spell sparks and floating damage numbers, all out of frames, text and springs in a draw hook. Drag cards up to play them, drag a creature onto an enemy to attack, and put their lantern out before they put out yours.

The whole game is about 1,600 lines ([`examples/duel`](examples/duel)), with the rules kept apart from the UI and tested on their own.

### Bad Apple

Every pixel of the video is a `Frame`, and nothing else is drawn: ffmpeg decodes the video to gray bytes, and a timer sets the color of the cells that changed. It is a benchmark for how many nodes Yoru can lay out and repaint every frame:

```sh
cargo run --release --example bad_apple -- bad_apple.mp4 [columns]
```

The columns are 80 unless given, and the rows are three quarters of them, so 160 is 19,200 nodes, 320 is 76,800 and 640 is 307,200. It assumes a 4:3 video, as Bad Apple is, and needs `ffmpeg`, and `ffplay` for the sound. Run it with `--features profile` for the cost of each stage on exit. The source is only 480 by 360, so past 480 columns the picture gets no sharper and only the node count grows.

### Yoru Media Player

A video player in [`apps/yoru-media-player`](apps/yoru-media-player), its own crate on top of Yoru's public API and libmpv:

```sh
cd apps/yoru-media-player
cargo run --release -- video.mkv
```

A seek bar, play and pause, volume, a file picker, dropping a file on the window, Space and the arrow keys. mpv decodes with VA-API and renders with OpenGL into a texture that is imported into Yoru's Vulkan device as a dmabuf (`Image::set_gpu_texture_in_place`), so a frame stays on the GPU from decoder to screen. It needs libmpv, a VA-API driver and Vulkan on Linux. If the linker cannot find `libmpv.so`, set `MPV_LIB_DIR` to the folder that has it. It is about 1,000 lines.

It is written by AI, and is a demo of what Yoru can do, not an optimized or finished player, and not meant for everyday use.

## Features

**Drawing and layout**

- Frames with rounded corners (each its own radius), borders, multi-stop linear gradients and drop shadows, as rects, circles, ellipses, triangles, polygons, stars, rings and pie slices, drawn with SDF instancing
- `Fill`, `Px`, `Percent` and `Auto` (as big as the content, text included) sizing; hidden elements take no room
- Vertical, horizontal and grid layouts with gaps and padding, which can scroll and clip; rows and columns also align and justify their children, and grids wrap to fit by minimum cell width or use a fixed column count
- Text with alignment, justification and wrapping (shaped with cosmic-text, Turkish, CJK and emoji work), font weights, italic, underline, strikethrough, letter spacing, line height, and `max_lines` or an ellipsis to cut it off
- Rich text with per-span color, font, size, weight, background and clickable links
- Right-to-left and mixed-direction text, with carets, selection and clicking that follow it (layouts are not mirrored)
- Fonts per text or widget style (sans-serif, serif, monospace or by name), an app-wide default, and your own font files with `ui.load_font`
- Images with stretch, cover and contain fitting, source rects, tint and pixelated scaling, batched through a texture atlas, freed when their node is removed or their pixels replaced (or by hand with `ui.load_texture` and `ui.unload_texture`)
- Scroll areas on one or both axes (`scrollable`, `scrollable_x`) with clipping and draggable scrollbars; Shift and the wheel scrolls sideways
- Multiple windows (`ui.open_window`, `ui.in_window`, `ui.close_window`), each with its own tree and a shared GPU device; closing the main one quits
- Rotation on any element, which carries its children, clipping and input along
- Automatic layering: children draw above their parents (raise one further with `.layer(n)`), and visibility toggles on every element
- HiDPI: sizes and input are in logical pixels and follow the display scale, with text and edges drawn at full resolution (`ui.scale_factor()` for sizing images), and `ui.set_scale_factor(..)` to zoom the whole window at run time

**Widgets**, each configurable, with nothing hard-coded

- Basics: `Text`, `Rect`, `Circle`, `Ellipse`, `Triangle`, `Polygon`, `Star`, `Ring`, `Image`, `Panel` (a frame that takes children) and `ScrollArea` (a column or row that scrolls)
- Controls: `Button`, `Checkbox`, `Toggle`, `RadioGroup`, `Dropdown`, `Slider`, `ProgressBar`, `Tabs` and `HoverArea`, plus a `Tooltip` for any frame or text; any frame can block input to what is behind it (`block_input`), and any raw element can let it through (`block_under(false)`)
- Layout: `Splitter` (two panes with a draggable divider), `Modal` (a card over a backdrop that takes all input) and `Menu` (a context or drop-down menu opened at a point or under a node)
- `Icon`: 170 common icons from Lucide, drawn as text, for `Text`, `Span` and `Button` (the `icons` feature, on by default)
- `Markdown`: headings, bold, italic, strikethrough, code, links, quotes, lists with tasks, and rules from Markdown text, read with `pulldown-cmark` (the `markdown` feature, on by default)
- `VirtualList`: builds only the visible rows, which can differ in height, and follows the window size
- `TextInput`: single or multi-line, selection, word jumps, copy/cut/paste, IME composition for CJK and alignment, with `PasswordInput` for passwords; combined emoji and accents are edited as one character
- `Text` can be selected and copied unless `.selectable(false)`; double click takes a word, triple click everything up to the blank lines around it

**Input and updates**

- Click, hover, leave, move, drag, wheel, key, focus and blur callbacks, which can change any other element by id
- Window-wide `ui.on_keyboard_event` and `ui.on_mouse_event`, whatever is focused or under the cursor
- Focus from code (`ui.focus`, `ui.blur`), and Escape unfocuses
- Mouse cursors, including hiding it (`ui.set_cursor`), and window controls such as fullscreen (`ui.set_fullscreen`)
- Timed tasks (`after`, `every`, and `timeout` and `interval` for the whole window), and animations (`ui.animate(id, duration, Ease::Out, |ui, id, t| ..)`). Those of a node go away with it
- Draw hooks (`ui.add_on_draw`), per-node `on_update` handlers and `on_resize`
- Waking the UI from other threads, and messages from them handled on the UI thread (`ui.on_message`, with your own enum as the message)
- A close handler that can keep the window open (`ui.on_close`), window focus (`ui.on_window_focus`) and dropped files (`ui.on_file_drop`, on Wayland and X11)
- Adding and removing elements while the app runs
- Frames are drawn only when something changed
- A missing display or GPU is an error from `app.run()`, not a panic
- Configurable present mode and frame latency (`WgpuConfig`), and window size, minimum size and the app id in the app builder; `ui.window_size()` is the size asked for until the window exists
- A debug overlay in `DebugApp` (F12) with node bounds and what hit testing picks, compiled out of `App`, text reports of the tree and of a point (`ui.debug_tree`, `ui.debug_at`), and `App::new_any_thread` for tests

## Crates

The repository is a Cargo workspace of two crates:

| Crate | Path | What it is |
|---|---|---|
| `yoru` | `/` (widgets in `src/widgets/`) | What you depend on. Re-exports everything of `yoru-core` and adds `yoru::widgets` |
| `yoru-core` | `core/` | Elements (`Frame`, `RawText`, `StackLayout`, `GridLayout`), layout, input, the GPU renderer, `App` and `Ui` |

The widgets use only the public API of `yoru-core`, the same API you get. So a widget you write yourself, in your own crate, is the same kind of thing as the built-in ones. If you want none of the widgets (your own design system, or a different set), depend on `yoru-core` alone:

```toml
[dependencies]
yoru-core = { git = "https://github.com/metehan120/yoru" }
```

`yoru::App`, `yoru::Ui` and `yoru::utils` are the same types as `yoru_core::App` and so on, so a library written against `yoru-core` works in an app that uses `yoru`.

## How Yoru works

### F.R.A.M.E.

Yoru is built on **F.R.A.M.E.** architecture (named by me shush)

| | How it works | Why |
|---|---|---|
| **Framed** | Every element has a box with size, offset, layer, rotation and clip, which is what gets laid out and hit-tested | One set of rules for position, clipping, scrolling and input, whatever is inside the box |
| **Retained** | A tree of nodes that keeps its sizes until something changes, skips what is off screen, and draws an idle frame from the last frame's cached layers | An app that is not changing should cost close to nothing |
| **Adaptive** | `Fill`, `Px`, `Percent` and `Auto` sizing, grids that wrap to the width, `on_resize`, and lists that follow the window | The window's size is not known when the UI is written |
| **Mutable** | Widgets return handles with mutators (`set_text`, `set_style`, `set_on_click`...), so callbacks change a widget without knowing its parts | A change should cost one line, not a rebuild of the description |
| **Elements** | Everything is built from a small set of elements (frames, texts and layouts), and widgets are made of those | A small core to optimize, and no wall between built-in widgets and your own |

### What retained UI is, and why Yoru is a hybrid

There are two ways to build a UI.

- **Immediate mode** (egui, Dear ImGui): your UI code runs again for every frame, and describes what is on screen right now. Nothing is kept between frames except your own data. This is easy to write and to wire together, but the app keeps working even when nothing changes, and things like text selection or a caret have to be remembered by an id.
- **Retained mode** (Qt, GTK, the browser's DOM): you build the UI once, as a tree of widgets that stays alive, and you change the parts that need it. The toolkit remembers sizes, text and focus for you, and an idle app can do nothing. The usual cost is that wiring one widget to another gets awkward, since widgets are objects with owners.

Each side is good at what the other is bad at, so Yoru takes both. The UI is **retained**: a tree that stays, with cached sizes, saved text state, and no work when nothing changed. But it is changed the way immediate mode is: any callback can reach any element by a `Copy` id, and per-frame code (animations, dragging, a game loop) runs in draw hooks on the same tree, with no second mode.

**Intelligent mutables.** Changing an element does not mean saying what to redraw. `ui.frame_mut(id)` gives you the element itself, and Yoru notices what you did to it. Reading marks nothing, so a handler that only reads causes no redraw. A write marks the window to be laid out again, except that a change to a frame's style through `borrow_mut_style()`, or through the style a hover or click handler is given, only repaints and keeps the cached sizes. You change a field and Yoru picks the cheapest update it can.

Retained GUIs also have known problems, and Yoru tries to avoid them one by one:

| The usual problem | What Yoru tries |
|---|---|
| Widgets are objects with owners, so wiring one to another means `Rc<RefCell<..>>`, parent pointers and borrow checker fights | A node is plain data in an arena, reached by a `Copy` id. A closure captures the id, and `ui.frame_mut(id)` gets you the node |
| A callback cannot touch the tree it belongs to | A handler is lent the whole tree as `&mut Ui`, so it can add, remove or restyle anything, itself included |
| Dangling references to removed widgets | A stale id finds nothing, and removing a node removes its children, tasks and animations |
| Dynamic UI (popups, tooltips, lists) means add-and-remove bookkeeping | Nodes are added and removed on the live tree, `ui.clear_children` rebuilds a list, and `VirtualList` builds only the visible rows |
| Per-frame logic (animation, dragging, physics) does not fit event callbacks | Draw hooks, animations and `on_update` run each frame on the same tree, with no second mode |
| Custom widgets are second-class | Four public elements, and the built-in widgets use nothing else |
| Invalidation is easy to get wrong: stale pixels, missed marks | One dirty flag per window. Writing through `frame_mut` marks it, reading does not |

What it does not solve: keeping the UI in step with your data is still your job, a change costs in proportion to what is on screen, and there is no built-in accessibility support. [ARCHITECTURE.md](ARCHITECTURE.md) has the full list, and the data structures and reasons behind all of the above.

### Four elements

Every node is one of these:

| Element | What it is |
|---|---|
| `Frame` | A box: color, shape, border, gradient, shadow, texture, input handlers |
| `RawText` | Shaped text, selectable, with input handlers |
| `StackLayout` | Places its children in a row or column |
| `GridLayout` | Places its children in a wrapping grid |

All four share one `Geometry`: the size asked for, the offset, layer, rotation, clipping and scrolling, and where the last layout put it. A circle is a frame with a shape, an image is a frame with a texture, and a scroll area is a node whose geometry scrolls. Widgets are not a fifth kind. A `Button` is a frame with a text child and three handlers, and anything the widgets do, your own code can do through `yoru::raw_elements`.

### Nodes, ids and callbacks

Nodes live in an arena, and a `NodeId` is a small `Copy` number, so a closure can capture it freely. The id of a removed node finds nothing, so a stale id is harmless. `ui.frame_mut(id)` gives you a node to read or change, and the first write marks the window as changed.

A callback is stored on its node. When it runs, Yoru lends it the whole tree as `&mut Ui`, so it can add, remove or restyle anything, itself included, with no reference counting between widgets.

A `FrameMut` holds `&mut` to its element next to `&mut` to the tree, using `unsafe` inside. Miri reports no UB there under Stacked Borrows or Tree Borrows. You cannot remove a node you still hold, as the wrapper keeps the `Ui` borrowed.

> Ah also after fighting borrow checker I decided I know rust aliasing better and went for it and I was right...

### A frame

Nothing is drawn until something asks for it. The event loop sleeps until there is input, a window event, a due task, a `Waker` or a message from another thread, and keeps asking for frames only while an animation runs. When a frame is drawn:

1. Draw hooks, animations and update handlers run
2. The tree is laid out, only if something changed
3. The GPU gets the new layout if there is one, draws it in one render pass and presents it

There is no partial repaint. A change redoes the layout of everything visible, and an unchanged tree draws what is already on the GPU. Off-screen elements are skipped.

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

- **Ids instead of widget objects.** Wiring one widget to another is just capturing its id in a closure
- **One layer under the widgets.** Four elements, all public, so a custom control is not a second-class citizen
- **Immediate-style when you want it.** Draw hooks, springs and rebuilding a subtree work on the same retained tree, without a second mode
- **Cost follows what you do.** Nothing runs behind your back to find out what changed

The price is that keeping the UI in step with your data is your job. If you would rather have it derived from state automatically, iced, egui or Slint will suit you better. Yoru runs on Linux and Windows 11 only so far.

Built on [winit](https://github.com/rust-windowing/winit) 0.31 (a beta, used for its Wayland drag-and-drop; Yoru does its own drawing, so winit is mostly windowing and input and a beta should rarely cause trouble), [wgpu](https://github.com/gfx-rs/wgpu) and [cosmic-text](https://github.com/pop-os/cosmic-text).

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

## AI use

Yoru is built collaboratively with AI: the widgets and examples are written by AI, and much of the renderer is AI-assisted. Architecture, design direction, testing and benchmarking are mine.

Also, a small addition about the latest commit: the Yoru rewrite was handled by AI while I handled the direction of the AI. It’s not like I just said “rewrite Yoru”. It’s the same method used by established projects like Linux, Ladybird (browser engine), etc.
