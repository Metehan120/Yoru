# Screen readers

Yoru cannot tell what you are building. A browser knows from the HTML that something is a button or a heading, but here a frame is just a frame: it could be a card, a knob or a color wheel. So nothing is told to a screen reader by itself, also not by the built-in widgets. You build the tree it reads, out of the ids you already have.

## Turning it on

It is off by default, and works with Linux (AT-SPI), Windows (UI Automation) and macOS (VoiceOver) through [AccessKit](https://accesskit.dev). Only Linux has been run so far, Windows and macOS are only known to compile.

```toml
yoru = { version = "0.2", features = ["accessibility"] }
```

With [`yoru-glass`](https://crates.io/crates/yoru-glass), its own `accessibility` feature does the same, and a glass widget is described by the ids in its handle, as a built-in one is.

Without the feature, `Ui::access`, `access_root`, `clear_access` and the `access` module are not there. If your own crate can be built either way, give it a feature that turns this one on, and put your calls behind it with `#[cfg(feature = "..")]`. With the feature on another system than those three, the calls do nothing.

## Building the tree

`ui.access` says what a node is, `children` puts nodes under it, and `ui.access_root` names the ones at the top:

```rust,noplayground
use yoru::access::{Access, Role};

ui.access(save.root, Access::new(Role::Button).label("Save"));

// a role of your own, as text
let picker = Access::new("color wheel").label("Accent").value("orange");
ui.access(wheel, picker);

// what is inside the panel, in reading order
let group = Access::new(Role::Group).children([save.root, wheel]);
ui.access(panel, group);

ui.access_root([panel]);
```

The tree is yours: it does not have to follow how the nodes are nested on screen, and children are read in the order you give them. A node is in it only if it has an `Access` and is listed in `access_root` or in the children of a node that is in it. What is hidden or removed is left out, with all that you put under it.

For a built-in widget, use the id in its handle, such as `button.root`. `Text` gives a `TextHandle`, whose `id` is the node.

## What can be said

| On `Access` | For |
|---|---|
| `new(role)` | What it is: one of `Role`, or any string of your own, which is read out as it is |
| `label` | Its name. For `Role::Label`, the text itself |
| `description` | More about it |
| `value` | What it is set to, a text or a number |
| `range` | The lowest and highest number |
| `checked` | On or off, for a check box or a switch |
| `selected` | For a tab or an item of a list |
| `expanded` | Whether it is open |
| `children` | The nodes under it |

`Role::Status` is read out when it changes, and `Role::Dialog` is told as a modal one.

## Keeping it up to date

What you say about a node does not follow the node. When a value changes, say it again:

```rust,noplayground
let id = volume.root;

// what is said for a value
let told = |value: f32| {
    Access::new(Role::Slider)
        .label("Volume")
        .value(value)
        .range(0.0, 1.0)
};

ui.access(id, told(volume.value()));

// say it again whenever it changes
volume.set_on_change(move |ui, value| ui.access(id, told(value)));
```

Calling it with what was already said costs nothing and draws nothing. `ui.clear_access(id)` takes a node out again.

Positions come from layout, so you do not give them.

## Clicks and focus

A node with an `on_click` can be clicked by the screen reader, which runs that handler. It can also be focused, and so can a node with an `on_focus`. The focus of your UI is told when the focused node is in the tree, so give an `Access` to what you let Tab reach.

A click under a modal is refused. The nodes under it are still read, though, unless you take them out, for example by giving `access_root` only the modal while it is open.

## What is not there yet

- The caret and selection of a text input, so typing is not read letter by letter. You can give its text as the `value`.
- Setting a value, such as dragging a slider, from the screen reader. The keys of a focused widget work as always.
- Following what the arrows are on inside a list, menu or radio group. Only the focused node is told as focused.

## Trying it

```sh
cargo run --example screen_reader --features accessibility
```

Start your screen reader, such as Orca, then Tab to the button and press Enter. The count is read as it changes.

## Cost

Nothing is built until a screen reader is listening. Then, after each frame drawn, the nodes you put in the tree are looked at, not your whole UI, and only those that changed are sent.
