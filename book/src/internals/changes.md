# Change tracking

## One flag and one counter

There is one dirty flag per window and one counter for cached sizes, both on `Nodes`:

```rust,noplayground
dirty: bool    // the tree has to be laid out and drawn again
sizes: u64     // the version of the cached sizes
```

- **`relayout`**, for a change that can affect a size, sets `dirty` and bumps `sizes`.
- **`repaint`**, for a change that cannot affect any size, such as a text selection or a scroll position, sets `dirty` only.

Each node caches the size it asks for, tagged with the `sizes` value it was measured at. A cache entry counts only if its tag equals the current counter, so **invalidating every cached size is one increment**. The alternative, clearing each ancestor's cache from the edited node upwards, is a walk on every write.

The cost of that choice: after a size-affecting change, the next layout measures every `Auto` size it needs again, not only those of the edited node's ancestors. Measuring is arithmetic over nodes the layout visits anyway.

## The mutation wrappers

`ui.frame_mut(id)`, `text_mut`, `stack_mut` and `grid_mut` return `FrameMut`, `TextMut`, `StackMut` and `GridMut` (`mutable.rs`, one macro). Each derefs to its element.

- **Reading marks nothing.** `Deref` just returns the element.
- **The first write marks the tree**, through `DerefMut` or `borrow_mut()`. Later writes through the same wrapper cost nothing extra.
- **`borrow_mut_style()` and `borrow_mut_geometry()`** borrow one part and mark by what it can change. Geometry asks for a layout. A frame's style only asks for a repaint. A text's style asks for a layout, since its font size can change its size. Writing through `DerefMut` borrows the whole element and asks for a layout, so the cheap path is opt-in.
- **`no_relayout()`** returns a wrapper whose writes do not mark, for code that writes many things and calls `ui.relayout()` once. `VirtualList` moves its rows this way.

## Handlers

A handler is a `FnMut` stored in a slot on its node. To run one, Yoru:

1. takes it out of its slot,
2. calls it with `&mut Ui` over the **whole** tree,
3. puts it back, unless it was replaced meanwhile or its node is gone.

That is why a callback can add, remove or restyle anything, including itself: while it runs, it is not part of the tree.

Handlers on raw elements also get **copies** of the node's own style and geometry:

1. copy the style and geometry onto the stack,
2. wrap them in `Tracked`, which records what a write asks for (nothing, paint or layout, the largest wins) and ignores reads,
3. run the handler,
4. if something was written and the handler did not edit its own node through `Ui` meanwhile, write the copies back,
5. mark the tree by what was asked.

The copies exist so a handler can have both its own style and the full `&mut Ui`: a `&mut` into the arena next to a `&mut Ui` over the same arena would dangle as soon as the handler added a node and the arena grew.

If a handler reaches its own node through `ui.frame_mut` while also holding the copies, the `Ui` edit wins and the stale copies are not written over it.
