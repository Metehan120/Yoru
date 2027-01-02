# Contributing to Yoru

Thanks for wanting to help. Bug reports, fixes, widgets, examples and documentation are all welcome.

## Before you start

- For a bug or a small fix, open a pull request directly.
- For a new feature, a new widget, a new dependency or a change to the public API, open an issue first, so the design is agreed before the work is done.

## Setup

You need Rust 1.96 or newer and a GPU that [wgpu](https://wgpu.rs) supports. Yoru is tested on Linux (Wayland and X11) and Windows 11.

```sh
git clone https://github.com/Metehan120/Yoru
cd Yoru
cargo run --release --example studio
```

## Where things are

The workspace has three crates: `yoru-core` in `core/`, `yoru` at the root, which re-exports it and adds the widgets in `src/widgets/`, and `yoru-glass` in `glass/`, the glass widgets. [ARCHITECTURE.md](ARCHITECTURE.md) explains how they work, and [the source map](book/src/contributing/source-map.md) says what is in each folder.

## Checks

Run these before opening a pull request:

```sh
cargo test --workspace -- --test-threads=1
cargo check --examples
```

`--test-threads=1` avoids a crash some GPU drivers show when many tests open a device at once. Tests that need a GPU skip themselves where there is none.

## Guidelines

- **Keep it simple.** Prefer extending an existing check over adding a new pass or loop.
- **Widgets use only the public API** of `yoru-core`.
- **Add tests** with new behaviour, in a `test.rs` inside the module's folder.
- **Document public items.** Doc examples are compiled by the tests.
- **Measure performance claims.** Include numbers from a release build, and say how you got them.
- **Keep pull requests focused.** One change per pull request.

## AI use

AI-assisted and AI-written contributions are welcome. Yoru itself is built that way.

**You are responsible for everything you submit**, no matter how it was written:

- Read and understand the code before opening a pull request, and be able to explain and defend it in review.
- Run the checks yourself. Do not report something as tested unless you ran it.
- Make sure you have the right to submit it under the [MIT license](LICENSE).
- Keep descriptions and replies accurate and to the point.

A pull request whose author cannot answer for it may be closed.

## Reporting bugs

Use the bug report template. A short program that shows the problem helps the most.

For security problems, do not open an issue: see [SECURITY.md](SECURITY.md).

## License

By contributing, you agree that your contributions are licensed under the [MIT license](LICENSE).
