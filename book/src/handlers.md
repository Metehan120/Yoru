# Handlers

A handler is a closure stored on an element: `on_click`, `on_hover`, `on_change` and so on. When one runs it gets `ui`, so it can add, remove or change **any** element, itself included.

That works because Yoru takes the handler out of the tree while it runs, and puts it back afterwards. Nothing is shared between widgets.

## Setting several at once

`set_handlers` looks the element up once for as many handlers as you set. Each is given the handle, and the ones of clicks, hover, focus, moves and drags also the element's style and geometry:

```rust,ignore
let idle = Color::hex(0x181A20);
let hovered = Color::hex(0x2E313B);

if let Some(mut handlers) = card.set_handlers(ui) {
    handlers
        .on_hover(move |_, _, (mut style, _)| style.color = hovered)
        .on_leave(move |_, _, (mut style, _)| style.color = idle)
        .on_click(|ui, card, _| {
            let _ = card.remove(ui);
        });
}
```

| On `set_handlers` | Of |
|---|---|
| `on_click`, `on_hover`, `on_leave`, `on_move`, `on_drag` | the pointer |
| `on_mouse`, `on_wheel`, `on_pinch`, `on_touchpad` | buttons, the wheel and the touchpad |
| `on_key`, `on_focus`, `on_blur` | the keyboard |
| `on_drop` | what is dragged onto it |
| `on_text` | text from an input method, on frames |
| `on_link` | a clicked link, on texts |

Setting one replaces what was there, and only repaints.

## Intelligent mutables

You never say what to redraw. Yoru notices what you did:

- Reading marks nothing, so a handler that only reads causes no redraw.
- A write lays the window out again, because a size might have changed.
- A change to a frame's style through `borrow_mut_style()`, or through the style a hover or click handler is given, only repaints and keeps the cached sizes.

```rust,ignore
let mut card = Frame::new(Size::Px(100.0), Size::Px(100.0), Color::hex(0x181A20));

// the style it is given is its own: writing to it is enough
card.set_on_hover(|_, (mut style, _)| style.color = Color::hex(0x2E313B));

ui.frame(card);
```

[Change tracking](internals/changes.md) explains how this works.

## Writing without marking

`no_redraw()` turns the noticing off, for code that writes many elements and asks for one layout itself, or that writes what should not show yet:

```rust,ignore
use yoru::mutable::FrameMut;

for row in rows {
    if let Some(mut frame) = row.get_mut(ui).map(FrameMut::no_redraw) {
        frame.geometry.height = Size::Px(32.0);
    }
}

ui.relayout();
```
