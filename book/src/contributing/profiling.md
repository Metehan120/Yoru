# Profiling

With the `profile` feature, Yoru records the CPU time of each part of a frame, and prints it when the app exits:

```sh
cargo run --release --features profile --example duel
```

`ui.get_recordings()` returns the same numbers while running: for each part, the average, the average of the slowest 1%, the maximum and the number of frames.

| Part | What it covers |
|---|---|
| frame | Everything before drawing: the parts down to layout hooks |
| draw hooks, animations, updates | Your per-frame code |
| layout | The walk over the tree, with paint frames and paint texts inside it |
| layout hooks | Your callbacks after layout |
| acquire | Waiting for the next surface texture |
| upload | Sending new data to the GPU, split into rects, images and texts |
| encode | Making the list of what to draw |
| submit | Recording that list for the GPU, which wgpu does here, and sending it |
| present | Showing the frame |

These are CPU times. `acquire` and `present` can mostly be waiting for the display. `submit` is usually the largest, and grows with the number of render passes, so with each layer that has a [backdrop](../widgets/images-and-shapes.md#backdrops), and hardly with the number of elements.

## Benchmarks

`benchmarks/` has the same todo app in Yoru and other toolkits. `run.sh` runs them.
