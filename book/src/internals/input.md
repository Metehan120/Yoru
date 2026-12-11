# Input

`renderer/input/`.

## Hit testing

Hit testing looks at the on-screen hit targets near the cursor, not the tree. Among the targets under the cursor that want the event, the one on the highest layer wins, and among equals the one painted last. A node with `block_input` that does not want the event still hides what is behind it, which is how popups and modals work. The targets near the cursor come from a grid over the window, see [Painting](painting.md).

A point is tested in the node's own unrotated space, so rotated elements are hit where they are seen.

## Presses

A scrollbar thumb wins over what it covers. Otherwise a press starts a drag on a frame that takes drags, or a selection on selectable text, and is also a click.

## No bubbling

An event goes to the one node that wants it. The wheel is the exception: it goes down the targets under the cursor until a handler or a scrolling node has used the movement.

## Focus and text

Focus goes to a text input on click and to anything marked `focus_on_click`. The input method is enabled only while the focused node takes text. Composition arrives as `TextEvent::Preedit` and the finished text as `Commit`.

## File drop

winit gives a list of `file://` URIs when a drag enters the window. `dnd/` decodes them into paths, and the window-wide handlers get `Hover`, then `Drop` or `Cancel`.
