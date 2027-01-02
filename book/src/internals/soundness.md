# Soundness and unsafe

There are two kinds of aliasing here, and only one needs `unsafe`. Apart from those, the `accessibility` feature has one block on macOS, which hands the view of a window to AccessKit (`screen_reader.rs`).

**Handlers' style and geometry** are tracked copies on the stack. Nothing aliases, and no `unsafe` is involved.

**`FrameMut` and the other wrappers** hold `&mut` to an element and `&mut` to the tree that element lives in:

```rust,noplayground
pub struct FrameMut<'a> {
    element: &'a mut Frame,
    tree: &'a mut RenderTree,
    marked: Change,   // the most the tree has been marked for through this wrapper
}
```

The borrow checker cannot see that the two are disjoint, because both come through `&mut RenderTree`: the element lives in a heap buffer owned by the arena, and the wrapper only ever writes the dirty flag and the size counter, which are inline fields. Yoru builds the pair with `unsafe` through `TreeCell` (`ui.rs`), a window's tree behind an `UnsafeCell`.

What keeps it sound:

- **The element cannot move or die while the wrapper lives.** `frame_mut` takes `&mut Ui` and the wrapper borrows from it, so the compiler rejects `ui.remove_element(id)` or `ui.frame(..)` while you hold one.
- **Marking never borrows a node.** The wrapper writes the flags and does nothing else. A check such as `contains` would create a `&Node` over the very element the wrapper holds `&mut` to, which Miri reports.

The rule to keep when changing `mutable.rs`: never reach a node through the tree while the element is held.

Miri reports no undefined behaviour under Stacked Borrows or Tree Borrows for the wrapper tests:

```sh
MIRIFLAGS="-Zmiri-disable-isolation" cargo +nightly miri test --lib an_element_stays_writable
MIRIFLAGS="-Zmiri-disable-isolation -Zmiri-tree-borrows" cargo +nightly miri test --lib an_element_stays_writable
```

The font and GPU tests are far too slow under Miri. Skip them with `-- --skip gpu::`.

`Ui::raw_window` and `Ui::set_run_in_background` are also `unsafe`, as [contracts](../windows.md) and not for memory safety.
