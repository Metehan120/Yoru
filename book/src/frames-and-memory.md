# Frames and memory

## Presenting frames

`WgpuConfig` sets how frames reach the screen:

| Preset | Meaning |
|---|---|
| `LOW_LATENCY` | Vsync with one frame queued. The default |
| `HIGH_THROUGHPUT` | Vsync with two frames queued: smoother under load, one frame later on screen |
| `NO_BLOCKING` | Mailbox: draws without waiting for the display, which shows the newest frame |

## Memory

Removing elements frees their space in the tree for reuse.
