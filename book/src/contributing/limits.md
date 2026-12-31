# Trade-offs and limits

## What Yoru chose

Retained GUIs have well-known problems. Here is what Yoru tries for each one.

| Usual problem | What Yoru tries |
|---|---|
| Widgets are objects with owners, so wiring one to another means `Rc<RefCell<..>>`, parent pointers and borrow checker fights | Nodes are plain data in an arena. A closure captures a `Copy` id |
| A callback cannot touch the tree it belongs to | The handler is taken out of its node while it runs and lent the whole tree |
| Dangling references to removed widgets | Generational ids: a stale id finds nothing |
| Dynamic UI needs add-and-remove bookkeeping | `child_of`, `clear_children` and `remove_element` work on the live tree |
| Per-frame logic does not fit event callbacks | Draw hooks, animations and `on_update` on the same tree |
| Custom widgets are second-class | The built-in widgets use only the public elements |
| Invalidation is easy to get wrong | One flag, and a change redoes the whole visible tree |
| Layout of large trees is slow | Sizes are cached and dropped with one increment, and off-screen subtrees are skipped |

## What it costs

- **No partial repaint.** A change walks and uploads everything visible, so it costs in proportion to what is on screen, not to what changed. A try at partial repaints cost more than the full one in benchmarks.
- **Layout can take up to three passes** when a grid or scroll position depends on its own result.
- **`unsafe` inside** the mutation wrappers.

## Current limits

- Widgets say nothing to screen readers. With the `accessibility` feature you can build the tree yourself (`Ui::access`), without text carets; it has only been tried on Linux, see [Screen readers](../accessibility.md).
- Tested on Linux (Wayland and X11) and Windows 11. macOS is supported in code, but has not been run on a Mac yet.
- It runs on a beta of winit (0.31), whose API is still moving.
- A rounded clip follows rounded rectangles and circles. Other shapes, such as an ellipse or a star, are cut at their box.
- Linux does not report whether the system is light or dark, so `Ui::system_theme` is `None` there.
- All rows of a `Table` are the same height, and its columns do not stretch to fill it.
- Tab does not move the focus.
- A rotated element inside a clip inside another rotated element can draw slightly outside that clip.
