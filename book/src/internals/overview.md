# Overview

This part follows a change from your callback to the pixels. File names are relative to `core/src/`: everything here is in `yoru-core`, and the widgets of the `yoru` crate (`src/widgets/`) only sit on top of its public API.

```text
 your code ──► Ui ──► Nodes (arena of elements) ──► layout ──► Scene (layers + hit targets)
                         ▲                                           │
   handlers, tasks,      │ one dirty flag                            ▼  only when the layout is new
   animations, hooks ────┘                                    GPU instance buffers ──► one render pass
```

One window is one `RenderTree` (`renderer/render_tree.rs`). It owns everything that window needs: the nodes, the scene, input state, hooks, tasks, animations and the GPU state. Several windows share one GPU device and nothing else.

## Three decisions

The design follows from these:

1. **The UI is data.** Nodes are plain values in an arena, reached by a `Copy` id. There are no widget objects with owners, no parent pointers between widgets and no reference counting between them.
2. **Changes are told, not found.** Anything that changes a node sets one flag for the window. Nothing diffs, and nothing walks the tree to discover what changed.
3. **A change redoes the visible tree.** There is no partial repaint. In exchange there are no stale regions, no missed invalidations and no per-node bookkeeping to keep consistent.

## F.R.A.M.E.

| | How it works |
|---|---|
| **Framed** | Every element has a box with size, offset, layer, rotation and clip, which is what gets laid out and hit-tested |
| **Retained** | A tree of nodes that keeps its sizes until something changes, skips what is off screen, and draws an idle frame from cached layers |
| **Adaptive** | `Fill`, `Px`, `Percent` and `Auto` sizing, grids that wrap to the width, and lists that follow the window |
| **Mutable** | Widgets return handles with mutators, so callbacks change a widget without knowing its parts |
| **Elements** | Everything is built from a small set of elements, and widgets are made of those |

## What it builds on

| Crate | Used for |
|---|---|
| `wgpu` | Talking to the GPU |
| `winit` | Windows and input |
| `cosmic-text` | Shaping, wrapping and rasterizing text |
| `etagere` | Packing the glyph and image atlases |
| `arboard` | The clipboard |
| `pulldown-cmark` | Reading Markdown, for the `Markdown` widget only (the `markdown` feature) |

The widgets, layout, event handling and renderer on top of these are Yoru's own.
