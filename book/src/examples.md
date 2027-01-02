# Examples and demos

Clone the repository and run an example with `cargo run --release --example <name>`:

| Example | What it shows |
|---|---|
| `anime` | A sidebar and a wrapping grid of cards with hover and click, inside a scroll area |
| `todo` | A todo app from the widgets: text input, tabs, checkboxes and a virtual list. Pass `36k` or `250k` for a very large list, and `plain` to turn the virtual list off |
| `studio` | Every widget, on its own with its code or all on one screen, with frame times and a switch to the white theme |
| `drag_and_drop` | Cards dragged between boxes, text and files dragged out to other apps, and files dropped in |
| `tray` | An app that stays in the system tray when closed, with `--features tray` |
| `app_shell` | A menu bar with shortcuts and zoom, a tree and SVG icons, with `--features svg` |
| `icons` | Every built-in icon. Click one for its name |
| `mutations` | Adding and removing nodes by id while the app runs, and what a removed id answers |
| `windows` | Opens more windows, which send messages back to the first |
| `editor` | A small code editor with highlighting, selection, undo and open and save: `-- src/ui.rs` |
| `duel` | Lantern Duel, see below |
| `liquid_glass` | Apple's "Liquid Glass" look, see below |
| `bad_apple` | A video where every pixel is a `Frame`, as a stress test. Needs `ffmpeg` and a video: `-- bad_apple.mp4 [columns]` |
| `panes` | A splitter, a radio group, a right-click menu and a modal |
| `markdown` | The `Markdown` widget in a scroll area. Pass a file to show your own |
| `shapes` | Circles, triangles, images and other shapes |
| `round_clip` | What `.round_clip(true)` cuts: lists, images, text, tilted and nested panels, with a toggle to compare |
| `screen_reader` | A [screen reader](accessibility.md) tree built by hand, with `--features accessibility` |
| `theme` | Yoru's white theme, with a switch back to the dark one |
| `shared_looks` | One switch that changes frames, texts, buttons and a layout gap |
| `table` | A table of 100,000 rows to sort, resize, select and jump around in |

## Lantern Duel

A playable card battle against the computer, built with nothing but Yoru's public API. Cards lift under the pointer, tilt as you drag them, and attacks lunge with screen shake, sparks and floating damage numbers, all out of frames, text and springs in a draw hook. The whole game is about 1,600 lines, with the rules kept apart from the UI and tested on their own.

```sh
cargo run --release --example duel
```

## Liquid glass

A tab bar, search, menu, slider and magnifier that look like Apple's "Liquid Glass", with no shader and no `Canvas`. Each piece is a frame with a [backdrop](widgets/images-and-shapes.md#backdrops), which bends and blurs whatever is under it: pictures, texts, and other glass. A gradient frame under it is the lit rim, and springs move everything. Drag the lens in the tab bar, pinch the loose one on a touchpad, and turn on slow motion in the menu.

```sh
cargo run --release --example liquid_glass
```

## Yoru Media Player

A video player in `apps/yoru-media-player`, its own crate on top of Yoru's public API and libmpv. It has a seek bar, play and pause, volume, a file picker, file drop and keys. mpv decodes with VA-API, and each frame stays on the GPU until it is shown, see [Drawing with the GPU](gpu-drawing.md).

```sh
cd apps/yoru-media-player
cargo run --release -- video.mkv
```

It needs libmpv, a VA-API driver and Vulkan on Linux. If the linker cannot find `libmpv.so`, set `MPV_LIB_DIR` to the folder that has it.

It is written by AI, and is a demo of what Yoru can do, not an optimized or finished player, and not meant for everyday use.

## Profiling

With the `profile` feature, the CPU time of each part of a frame is printed on exit, and `ui.get_recordings()` returns it while running:

```sh
cargo run --release --features profile --example duel
```
