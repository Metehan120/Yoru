# Custom widgets

Every item in a window is a node, and each node holds one of four elements:

| Element | What it is |
|---|---|
| `Frame` | A box: color, shape, border, gradient, shadow, texture, handlers |
| `RawText` | Shaped text, selectable, with handlers |
| `StackLayout` | Places its children in a row or column |
| `GridLayout` | Places its children in a wrapping grid |

All four share a `Geometry`: the size asked for, the offset, layer, rotation, clipping and scrolling, and where the last layout put it. A circle is a frame with a shape, an image is a frame with a texture, and a scroll area is a node whose geometry scrolls.

The built-in widgets are made of these and use nothing private. A `Button` is a frame with a text child and three handlers. Even `VirtualList` only uses the public `Ui`. So your own widget is the same kind of thing as the built-in ones.

## A widget is a function

```rust,ignore
fn badge(ui: &mut Ui, label: &str) -> NodeId {
    let mut frame = Frame::new(Size::Px(120.0), Size::Px(32.0), Color::hex(0x181A20)).radius(16);
    frame.set_on_hover(|_, (mut style, _)| style.color = Color::hex(0x2E313B));
    let badge = ui.frame(frame);
    ui.child_of(badge, |ui| {
        Text::new(label).build(ui);
    });
    badge
}
```

`ui.frame(..)` adds a frame and returns its id. `ui.child_of(id, ..)` adds children under it.

## With a handle

Return a struct instead of a `NodeId` to give your widget methods, like the built-in ones:

```rust,ignore
#[derive(Clone, Copy)]
struct Counter {
    label: NodeId,
}

impl Counter {
    fn new(ui: &mut Ui) -> Self {
        Self {
            label: Text::new("0").build(ui),
        }
    }

    fn show(&self, ui: &mut Ui, count: u32) {
        Text::set_text(ui, self.label, &count.to_string());
    }
}
```

## Popups

Any frame can block input to what is behind it with `block_input`. That is how popups, dropdowns and modals work. Give the popup a higher layer so it draws on top.

A frame or text that takes input already keeps what it does not take (a click on a hover-only frame, say) from everything behind it, its parent included. Give a part that takes input `.block_under(false)` if its parent should still get those events, such as selectable text inside a clickable card.
