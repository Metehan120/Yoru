# Elements and the tree

## Elements

`raw_elements/` holds what a node can be. There are four, in one enum:

| Element | Holds |
|---|---|
| `Frame` | style (color, radius, border, gradient, shadow, shape), texture, backdrop, handlers, flags (`block_input`, `focus_on_click`, `escape`) |
| `RawText` | the text and its style, selection and handlers |
| `StackLayout` | axis, gap, padding, alignment, justification |
| `GridLayout` | columns or minimum cell width, gap, padding |

What the tree asks of an element (geometry, visibility, whether it listens or takes input, its cursor) is the `ElementKind` trait. Every element implements all of it with no defaults, and `#[enum_dispatch]` on `Element` forwards each call to the variant, so a new element does not compile until it has answered every question.

Each has a `Geometry`: the size asked for, the offset, layer, rotation, clip and scroll, plus what the last layout wrote back (position, size, content size). Layout and hit testing only look at geometry, which is why one set of rules covers position, clipping, scrolling and input for everything.

## Nodes and the arena

```text
NodeId { index: u32, generation: u32 }        8 bytes, Copy

Arena   { slots, free, floor }
Slot    { generation, node: Option<Node> }
Node    { element, parent, root, children: Vec<NodeId>, wanted }
Nodes   { arena, roots: Vec<NodeId>, dirty: bool, sizes: u64 }
```

`renderer/arena.rs`, `renderer/nodes.rs`.

- **Lookup is an index.** `slots[id.index]`, then a generation compare. No hashing.
- **Removal bumps the slot's generation**, so every old copy of the id stops finding anything, even after the slot is reused. A slot that runs out of generations is retired, so an old id can never match again.
- **Methods given a dead id do nothing** and say so in their return value. Adding under a removed parent adds nothing and returns an id that finds nothing.
- **Removing a node lets go of it**: if it was focused, hovered, selected or holding a drag, that is cleared, and the input method is turned off.
- **Removing a node removes its subtree** with an explicit stack, so deep trees cannot overflow the call stack, and drops the tasks and animations owned by anything removed.
- **`root` is stored at insert**, copied from the parent, since nodes never change parents.
- **Roots are a `Vec`**, because their order is their draw order: all roots start at layer 0, so a popup added later draws over earlier roots.
- **`shrink` cuts empty slots off the end.** A live node cannot move, because ids hold its index. `ui.shrink_memory()` calls it.

Each window's arena starts its generations at a different number, so an id from one window finds nothing in another.

## `Ui`, the only way in

`Ui` (`ui.rs`) is a handle to one window's tree, plus the parent that new nodes go under:

```rust,noplayground
pub struct Ui<'a> {
    tree: TreeCell<'a>,        // the window's RenderTree
    parent: Option<NodeId>,
}
```

`ui.frame`, `ui.text`, `ui.stack` and `ui.grid` insert a node under the current parent and return its id. `ui.child_of(id, ..)` runs a closure with `id` as the parent. Builders and closures nest the way the UI does, but this is ordinary code that runs once. Nothing calls those closures again.

## States

`ui.add_state(value)` keeps a value in the window's `StateTree` (`states.rs`) and returns a `SharedState` with a `StateId`. The tree is a `Vec` of slots, and an id is a slot number plus a generation, as for nodes: a removed state's id finds nothing even once its slot is reused, and each window's ids start at a different generation, so an id from another window finds nothing either.

A state is stored as an `Rc<RefCell<T>>`, type-erased as `Rc<dyn Any>`, and the tree is its only owner until `ui.shared_state(id)` clones the `Rc`. That is what lets `ui.state_mut(id)` lend a plain `&mut T` with no runtime check: it uses `Rc::get_mut`, which only succeeds while the tree is the only owner, and then `RefCell::get_mut`. The `State` it returns borrows the `Ui`, so the borrow checker keeps access to one place at a time. While a `SharedState` is alive, `state_mut` returns `None`. The whole thing is safe Rust, with no `unsafe`.

## Layers

A node is drawn at its parent's layer, plus one if the parent is a `Frame`, plus its own `.layer(n)`. That is how children draw over their parent without anyone setting layers by hand. It is worked out during layout, so changing a node's layer later, through `frame_mut` or the like, moves everything inside it too.
