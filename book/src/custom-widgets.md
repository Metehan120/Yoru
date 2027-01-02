# Custom widgets

Every item in a window is a node, and each node holds one of four elements:

| Element | What it is |
|---|---|
| `Frame` | A box: color, shape, border, gradient, shadow, backdrop, texture, handlers |
| `RawText` | Shaped text, selectable, with handlers |
| `StackLayout` | Places its children in a row or column |
| `GridLayout` | Places its children in a wrapping grid |

All four share a `Geometry`: the size asked for, the offset, layer, rotation, clipping and scrolling, and where the last layout put it. A circle is a frame with a shape, an image is a frame with a texture, and a scroll area is a node whose geometry scrolls.

The built-in widgets live in the `yoru` crate and are made of these, using only the public API of `yoru-core`; nothing private. A `Button` is a frame with a text child and three handlers. Even `VirtualList` only uses the public `Ui`. So your own widget is the same kind of thing as the built-in ones.

## A widget is a function

```rust,ignore
fn badge(ui: &mut Ui, label: &str) -> FrameHandle {
    let mut frame = Frame::new(Size::Px(120.0), Size::Px(32.0), Color::hex(0x181A20)).radius(16);
    frame.set_on_hover(|_, (mut style, _)| style.color = Color::hex(0x2E313B));

    let badge = ui.frame(frame);
    badge.add(ui, |ui| {
        Text::new(label).build(ui);
    });
    badge
}
```

`ui.frame(..)` adds a frame and returns a `FrameHandle`, which is its id: pass it to `ui.child_of(..)` to add children under it. `ui.text(..)`, `ui.stack(..)` and `ui.grid(..)` give a handle of their own kind. Where a plain `NodeId` is wanted, use its `id`.

## With a handle

Return a struct of your own instead to give your widget methods, like the built-in ones:

```rust,ignore
/// What the caller keeps, to change the widget later.
#[derive(Clone, Copy)]
struct Counter {
    label: TextHandle,
}

impl Counter {
    fn new(ui: &mut Ui) -> Self {
        let label = Text::new("0").build(ui);
        Self { label }
    }

    fn show(&self, ui: &mut Ui, count: u32) {
        self.label.set_text(ui, count.to_string());
    }
}
```

## Popups

Any frame can block input to what is behind it with `block_input`. That is how popups, dropdowns and modals work. Give the popup a higher layer so it draws on top.

A frame or text that takes input already keeps what it does not take (a click on a hover-only frame, say) from everything behind it, its parent included. Give a part that takes input `.block_under(false)` if its parent should still get those events, such as selectable text inside a clickable card.

## Screen readers

A widget says nothing to a [screen reader](accessibility.md) by itself. If you write one for others, return the ids they need to describe it, or let the builder take a label and call `ui.access` yourself.

## In your own crate

The widgets are not special. `yoru::widgets` is a separate layer on top of `yoru-core`, written the same way as the example above, so you can:

- add widgets of your own next to the built-in ones, in your app or in a library crate. Depend on `yoru-core` for a library that should not pull in the built-in widgets, or on `yoru` if you build on them. The types are the same either way.
- leave the built-in widgets out completely and use `yoru-core` with your own set.

What helps when writing one:

- Return a **handle** (a small `Clone` struct with the ids of the parts and the shared state) if the widget can be changed later, or the handle of its one element if it cannot.
- To add a popup, such as a menu, that must not be clipped or moved by its parent, use `ui.at_root()`. It gives a `Ui` that adds roots instead of children.
- To read where something was laid out, use `ui.area(id)`.
- To react to hover or leave without replacing what the user set, use `add_on_hover` and `add_on_leave` on the frame or text. `set_on_hover` and `set_on_leave` replace the handler.
- Anything shared between handlers, such as a selection, lives in an `Rc<Cell<..>>` or `Rc<RefCell<..>>`. A callback is taken out while it runs, so it may use its own widget.
