# The event loop and a frame

## Waiting

The event loop sleeps (`app.rs`) until there is input, a window event, a due task or a `Waker`. It asks for frames continuously only while an animation runs or a scroll glides on.

A message from another thread (`ui.on_message`) is a task that waits to be woken, and has no due time. `Mailbox::send` queues the message, puts the task's id on the waker's channel and wakes the loop. `proxy_wake_up` makes just those tasks due, and `about_to_wait` runs them with the other due tasks.

An event handler reports whether it changed anything, and only then is a redraw requested.

## A frame

When a window is asked to redraw, a gliding scroll moves on, and then `RenderTree::draw` runs:

```text
1. draw hooks        what they change is part of this frame
2. animations        what the hooks started already moves
3. update handlers   per-node on_update
4. layout            only if the tree is dirty, then run layout hooks once
5. GPU               upload only if the layout is new, then one render pass and present,
                     with one more pass for each layer that has a backdrop
                     (a `DebugApp` with the overlay on adds its layer here, uploaded every frame)
```

An idle frame skips step 4 and the upload in step 5, and draws what the GPU already has.

If the surface is outdated or lost, it is configured again and the frame is retried.

With vsync, Yoru tells winit just before presenting (`pre_present_notify`), so on Wayland the next redraw comes when the compositor wants one. A hidden window gets none, and so cannot hold up the other windows.

## Tasks

`renderer/tasks.rs`. A task stores its due time, an optional period and an optional owning node. The loop is told the nearest due time (`ControlFlow::WaitUntil`) and runs what is due when it wakes. A task added by a running task waits for the next pass. A repeating task has a minimum period of one millisecond, so it can never stop the loop from sleeping.

## Animations

`renderer/animation.rs`. An animation stores its start, duration, easing and node. Each frame it is called with the eased progress, and the last call is always at the end. While any exists, the loop keeps asking for frames.

## Windows

Each window has its own `RenderTree`, and all share one GPU device. A callback holds only its own window's tree, so anything that concerns another window is a **request** (open, close, run a closure there, share a font) that the app serves right after (`window.rs`).
