# Source map and testing

## Where things are

Yoru is a Cargo workspace of three crates: **`yoru-core`** in `core/` (everything but the widgets), **`yoru`**, the root crate, which re-exports it and adds `src/widgets/`, and **`yoru-glass`** in `glass/`, the glass widgets.

| Path | What is there |
|---|---|
| `core/src/app.rs` | `App`, the event loop, windows, `Waker` and `Mailbox` |
| `core/src/ui.rs` | `Ui`, the public way into a window |
| `core/src/mutable.rs` | The mutation wrappers |
| `core/src/access.rs` | `Access`, `Role` and `Value`: what you tell a screen reader |
| `core/src/screen_reader.rs`, `core/src/renderer/input/access.rs` | With `accessibility`: the connection through AccessKit, and the tree sent over it |
| `core/src/states.rs` | State kept in a window: the slot arena, `State` and `SharedState` |
| `core/src/window.rs` | Window ids, options and requests between windows |
| `core/src/raw_elements/` | The four elements, geometry, handlers, scrollbars |
| `src/lib.rs`, `src/widgets/` | The `yoru` crate: `pub use yoru_core::*` and the built-in widgets, one file each |
| `core/src/renderer/` | The tree: arena, nodes, layout, painting, input, tasks, animations, profiling, and the debug overlay's drawing |
| `core/src/gpu/` | wgpu: the three pipelines, atlases, transforms, shaders in `wgsl/` |
| `core/src/utils/` | Colors, geometry, easing, shapes, text layout |
| `core/src/clipboard.rs`, `core/src/dnd/` | Clipboard, file drop and drag out |
| `glass/src/` | The `yoru-glass` crate |
| `examples/` | Runnable examples |
| `apps/yoru-media-player/` | A video player, its own crate |
| `benchmarks/` | The same app in Yoru and other toolkits |

`core/src/lib.rs` decides what the core makes public, and `src/lib.rs` re-exports all of it. `renderer/` and `gpu/` are private. What the widgets need of the core's internals in tests is behind the hidden `testing` feature.

## Adding a widget

A widget goes in its own file in `src/widgets/`: a builder struct, a `build(self, ui)` method, and a handle if it can be changed later. Use only the public API of `yoru-core`: if a widget needs something the core keeps private, make that a public method on the core with a use of its own (as `Ui::at_root` and `add_on_hover` are), not a way around it. Shared builder methods come from the macros in `src/widgets/mod.rs`. Add the module and its `pub use` in `mod.rs`.

## Testing

```sh
cargo test --workspace -- --test-threads=1
```

`--test-threads=1` avoids a crash some GPU drivers show when many tests open a device at once.

- **Unit tests** live in a `test.rs` inside the module's folder, in `core/src/` for the core and `src/widgets/` for the widgets.
- **Integration tests** of the core live in `core/tests/`.
- **Widget tests that need the tree** (hit targets, the scene) are in `src/widgets/test.rs` and `core_test.rs`. They use `yoru_core::testing`, which exists only with the `testing` feature and is not API.
- **Doc examples** are compiled by `cargo test`.

The renderer tests build a `RenderTree` without a window or a GPU and drive it directly: nodes, dirty marking, handlers, input against hand-built hit targets, tasks and animations. The GPU tests run on a device without a window: they build every pipeline, which is when shaders are checked, and read pixels back. They skip themselves where there is no GPU. Layout needs a GPU for text, so the layout tests use a `RenderTree` with a GPU and no window (`Gpu::offscreen`, built for tests and for the `headless` feature), and skip themselves where there is none. `App::new_any_thread` lets a test build an app off the main thread, see [Debugging](../debugging.md). The tests run on separate threads, and with several GPUs opening at once the run can crash on some drivers (seen with Mesa RADV, also before the debug overlay); `cargo test -- --test-threads=1` avoids it.

The code blocks in this book are not compiled by `cargo test`.

## This book

The book is in `book/`, built with mdBook into `website/book/`:

```sh
mdbook build book
```
