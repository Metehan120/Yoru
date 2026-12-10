# Source map and testing

## Where things are

| Path | What is there |
|---|---|
| `src/app.rs` | `App`, the event loop, windows, `Waker` |
| `src/ui.rs` | `Ui`, the public way into a window |
| `src/mutable.rs` | The mutation wrappers |
| `src/window.rs` | Window ids, options and requests between windows |
| `src/raw_elements/` | The four elements, geometry, handlers, scrollbars |
| `src/widgets/` | The built-in widgets, one file each |
| `src/theme/` | `Theme` and `Palette`: every widget's style in one place |
| `src/renderer/` | The tree: arena, nodes, layout, painting, input, tasks, animations, profiling |
| `src/gpu/` | wgpu: the three pipelines, atlases, transforms, shaders in `wgsl/` |
| `src/utils/` | Colors, geometry, easing, shapes, text layout |
| `src/clipboard.rs`, `src/dnd/` | Clipboard and file drop |
| `examples/` | Runnable examples |
| `apps/yoru-media-player/` | A video player, its own crate |
| `benchmarks/` | The same app in Yoru and other toolkits |

`lib.rs` decides what is public. `renderer/` and `gpu/` are private.

## Adding a widget

A widget goes in its own file in `widgets/`: a builder struct, a `build(self, ui)` method, and a handle if it can be changed later. Use only the public `Ui`. Shared builder methods come from the macros in `widgets/mod.rs`.

## Testing

```sh
cargo test
```

- **Unit tests** live in a `test.rs` inside the module's folder.
- **Integration tests** live in `tests/`.
- **Doc examples** are compiled by `cargo test`.

The renderer tests build a `RenderTree` without a window or a GPU and drive it directly: nodes, dirty marking, handlers, input against hand-built hit targets, tasks and animations. The GPU tests run on a device without a window: they build every pipeline, which is when shaders are checked, and read pixels back. They skip themselves where there is no GPU. Layout needs a window's GPU state, so it is exercised by the examples.

The code blocks in this book are not compiled by `cargo test`.

## This book

The book is in `book/`, built with mdBook into `website/book/`:

```sh
mdbook build book
```
