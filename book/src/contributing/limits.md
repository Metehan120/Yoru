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

- **You sync your data.** A change to your data needs the line that edits the UI.
- **No partial repaint.** A change walks and uploads everything visible, so it costs in proportion to what is on screen, not to what changed. A try at partial repaints cost more than the full one in benchmarks.
- **Layout can take up to three passes** when a grid or scroll position depends on its own result.
- **`unsafe` inside** the mutation wrappers.

## What is missing or limited

- No accessibility support.
- Tested on Linux (Wayland and X11) and Windows 11, not on macOS.
- It runs on a beta of winit (0.31), whose API is still moving.
- The image atlas does not evict by itself, and only releases its texture while no image is loaded. [Unload](../widgets/images-and-shapes.md) what you do not need.
- A rotated element inside a clip inside another rotated element can draw slightly outside that clip.
- Handlers do not bubble to parents.
- Controls such as buttons and sliders cannot be used with the keyboard on their own.
