# Architecture

How Yoru is put together, from the event loop down to the GPU. The README says what Yoru is; this says how it works and why it is shaped this way. File names are relative to `src/`.

- [The shape of it](#the-shape-of-it)
- [Elements](#elements)
- [Nodes and the arena](#nodes-and-the-arena)
- [`Ui`: the only way in](#ui-the-only-way-in)
- [States](#states)
- [Telling the tree something changed](#telling-the-tree-something-changed)
- [Handlers](#handlers)
- [A frame](#a-frame)
- [Layout](#layout)
- [Painting: scene, layers and hit targets](#painting-scene-layers-and-hit-targets)
- [The GPU](#the-gpu)
- [Input](#input)
- [Time: tasks, animations, hooks and wakers](#time-tasks-animations-hooks-and-wakers)
- [Windows](#windows)
- [Soundness and `unsafe`](#soundness-and-unsafe)
- [Retained, trying to avoid the usual limits](#retained-trying-to-avoid-the-usual-limits)
- [What it costs](#what-it-costs)
- [Testing](#testing)

## The shape of it

```
 your code ──► Ui ──► Nodes (arena of elements) ──► layout ──► Scene (layers + hit targets)
                         ▲                                           │
   handlers, tasks,      │ one dirty flag                            ▼  only when the layout is new
   animations, hooks ────┘                                    GPU instance buffers ──► one render pass
```

One window is one `RenderTree` (`renderer/render_tree.rs`). It owns everything that window needs: the nodes, the scene, input state, hooks, tasks, animations and the GPU state. Several windows share one GPU device and nothing else.

The whole design follows from three decisions:

1. **The UI is data.** Nodes are plain values in an arena, reached by a `Copy` id. There are no widget objects with owners, no parent pointers and no reference counting between widgets.
2. **Changes are told, not found.** Anything that changes a node sets one flag for the window. Nothing diffs, and nothing walks the tree to discover what changed.
3. **A change redoes the visible tree.** There is no partial repaint. In exchange there are no stale regions, no missed invalidations and no per-node bookkeeping to keep consistent.

## Elements

`raw_elements/` holds what a node can be. There are four, in one enum (`raw_elements/mod.rs`):

| Element | Holds |
|---|---|
| `Frame` | style (color, radius, border, gradient, shadow, shape, texture), handlers, flags (`block_input`, `focus_on_click`, `escape`) |
| `RawText` | the text and its style, selection and handlers |
| `StackLayout` | axis, gap, padding, alignment, justification |
| `GridLayout` | columns or minimum cell width, gap, padding |

Each has a `Geometry`: the size asked for (`Px`, `Fill`, `Percent`, `Auto`), the offset, layer, rotation, clip and scroll, plus what the last layout wrote back (position, size, content size). Layout and hit testing only ever look at geometry, which is why one set of rules covers position, clipping, scrolling and input for everything.

A circle is a frame with a shape, an image is a frame with a texture, and a scroll area is a node whose geometry scrolls. Widgets (`src/widgets/`, in the `yoru` crate) are builders that add some of these four to a `Ui`. They have no private access: a `Button` is a frame, a text child and three handlers, and `VirtualList` is written entirely against the public `Ui`. A widget you write yourself is the same kind of thing as the built-in ones.

`Frame` and `RawText` share the `Styled` trait, which exposes `(style, geometry, handlers)` so that input code can be written once for both.

What the tree asks of an element (its geometry, visibility, whether it listens, takes input, blocks input, its cursor and so on) is the `ElementKind` trait. Every element implements all of it, with no defaults, and `#[enum_dispatch]` on `Element` forwards each call to the variant. A new element therefore does not compile until it has answered every question, where a `_ =>` arm would have given it a quiet default.

## Nodes and the arena

```
NodeId { index: u32, generation: u32 }        8 bytes, Copy

Arena   { slots: Vec<Slot>, free: Vec<u32>, floor: u32 }
Slot    { generation: u32, node: Option<Node> }
Node    { element, parent, root, children: Vec<NodeId>, wanted: Cell<Option<(u64, Vec2)>> }
Nodes   { arena, roots: Vec<NodeId>, dirty: bool, sizes: u64 }
```

`renderer/arena.rs`, `renderer/nodes.rs`.

- **Lookup is an index.** `slots[id.index]`, then a generation compare. No hashing.
- **Removal bumps the slot's generation**, so every old copy of the id stops finding anything, even after the slot is reused. A slot that runs out of generations is retired instead of reused, so an old id can never match again.
- **Methods given a dead id do nothing** and say so in their return value. A closure that captured an id of a node that was since removed is harmless, and so is adding under a removed parent: nothing is added and the id returned finds nothing.
- **Removing a node lets go of it**: if it was focused, hovered, selected or holding a drag, that is cleared, and the input method is turned off.
- **Removing a node removes its subtree** with an explicit stack (deep trees cannot overflow the call stack), and drops the tasks and animations owned by anything removed (`drop_orphans`).
- **`root` is stored at insert**, copied from the parent, since nodes never change parents. `ui.root_of(id)` is a field read.
- **Roots are a `Vec`**, not arena entries, because their order is their draw order: all roots start at layer 0, so a popup added later draws over earlier roots.
- **`shrink` cuts empty slots off the end.** A live node cannot move, because ids hold the index, so a node in the last slot keeps everything before it. `ui.shrink_memory()` calls it.

## `Ui`: the only way in

`Ui` (`ui.rs`) is a handle to one window's tree plus the parent that new nodes go under:

```rust
pub struct Ui<'a> {
    tree: TreeCell<'a>,        // the window's RenderTree
    parent: Option<NodeId>,
}
```

`ui.frame(...)`, `ui.text(...)`, `ui.stack(layout, |ui| ..)` insert a node under the current parent and return its id. `ui.child_of(id, |ui| ..)` runs a closure with `id` as the parent, which is how a subtree is added later. Builders and closures nest the way the UI does, but this is ordinary code that runs once. Nothing calls those closures again.

A node's `layer` counts from its parent's: layout draws it at the parent's layer, plus one if the parent is a `Frame`, plus its own `layer`. That is how children draw over their parent without anyone setting layers by hand, and since it is worked out in every layout, changing a node's layer later moves everything inside it too.

## States

`ui.add_state(value)` keeps a value in the window's `StateTree` (`states.rs`) and returns a `SharedState` with a `StateId`. The tree is a `Vec` of slots, and an id is a slot number plus a generation, as for nodes: a removed state's id finds nothing even once its slot is reused, and each window's ids start at a different generation, so an id from another window finds nothing either.

A state is stored as an `Rc<RefCell<T>>`, type-erased as `Rc<dyn Any>`, and the tree is its only owner until `ui.shared_state(id)` clones the `Rc`. That is what lets `ui.state_mut(id)` lend a plain `&mut T` with no runtime check: it uses `Rc::get_mut`, which only succeeds while the tree is the only owner, and then `RefCell::get_mut`. The `State` it returns borrows the `Ui`, so the borrow checker keeps access to one place at a time. While a `SharedState` is alive, `state_mut` returns `None`. The whole thing is safe Rust, with no `unsafe`.

## Telling the tree something changed

There is one dirty flag per window and one counter for cached sizes, both on `Nodes`.

```rust
nodes.dirty: bool    // the tree has to be laid out and drawn again
nodes.sizes: u64     // the version of the cached sizes
```

- **`relayout`**: for a change that can affect a size. Sets `dirty` and bumps `sizes`.
- **`repaint(id)`**: for a change that cannot affect any size (a text selection, for example). Sets `dirty` only, and only for a live node.
- **`relayout_mutator`** and **`repaint_mutator`**: `relayout` and `repaint` for a node known to be alive. They write one or two fields and never touch a node, which matters for the aliasing rules below.

Each node caches the size it asks for (`Node::wanted`), tagged with the `sizes` value it was measured at. A cache entry counts only if its tag equals the current counter, so **invalidating every cached size is one increment**. The alternative, clearing each ancestor's cache from the edited node upwards, is a walk on every write.

The cost of that choice: after a size-affecting change, the next layout re-measures every `Auto` size it needs, not only the edited node's ancestors. Measuring is arithmetic over the nodes the layout visits anyway.

### Mutating through wrappers

`ui.frame_mut(id)`, `text_mut`, `stack_mut` and `grid_mut` return `FrameMut`, `TextMut`, `StackMut` and `GridMut` (`mutable.rs`, one macro). Each derefs to its element:

```rust
if let Some(mut frame) = ui.frame_mut(card) {
    frame.style.color = Color::hex(0xFFB454);   // the first write marks the tree
    frame.geometry.width = Size::Px(160.0);
}
```

- **Reading marks nothing.** `Deref` just returns the element.
- **The first write marks the tree**, through `DerefMut` or `borrow_mut()`. Later writes through the same wrapper cost nothing extra.
- **`borrow_mut_style()` and `borrow_mut_geometry()`** borrow one part and mark by what it can change. Geometry asks for a layout. A frame's style only asks for a repaint, so the cached sizes survive; a text's style asks for a layout, since its font size can change its size. The wrapper remembers the most it has asked for and marks again only when a write asks for more. Writing through `DerefMut` (`frame.style.color = x`) borrows the whole element and asks for a layout, so the cheap path is opt-in. Stack and grid wrappers have no style, so only `borrow_mut_geometry`.
- **`#[inline(always)]`** is on `mark`, `borrow_mut`, `borrow_mut_style`, `borrow_mut_geometry` and `deref_mut`, and `#[inline]` on the reads, so a call from another crate is inlined and marks right after each other have a chance to fold into one store.
- **`no_relayout()`** returns a wrapper whose writes do not mark, for code that writes many things and calls `ui.relayout()` once, or that changes something that should not cause a redraw. `VirtualList` repositions its rows this way.
- **`ui.relayout()`** asks for a layout directly.

The wrapper holds `&mut` to its element and to the tree it lives in. See [Soundness](#soundness-and-unsafe) for why that is allowed.

## Handlers

A handler is a `FnMut` stored in a slot on its node (`raw_elements/events.rs`: click, hover, leave, focus, blur, drag, move, key, text, wheel, mouse, update). To run one, Yoru:

1. takes it out of its slot,
2. calls it with `&mut Ui` over the **whole** tree,
3. puts it back, unless it was replaced meanwhile or its node is gone.

That is why a callback can add, remove or restyle anything, including itself, with no sharing between widgets: while it runs, it is not part of the tree.

Handlers on raw elements (`on_click`, `on_hover` and the like) also get **copies** of the node's own style and geometry, as `StyleMut` and `GeometryMut`:

```rust
frame.set_on_hover(|ui, (mut style, _)| style.color = HOVER);
```

`fire_on` (`renderer/input/mod.rs`) works like this:

1. copy the node's style and geometry onto the stack,
2. wrap them in `Tracked`, which records what a write asks for in a shared `Change` cell (`None`, `Paint` or `Layout`, the largest wins) and ignores reads,
3. run the handler,
4. if something was written and the handler did not edit its own node through `Ui` meanwhile (`touched`), write the copies back,
5. mark the tree by what was asked: nothing for `None`, `repaint` for `Paint`, `relayout` for `Layout`.

A geometry write asks for a layout. A style write on a `Frame` only asks for a repaint, since no frame style can change a size, so the cached sizes survive a hover colour. A style write on a `RawText` asks for a layout, because the font size can change its size. A handler that only reads causes no redraw. The copies exist so the handler can have both its own style and the full `&mut Ui`: a `&mut` into the arena next to a `&mut Ui` over the same arena would dangle as soon as the handler added a node and the `Vec` grew.

`touched` covers the case where a handler reaches its own node through `Ui` (`frame_mut(own_id)`) while also holding the copies. The `Ui` edit wins, and the stale copies are not written over it.

## A frame

`ControlFlow::Wait` is the default (`app.rs`). The loop sleeps until there is input, a window event, a due task or a `Waker`, and keeps asking for frames only while an animation runs. When a window is asked to redraw, `RenderTree::draw` runs:

```
1. draw hooks        what they change is part of this frame
2. animations        what the hooks started already moves
3. update handlers   per-node on_update
4. layout            only if nodes.dirty, then run layout hooks once
5. GPU               upload only if the layout is new, then one render pass and present
```

An idle frame skips step 4 and the upload in step 5 and draws the layers already on the GPU. A draw hook runs when a frame is drawn but does not cause one; something that has to keep moving from a hook asks for the next frame with a `Waker`.

## Layout

`renderer/draw.rs`, `renderer/layout.rs`. One recursive walk from the roots places every node and, in the same visit, writes its draw items to the scene (`Scene::paint`). There is no separate measure pass over the whole tree and no separate paint pass.

**Sizes.** `Px` is itself, `Fill` and `Percent` resolve against the parent, `Auto` is measured from the children (`Nodes::wanted_of`), cached as described above, and a text from its shaped lines: unwrapped for an `Auto` width, wrapped to its width otherwise. Measuring uses the drawing cache, so it takes the `Gpu`. `Auto` children are only measured when a side asks for it. A hidden child takes no room and no gap: stacks and grids count only the children that are visible (`Nodes::shown`).

**Flow.** A node places its children one of three ways (`Flow`): `Free` (each at its own offset), `Stack` (row or column with gap, padding, alignment and justification; `Fill` children share what is left, computed by `share`), or `Grid` (a wrapping grid whose columns come from a fixed count or a minimum cell width).

**Context.** Each node passes down a `Context { clip, layer, transform }`. A node with `clip` or scrolling narrows the clip for its children. A node with rotation pushes a transform, which carries its children, their clipping and their hit testing.

**Culling.** Before visiting a child, `reaches` checks whether any part of it can be seen inside the clip, counting its shadow and rotation. A child that cannot is skipped with its whole subtree. The exception is a child with an `Auto` height that got another width than last time: it is walked once, so the texts in it wrap to that width and the height of the content is right. Off-screen elements cost about 15 ns each, and a scrolled list never pays for the part out of view.

**Settling.** Some results depend on the layout they feed: an `Auto` grid sizes its columns from the previous frame's width, and a scroll offset can become invalid when the content shrinks. When that happens the pass marks itself unsettled and runs again, up to three passes. If it still has not settled, the tree stays dirty and the next frame continues. A grid only asks for another pass when its own size depends on its width (an `Auto` side and a width that is not `Px`) and that width changed. A grid that changes size drops the cached sizes again (`sizes` is bumped) before the next pass. A text with a `Fill` or `Percent` width and an `Auto` height does the same when its width changed, since it was measured at the last one. The sizes of such a pass are not final, so it leaves scroll positions alone.

## Painting: scene, layers and hit targets

`renderer/scene.rs`, `renderer/paint.rs`. A layout fills a `Scene`, and `paint` turns the elements into its draw items:

```rust
Scene {
    layers: Vec<Layer>,         // Layer { rects, images, texts }
    transforms: Vec<Transform>, // rotations, referenced by index
    stops: Vec<GradientStop>,   // for gradients with more than two colors
    targets: Vec<Target>,       // hit targets, in paint order
    cells: Vec<Vec<u32>>,       // a grid over the window, for finding targets near a point
    fresh: bool,                // the GPU has not seen this layout yet
}
```

- A **layer** is one stacking level. Within it, rects draw first, then images, then text; the next layer goes over all three. Overlapping siblings in the same layer therefore do not cover each other the way you might expect, and the one on top needs a higher layer.
- **Scrollbar thumbs** go over the highest layer anything inside the scrolling node reaches, so its content cannot cover them, while higher layers, such as a popup's, do.
- `Scene::begin` clears the layers but keeps their capacity, so a steady-state layout allocates nothing.
- **Hit targets are recorded during layout**, in paint order, with their layer, clip, transform and box. Input never walks the tree.
- **A grid of 64-pixel squares** over the window holds the targets that touch each square. A pointer event reads one square, so its cost follows the targets near the cursor, not the total. With no window size, or more than 65,536 squares, the grid is skipped and every target is checked.
- `fresh` is set by a layout and cleared once the GPU has uploaded it. It is the only thing that decides whether a frame uploads.

## The GPU

`gpu/`. wgpu, one render pass per frame.

**Rects** are instanced quads. Corner radii (each corner its own), borders, shadows, gradients and shapes (circle, ellipse, triangle, polygon, star, ring, pie slice) are signed distance fields evaluated in the fragment shader, so edges stay sharp at any scale and a shape is one instance, not a mesh.

**Instance buffers** (`gpu/instances.rs`): each pipeline has one buffer holding every layer's instances back to back, plus the end offset of each layer. Each populated instance buffer is updated with one queue write. Images and glyphs are already packed; separate rect layers are copied directly into WGPU staging memory. Buffers grow to the next power of two only when needed. Drawing layer `i` is a range of that buffer.

**The pass**: for each layer in order, rects, then images, then text, each as one instanced draw. Binding state is tracked, so unchanged pipelines are not rebound.

**Text** is shaped and wrapped by cosmic-text and drawn by Yoru. A shaped text is kept while it is on screen, and a changed one reshapes only the lines that changed. Glyphs are rasterized into an atlas (etagere) that evicts the least recently used glyph, and never one used in the current frame. The quads of a text are kept from the last build, and a text that is equal to the one at the same place in the list takes them over with a copy instead of building them again, so a frame where only a rect changed barely touches text. If a glyph is evicted while a taken-over quad points at it, the frame is built again without taking anything over. Span backgrounds, underlines and strikethroughs are solid quads in the same draw as the glyphs.

**Images** share atlas pages: 4096 × 4096 textures made when no page has room and freed 5 seconds after they empty, with a page of its own size for an image bigger than one. A layer draws one batch per page. With the `thread-pool` feature, making pages and writing pixels run on one worker thread (`gpu/image_worker.rs`) that takes jobs in order; the UI thread keeps the allocator and reserves space at once. Their space is freed when the node holding them is removed or their pixels are replaced. A texture's pixels come from one of three places (`Pixels`): RGBA bytes on the CPU, uploaded once with `write_texture`; a `wgpu::Texture` from the same device (`Image::set_gpu_texture`), copied into the atlas with `copy_texture_to_texture` so the pixels never visit the CPU; a texture drawn in place (`Image::set_gpu_texture_in_place`), which is bound as it is, with no copy and no atlas space, so it can be larger than the atlas; or a `Canvas`. An in-place image gets its own draw call, after the atlas images of its layer. A `Rgba8Unorm` one is decoded from sRGB in the shader. The GPU copy needs `Rgba8Unorm` or `Rgba8UnormSrgb` with `COPY_SRC` and is checked first, so a texture that does not fit changes nothing.

**Canvas** is the way to draw with your own wgpu. When its node is painted, the closure gets a `CanvasTarget` (device, queue, an encoder and a texture the size of the node in physical pixels, kept between frames and recreated on resize), records its commands, and the same encoder then copies the result into the atlas and is submitted. Its image is released and made again once per layout, so a canvas draws whenever the window draws; `Canvas::redraw` or `ui.animate` ask for a frame when nothing else changed. It runs during the layout walk, so it costs GPU time on any dirty frame.

**Foreign textures.** Yoru asks wgpu for `VULKAN_EXTERNAL_MEMORY_DMA_BUF` when the adapter has it, so another API's output can be imported without a copy. `ui.gpu()` returns the device and queue to make textures with, and `yoru::wgpu` is the pinned wgpu. `apps/yoru-media-player` is the worked example: mpv decodes with VA-API and renders with OpenGL into a texture exported as a dmabuf, which wgpu imports through `texture_from_dmabuf_fd` and `set_gpu_texture_in_place` shows. Frames stay on the GPU from decoder to screen. The import takes single-plane buffers only, and the app has to make its own graphics context current before using it, since the window's graphics start later and can unbind it.

**An idle frame** acquires the surface texture, encodes the pass over the buffers already uploaded, submits and presents. No layout, no upload, no CPU-side instance work.

Sizes and input are in logical pixels and follow the display scale; text and edges are drawn at full resolution.

## Input

`renderer/input/`.

**Hit testing** looks at the on-screen hit targets near the cursor, not the tree. Among the targets under the cursor that want the event, the one on the highest layer wins, and among equals the one painted last. A node with `block_input` that does not want the event still hides what is behind it, which is how popups and modals work. Any hit target also hides the clicks, hover, drags and selection it does not take from everything behind it, its parent included, unless it has `block_under(false)`; the wheel passes, so scroll areas full of buttons still scroll. The targets near the cursor come from the grid in the scene, so a lookup takes under a microsecond even with 100,000 targets, and the grid is only refilled when the layout changes.

**No bubbling.** An event goes to the one node that wants it. A wheel can pass through to what is behind when its handler returns false. It starts at the highest layer, like every other event, and stops at a node with `block_input`.

**Focus** goes to a text input on click, and to anything marked `focus_on_click`; the rest are focused from code (`ui.focus`). Escape unfocuses unless the node asks to stay focused.

**Text selection and IME** are handled per `RawText` and `TextInput`: a press selects, double click takes a word, triple click a block, and the input method's composition text reaches the focused node through `text`. Combined emoji and accents are edited as one character.

**Window-wide handlers** (`ui.on_keyboard_event`, `ui.on_mouse_event`, `on_file_drop`, `on_window_focus`, `on_close`) run for every event whatever is focused or under the cursor.

## Time: tasks, animations, hooks and wakers

All of it runs on the UI thread, with no thread or sleep of its own.

- **Tasks** (`renderer/tasks.rs`): `ui.after` and `ui.every` store the due time. The event loop is told the nearest due time (`ControlFlow::WaitUntil`) and runs due tasks when it wakes. A task from `after` or `every` belongs to a node and is dropped with it; one from `timeout` or `interval` belongs to the window. A repeating task has a minimum period so it can never stop the loop from sleeping.
- **Animations** (`renderer/animation.rs`): `ui.animate(id, duration, ease, f)` calls `f(ui, id, t)` once per frame with `t` eased from 0 to 1. While one runs, the loop keeps asking for frames. They stop with `ui.cancel` or with their node.
- **Draw hooks** (`ui.add_on_draw`): run at the start of every frame that is drawn.
- **Layout hooks** (`ui.add_on_layout`): run once after layout on frames that lay out the tree. Edits that dirty the tree are laid out on the next frame.
- **Update handlers** (`on_update`): per node, run each frame after the animations.
- **Debug overlay** (`renderer/debug.rs`): `App<DEBUG>` is a type with a const, and `DebugApp` is `App<true>`. `RenderTree::draw::<DEBUG>` builds the overlay's layer and appends it before the GPU draw only when `DEBUG` is set, so an `App` has none of its code. Nothing is recorded during layout: the overlay walks the tree afterwards and reads each node's geometry. `debug_tree` and `debug_at` are on `Ui` and read the same way. `App::new_any_thread` allows an app to be built off the main thread for tests.
- **Waker**: `app.waker()` is `Send`, and `request_redraw` from another thread wakes the loop.
- **Messages** (`ui.on_message`, `app.rs`): a task with no due time, which the scheduler runs only after `wake`. The handler and the `mpsc::Receiver` live in the task on the UI thread, and the `Mailbox` (a `Sender`, a `Waker` and the `TaskId`) goes to other threads. `send` queues the message, pushes the `TaskId` onto the waker's ready channel and wakes the loop. `proxy_wake_up` reads that channel and makes just those tasks due, and `about_to_wait` runs them, so a busy mailbox does not make other tasks poll. A task that waits to be woken sets no deadline, so the loop still sleeps. The queue has no bound.

Immediate-style code, such as a game's per-frame logic or a spring, lives in hooks and animations and edits the same retained tree through the same wrappers. There is no second mode.

## Crates

Yoru is a workspace of two crates. `yoru-core` (`core/`) is everything except the widgets: the arena, elements, layout, painting, input, the GPU renderer, `App` and `Ui`. `yoru` (the root) depends on it, re-exports all of it (`pub use yoru_core::*`) and adds `yoru::widgets`.

The split is enforced by the compiler: the widgets compile against the public API of `yoru-core` only. Where they needed something that was crate-private it became a public method (`Ui::at_root`, `Ui::area`, `add_on_hover` and `add_on_leave` on `Frame` and `RawText`), not a back door.

The core's own tests live next to the code in `core/`. Tests that need both the widgets and tree internals (hit targets, the scene) are in `src/widgets/core_test.rs` and `src/widgets/test.rs`, and reach the internals through `yoru_core::testing`, which exists only under the hidden `testing` feature and is not API. `yoru-core`'s doc examples import from `yoru`, which is a dev-dependency of it; this is the one place the two crates depend on each other, and only for tests.

## Windows

Each window has its own `RenderTree`, and all of them share one GPU device. A callback holds only its own window's tree, so work for another window is queued with `ui.in_window(id, f)` and runs right after, from the app's request queue (`window.rs`). Fonts loaded in one window are handed to the others. Closing the main window quits.

## Soundness and `unsafe`

There are two kinds of aliasing here, and only one needs `unsafe`.

**Handlers' style and geometry** are tracked copies on the stack. Nothing aliases, and no `unsafe` is involved.

**`FrameMut` and the other element wrappers** hold `&mut` to an element and `&mut` to the tree that element lives in:

```rust
pub struct FrameMut<'a> {
    element: &'a mut Frame,
    tree: &'a mut RenderTree,
    marked: Change,   // the most the tree has been marked for through this wrapper
}
```

The borrow checker cannot see that the two are disjoint, because both come through `&mut RenderTree`: the element lives in a heap buffer owned by the arena, and the wrapper only ever writes `nodes.dirty` and `nodes.sizes`, which are inline fields. Yoru builds the pair with `unsafe` through `TreeCell` (`ui.rs`), a window's tree behind an `UnsafeCell`.

What keeps it sound:

- **The element cannot move or die while the wrapper lives.** `frame_mut` takes `&mut Ui` and the wrapper borrows from it, so the compiler rejects `ui.remove_element(id)` or `ui.frame(..)` while you hold one. A handler gets copies, not a wrapper, for exactly this reason.
- **Marking never borrows a node.** The wrapper calls `relayout_mutator` or `repaint_mutator`, which write the flags and do nothing else. The checked `relayout` calls `contains`, which creates a `&Node` over the very `Frame` the wrapper holds `&mut` to. Miri flags that, under Stacked Borrows after one write, and under Tree Borrows after a write followed by an explicit `relayout()` and another write.

Miri reports no undefined behaviour under either Stacked Borrows or Tree Borrows for the `FrameMut` tests (`only_writes_through_an_element_mark_the_tree`, `an_element_stays_writable_after_marking`). The other wrappers come from the same macro. The rule to keep when changing `mutable.rs`: never reach a node through `tree` while the element is held.

Running it:

```sh
MIRIFLAGS="-Zmiri-disable-isolation" cargo +nightly miri test --lib an_element_stays_writable
MIRIFLAGS="-Zmiri-disable-isolation -Zmiri-tree-borrows" cargo +nightly miri test --lib an_element_stays_writable
```

The font and GPU tests are far too slow under Miri; skip them with `-- --skip gpu::`.

## Retained, trying to avoid the usual limits

Retained GUIs have well-known problems, and immediate mode exists because of them. Here is what Yoru tries for each one.

| Usual problem | What Yoru tries |
|---|---|
| Widgets are objects with owners, so wiring one to another means `Rc<RefCell<..>>`, parent pointers and borrow checker fights | Nodes are plain data in an arena. A closure captures a `Copy` id, and `ui.frame_mut(id)` reaches the node |
| A callback cannot touch the tree it belongs to | The handler is taken out of its node while it runs and lent the whole tree as `&mut Ui` |
| Dangling references to removed widgets | Generational ids: a stale id finds nothing, calls on it do nothing, and removal takes the subtree, tasks and animations with it |
| Dynamic UI (popups, tooltips, lists) needs add-and-remove bookkeeping | `child_of`, `clear_children` and `remove_element` work on the live tree, and `VirtualList` builds only the visible rows |
| Per-frame logic (animation, dragging, physics) does not fit event callbacks | Draw hooks, animations and `on_update` run each frame on the same tree |
| Custom widgets are second-class | Four public elements; the built-in widgets use nothing else |
| Invalidation is easy to get wrong: stale pixels, missed marks, partial repaint bugs | One flag. Writing marks it, reading does not, and a change redoes the whole visible tree, so there is no region to get wrong |
| Layout of large trees is slow | Sizes are cached and dropped with one increment, off-screen subtrees are skipped, hit targets come out of the layout |

Immediate mode has its own limits, and retention is what handles them: an idle app costs nothing (the loop sleeps and the last frame's layers are redrawn), text input, selection and IME keep state on the node instead of in a widget id, and a layout can use the size it had last frame.

## What it costs

- **You sync your data.** Yoru does not derive the UI from state. A change to your data needs the line that edits the node (`set_text`, `list.set_count`, or clear and rebuild).
- **No partial repaint.** A change walks and re-uploads everything visible, so a change costs in proportion to what is on screen, not to what changed. Virtualization and culling keep that bounded. (Note: After benchmarking yoru with partial repaints, it is actually costing more than full repaint)
- **Layout can take up to three passes** when a grid or scroll position depends on its own result.
- **`unsafe` inside** the mutation wrappers, as above.
- **Tested on Linux (Wayland and X11) and Windows 11**, not on macOS. It runs on a beta of winit (0.31), whose API is still moving.

## Testing

Unit tests live in a `test.rs` inside the module's folder (`renderer/test.rs`, `raw_elements/test.rs`, `gpu/test.rs`) and integration tests in `tests/`. The renderer tests build a `RenderTree` without a window or a GPU and drive it directly: nodes, dirty marking, handlers, input against hand-built hit targets, tasks and animations. Layout itself needs a `Gpu` to fill the scene, so it is exercised by the examples and benchmarks. The atlas copy is tested on a headless device, and skips itself where there is no GPU.

```sh
cargo test
```
