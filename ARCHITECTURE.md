# Architecture

How Yoru is put together, for people who want to change it. It covers how the parts fit, the rules that must keep holding, and why things are this way. The [book](book/src/internals/overview.md) goes into more detail on each part, and the [README](README.md) says what Yoru is.

- [Crates](#crates)
- [Three decisions](#three-decisions)
- [From a click to pixels](#from-a-click-to-pixels)
- [The parts](#the-parts)
- [Rules to keep](#rules-to-keep)
- [`unsafe`](#unsafe)
- [Costs and limits](#costs-and-limits)
- [Testing](#testing)

## Crates

- **`yoru-core`** (`core/`) is everything but the widgets: elements, layout, input, the renderer, `App` and `Ui`.
- **`yoru`** (the root) re-exports all of it and adds `src/widgets/`.
- **`yoru-glass`** (`glass/`) is the glass widgets, built on the public API of the other two.

The widgets compile against the public API of `yoru-core` only. When one needs something private, that becomes a public method with a use of its own, not a back door. So a widget written in another crate is the same kind of thing as a built-in one.

Paths below are relative to `core/src/`, unless they start with `src/`.

| Path | What is there |
|---|---|
| `app.rs`, `window.rs` | The event loop, windows, requests between windows, `Waker` and `Mailbox` |
| `ui.rs` | `Ui`, the way into a window |
| `mutable.rs` | The wrappers that notice writes |
| `raw_elements/` | The four elements, `Geometry` and handler slots |
| `renderer/` | The tree: nodes, layout, painting, input, tasks, animations and hooks |
| `gpu/` | wgpu: pipelines, atlases and shaders |
| `access.rs`, `screen_reader.rs` | What a screen reader is told, and the connection to it |
| `states.rs` | Values kept in a window, for `ui.add_state` |
| `src/widgets/` | The built-in widgets, about one file each |

## Three decisions

1. **The UI is data.** Nodes are plain values in an arena, reached by a `Copy` id. Widgets do not own each other and are not reference counted.
2. **Changes are told, not found.** Anything that changes a node sets one flag for its window. Nothing diffs, and nothing searches the tree for what changed.
3. **A change redoes the visible tree.** There is no partial repaint, so there are no stale regions and no invalidation to get wrong. A try at partial repaints cost more than the full one in benchmarks.

```
 your code ──► Ui ──► Nodes ──► layout ──► Scene (layers + hit targets)
                        ▲                    │
   handlers, tasks,     │ one dirty flag     ▼  uploaded only when it is new
   animations, hooks ───┘                  GPU buffers ──► one render pass
```

One window is one `RenderTree` (`renderer/render_tree.rs`), which owns all of the above. Windows share the GPU device and nothing else in the tree.

## From a click to pixels

What happens when a click handler changes a label:

1. **The event arrives.** winit wakes the loop, and `App` (`app.rs`) passes the press to the window's `RenderTree`.
2. **The target is found.** `top_where` (`renderer/input/mod.rs`) looks at the hit targets the last layout recorded near the cursor. The highest layer wins, then the one painted last.
3. **The handler runs.** It is taken out of its node and called with `&mut Ui` over the whole tree, then put back.
4. **The write is noticed.** `ui.text_mut(label)` returns a wrapper, and the first write through it sets `dirty` and drops the cached sizes.
5. **A redraw is asked for,** since the handler marked the tree.
6. **The frame is prepared.** `RenderTree::prepare` runs draw hooks, animations and update handlers, then lays the tree out because it is dirty. Layout places each visible node and paints it into the `Scene` in the same walk. Layout hooks run after it.
7. **The GPU gets the new scene** and draws it, in one render pass unless there are backdrops.
8. **The loop sleeps** until the next event, due task or wake.

A frame drawn with nothing changed skips the layout and the upload, and draws what is already on the GPU.

## The parts

### Elements and the tree

`raw_elements/`, `renderer/arena.rs`, `renderer/nodes.rs` · [book](book/src/internals/tree.md)

A node is a `Frame`, a `RawText`, a `StackLayout` or a `GridLayout`. All four have a `Geometry`: the size asked for, offset, layer, rotation, clip and scroll, and where the last layout put it. A circle is a frame with a shape, an image is a frame with a texture, and a button is a frame with a text child and handlers.

What the tree asks of an element is the `ElementKind` trait. It has no default methods, so a new element does not compile until it answers every question.

A `NodeId` is a slot index and a generation. Removing a node bumps the generation, so old ids find nothing, even after the slot is used again. Calls on a dead id do nothing. Nodes store their parent's id and never change parents. Removing one removes everything under it, with their tasks and animations.

### Noticing changes

`mutable.rs`, `renderer/nodes.rs` · [book](book/src/internals/changes.md)

`Nodes` has a `dirty` flag and a `sizes` counter. A **relayout** sets the flag and bumps the counter. A **repaint** only sets the flag, for changes that cannot affect a size.

Each node caches the size it wants, together with the counter's value at the time. The cache counts only while the two are equal, so forgetting every size is one increment.

Reading through a wrapper marks nothing. Writing asks for a relayout, except through `borrow_mut_style()` on a frame, which only repaints. Handlers on raw elements get tracked copies of their node's style and geometry, which are written back and marked in the same way.

### Layout

`renderer/draw.rs`, `renderer/layout.rs` · [book](book/src/internals/layout.md)

One recursive walk places every node and paints it. `Px` is itself, `Fill` and `Percent` come from the parent, and `Auto` is measured from the content.

**Culling.** A child that cannot be seen is skipped with everything in it. The exception is a child with an `Auto` height that got a new width: it is walked once, so its texts wrap and the height of the content is right.

**Settling.** Some sizes depend on the layout they are part of, such as the height of a wrapped text or the end of a scroll area. The pass then runs again, up to three times. If that is not enough, the tree stays dirty and the next frame goes on.

### Painting

`renderer/scene.rs`, `renderer/paint.rs` · [book](book/src/internals/painting.md)

A `Scene` holds layers and hit targets. In one layer, rects draw first, then images, then text, and the next layer goes over all of it. Children draw one layer above a parent that is a `Frame`, and a node's own `layer` is added to that.

Hit targets go into a grid of 64 pixel squares, so an event only looks at what is near the cursor and never walks the tree.

### The GPU

`gpu/` · [book](book/src/internals/gpu.md), [text](book/src/internals/text.md)

- **Rects** are instanced quads. Corners, borders, shadows and shapes are signed distance fields in the shader.
- **Rounded clips** travel with the transform a rect, image or glyph already points to, and the same shaders cut to them. They add no pass and no texture.
- **Backdrops** read what the lower layers drew, so a layer with one starts a new render pass, but only when something below it changed. Otherwise the blurred texture of an earlier frame is used again. Only the areas around the glass, up to 4 where it is far apart, are shrunk for blurring, and they are copied only for glass that is sharp or blurred less than 4 pixels.
- **Text** is shaped by cosmic-text and drawn from a glyph atlas. Shaped texts are kept between frames.
- **Images** share atlas pages. With the `thread-pool` feature, one worker thread makes the pages and writes the pixels, in the order asked for. The UI thread reserves the space.
- **Canvas** lends its closure an encoder and a texture. **In-place textures** are bound as they are, with no copy.

Each pipeline keeps the instances of all layers in one buffer, and a layer is a range of it.

### Input

`renderer/input/` · [book](book/src/internals/input.md)

An event goes to one node and does not bubble. A target hides what is behind it unless it has `block_under(false)`. The wheel and pinches are the exception: they go down the targets, highest layer first, until something uses them or a node with `block_input` stops them. A scroll made with fingers glides on after they are lifted. Keys go to the focused node, and a hidden one loses the focus instead. Window-wide handlers run whatever is focused.

### Screen readers

Yoru cannot know what an app builds out of frames, so it does not guess: the app says what its nodes are with `Ui::access`, which is kept on the node and goes away with it. After a frame, `renderer/input/access.rs` goes through only those nodes and sends the ones that differ from what was sent before. Behind the `accessibility` feature.

### Time and threads

`renderer/tasks.rs`, `renderer/animation.rs`, `renderer/hooks.rs`, `app.rs` · [book](book/src/internals/frame.md)

Your handlers all run on the UI thread. The loop is told when the next task is due and sleeps until then. It only asks for frame after frame while an animation runs or a scroll glides on.

A message from `ui.on_message` is a task with no due time. `Mailbox::send` queues the message, sends the task's id to the event loop and wakes it, and the loop makes that task due.

### Without a window

`headless.rs` · [book](book/src/debugging.md)

`Headless` is a `RenderTree` with an offscreen `Gpu` and no window, driven through the same calls the app makes: `keyboard`, `button`, `pointer_moved`, `scroll`. The frame is encoded as for a window, into a texture that is read back. Its `Clock` can be held, so time passes only when told to. Behind the `headless` feature, without which the clock is nothing and `now` is `Instant::now`.

### Windows

`window.rs`, `app.rs` · [book](book/src/windows.md)

A callback only has its own window's tree. What it asks of another window, or of the app, goes into `requests`, and `App::serve` handles it before the loop sleeps. The tree of a new window is built at once, and the window itself is opened when the request is served.

## Rules to keep

These are easy to break without a compile error.

- **A handler is out of its slot while it runs.** It is put back only if it was not replaced and its node still exists.
- **Do not hold a `RefCell` borrow while calling the user's code.** It can come back in through the same handle.
- **An edit through `Ui` wins over a handler's copies.** `touched` keeps the older copies from being written over it.
- **Sizes are not final in a `stale` pass.** Do not clamp a scroll position to them.
- **A position is only fresh for what was drawn.** A culled node keeps its last `pos`.
- **Never reach a node through the tree while a wrapper holds its element.** See below.
- **A window's waker is set before user code gets its `Ui`.** A `Mailbox` keeps a copy of it.
- **The image thread is joined when it is dropped.** It holds the GPU device, and letting go of it while the process exits can crash.
- **A repeating task has a shortest period,** or the loop would never sleep.

## `unsafe`

`FrameMut` and the wrappers like it hold `&mut` to an element, and `&mut` to the tree that element is in. The borrow checker cannot see that they do not overlap, so `TreeCell` (`ui.rs`) makes the pair with `unsafe`. Two things keep it sound:

- **The element cannot move or be removed.** A wrapper borrows the `Ui`, so the compiler rejects adding or removing nodes while one is held.
- **Marking never touches a node.** `relayout_mutator` and `repaint_mutator` only write `dirty` and `sizes`, which are not in the arena's buffer. The checked `relayout` looks the node up, which would alias the element.

After changing `mutable.rs` or `TreeCell`, run the wrapper tests under Miri, with both models:

```sh
MIRIFLAGS="-Zmiri-disable-isolation" cargo +nightly miri test -p yoru-core --lib an_element_stays_writable
MIRIFLAGS="-Zmiri-disable-isolation -Zmiri-tree-borrows" cargo +nightly miri test -p yoru-core --lib an_element_stays_writable
```

With the `accessibility` feature, macOS has one more block, which hands the view of a window to AccessKit (`screen_reader.rs`).

`Ui::raw_window` and `Ui::set_run_in_background` are also `unsafe`, as contracts and not for memory safety. More in the [book](book/src/internals/soundness.md).

## Costs and limits

- **A change costs what is on screen,** not what changed. Culling and `VirtualList` keep that bounded.
- **A new width costs the whole content.** Texts out of view in a scroll area are wrapped again too. `VirtualList` only has the rows near the view.
- **A new `VirtualList` row with wrapped text gets its height a frame late.** Rows are built a little before they come into view, which normally hides it.
- **Overlapping siblings share a layer,** so a text of the lower one draws over the rect of the upper one, unless the upper one has a higher `layer`.

The book has the [full list](book/src/contributing/limits.md).

## Testing

```sh
cargo test --workspace -- --test-threads=1
```

Leave out `--test-threads=1` and the run can crash: each GPU test opens a Vulkan instance of its own, and many at once can crash in the Vulkan loader or driver. An app opens one.

- **Unit tests** are in a `test.rs` in the module's folder. Tests of the core as a user sees it are in `core/tests/`.
- **Widget tests** are in `src/widgets/`. Those that need the tree use `yoru_core::testing`, which only exists with the hidden `testing` feature.
- **Most tests need no window or GPU.** They build a `RenderTree` and drive it directly. Layout has to measure text, so its tests use an offscreen GPU and skip themselves where there is none.
