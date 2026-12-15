# Profiling

With the `profile` feature, Yoru records the CPU time of each part of a frame, and prints it when the app exits:

```sh
cargo run --release --features profile --example duel
```

`ui.get_recordings()` returns the same numbers while running: for each part, the average, the average of the slowest 1%, the maximum and the number of frames.

| Part | What it covers |
|---|---|
| frame | A whole `draw` |
| draw hooks, animations, updates | Your per-frame code |
| layout | The walk over the tree, with paint frames and paint texts inside it |
| layout hooks | Your callbacks after layout |
| acquire | Waiting for the next surface texture |
| upload | Sending new data to the GPU, split into rects, images and texts |
| encode, submit, present | The render pass and showing it |

These are CPU times. `acquire` and `present` can mostly be waiting for the display.

## Benchmarks

`benchmarks/` has the same todo app in Yoru and other toolkits. `run.sh` runs them.
