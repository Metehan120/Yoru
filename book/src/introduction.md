# Introduction

Yoru is a GPU-accelerated, cross-platform GUI framework for Rust. You build the interface once, as a tree of elements, and change the parts you care about from any callback.

This book covers all of it: how to build apps with Yoru, how Yoru works inside, and how to work on it. It assumes you know basic Rust (closures, `move`, `Rc` and `RefCell`), and nothing about GUI toolkits.

## Retained, immediate, and Yoru

There are two common ways to build a UI.

- **Immediate mode** (egui, Dear ImGui): your UI code runs again for every frame and describes what is on screen right now. It is easy to write and to wire together, but nothing is kept between frames except your own data.
- **Retained mode** (Qt, GTK, the browser's DOM): you build the UI once, as a tree that stays alive, and change the parts that need it. An idle app can do nothing, but wiring one widget to another tends to get awkward, since widgets are objects with owners.

Yoru is **retained** underneath: a tree that stays, with cached sizes, kept text shaping and no work when nothing changed. It tries to be changed the **immediate** way: any callback can reach any element by a `Copy` id, and per-frame code runs in draw hooks on the same tree.

You own your data, Yoru owns the UI, and you write the line that connects them.

## What you need

- Rust 1.96 or newer
- A GPU, with a Vulkan driver on Linux
- Linux (Wayland or X11), Windows 11 or macOS, which compiles but has not been run on a Mac yet

## Three crates

- **`yoru`** is what you add to a project. It has the ready-made widgets (`yoru::widgets`) and re-exports everything of `yoru-core`, so `yoru::App`, `yoru::Ui` and `yoru::utils` are all there.
- **`yoru-core`** is the core alone: the elements, layout, input, the renderer, `App` and `Ui`. Depend on it directly if you want to build your own widgets without ours.
- **`yoru-glass`** adds [glass widgets](widgets/glass.md) on top: see-through, blurred and bent.

All are in one repository. `yoru` and `yoru-core` share the same types, so a library written for `yoru-core` works in an app made with `yoru`. See [custom widgets](custom-widgets.md) and the [source map](contributing/source-map.md).

## The three parts

- **Using Yoru** goes from a first window to widgets, layout, input, animation and drawing with the GPU. Read it in order the first time.
- **How Yoru works** follows a change from your callback to the pixels. You do not need it to build apps, but it explains why Yoru behaves as it does.
- **Working on Yoru** is where things live, how they are tested, and what Yoru does not do.

The API reference is built with `cargo doc --open`, and has an example on most items.
