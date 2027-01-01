# Input

`renderer/input/`.

## Hit testing

Hit testing looks at the on-screen hit targets near the cursor, not the tree. Among the targets under the cursor that want the event, the one on the highest layer wins, and among equals the one painted last. A node with `block_input` that does not want the event still hides what is behind it, which is how popups and modals work. Any hit target also hides the clicks, hover, drags and selection it does not take from everything behind it, its parent included, unless it has `block_under(false)`; the wheel passes, so scroll areas full of buttons still scroll. The targets near the cursor come from a grid over the window, see [Painting](painting.md).

A point is tested in the node's own unrotated space, so rotated elements are hit where they are seen.

## Presses

A scrollbar thumb wins over what it covers. Otherwise a press starts a drag on a frame that takes drags, or a selection on selectable text, and is also a click.

## No bubbling

An event goes to the one node that wants it. The wheel and pinches are the exception: they go down the targets under the cursor, the highest layer first, until a handler or a scrolling node has used them.

## The touchpad

`touchpad.rs`. While fingers scroll, their last moves are kept with the time they came. When the fingers are lifted, the speed over the last 100 ms starts a glide, unless they were still by then. The glide keeps the nodes that were under the pointer, so what scrolls into its place does not take over. Each frame moves it by the time that passed, and the loop asks for frames until it ends. This is only for scrolls winit reports as made by fingers, and not on macOS, which sends its own.

A pinch goes down the targets like the wheel, until an `on_pinch` returns true. Raw events go to the `on_touchpad` node the gesture started on.

## Focus and text

Focus goes to a text input on click and to anything marked `focus_on_click`. The input method is enabled only while the focused node takes text. Composition arrives as `TextEvent::Preedit` and the finished text as `Commit`.

## File drop

winit gives a list of `file://` URIs when a drag enters the window. `dnd/` decodes them into paths, and the window-wide handlers get `Hover`, then `Drop` or `Cancel`.

## Drag out

Only the event loop can start one, so `Ui::start_drag` leaves a request for the app. It starts it if the left button is still down, lets go of the mouse, since the release goes to the desktop, and keeps `on_end` until winit says how it ended.
