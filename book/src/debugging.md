# Debugging

## The overlay

`DebugApp` is an `App` with a debug overlay. It is the same type with `DEBUG` set (`App<true>`), so an `App` has none of its code and pays nothing for it. Use `DebugApp::debug()` where you would use `App::new()`, and press F12, or call `ui.set_debug_overlay(true)`. It draws over the window:

- an outline around every visible node: frames blue, text green, stacks orange, grids purple
- the topmost node under the pointer, filled
- the node hit testing picks there, ringed in magenta, which can be a different one
- a label with that node, which node a click, hover, drag, raw mouse event and the wheel go to, and where the cursor comes from

Boxes come from the tree after each layout, so the layout records nothing. A rotated node is outlined by the upright box around it. The overlay follows the pointer, so each frame is uploaded again while it is on.

## Reports

`ui.debug_tree()` prints the tree, a node a line and indented by depth. Each line shows the node's box as of the last layout, the size it asked for, and what it takes (`click`, `hover`, `select`, `cursor=…`). `HIDDEN` marks a node that is not visible, and `ZERO-SIZE` one with no width or height. The layer is shown for the nodes that are hit targets.

`ui.debug_at(pos)` explains a point. It lists the boxes there and the hit targets, topmost first, and which node each kind of input goes to. It also shows what blocks input there and where the cursor comes from.
