# Wheel and touchpad

## The wheel

A wheel handler returns whether it used the movement. If it returns `false`, the movement goes on to what scrolls behind it.

## Smooth scrolling

A mouse wheel jumps by notches. With smooth scrolling it glides to where each notch takes it. It is off unless you turn it on, but on in a window with `yoru-glass` widgets:

```rust,ignore
ui.set_smooth_scrolling(true);

// how long one notch takes
ui.set_smooth_scroll_time(Duration::from_millis(300));
```

## Drag to scroll

With `.drag_scroll(true)` the content can be dragged too, and glides on when you let go:

```rust,ignore
ScrollArea::new(Size::Px(320.0), Size::Px(200.0))
    .drag_scroll(true)
    .build(ui, |ui| { /* .. */ });
```

How long it goes on is up to you, about a second unless set. A longer time also takes it further, and `Duration::ZERO` stops it where you let go:

```rust,ignore
ui.set_drag_scroll_time(Duration::from_millis(500));
```

That is for the window. `.drag_scroll_time(..)` on an element, next to its `.drag_scroll(true)`, goes before it.

What is in it is then clicked when the button comes up instead of when it goes down, so dragging a list does not click the row under the pointer. Sliders, text inputs and everything else with an `on_drag` keep their own drag. Text in it cannot be selected with the mouse while there is something to scroll.

`Panel`, `ScrollArea`, `VirtualList`, their glass versions and your own frames have it.

## Autoscroll

`ui.set_autoscroll(true)` scrolls with the middle mouse button, as in a browser. It is off unless you turn it on, and for one window. Click something that scrolls with it and move away: the further, the faster. The next click, a key or the wheel ends it. Or hold the button while you move, and let go to end it.

It does not start on an element with an `on_mouse` of its own, which may want the middle button for something else, such as closing a tab.

## The touchpad

Two fingers scroll in any direction. When they are lifted, the scrolling goes on and slows down, until it reaches the end or you scroll again, click, press a key or lay two fingers on the touchpad. macOS and Windows do this themselves, and on Wayland Yoru does it. X11 does not tell a touchpad from a wheel, so there it stops with the fingers. A wheel handler gets this movement too.

`on_pinch` gets a pinch. Multiply your zoom by `pinch.scale`:

```rust,ignore
let mut zoom = 1.0;

Panel::new(Size::Fill, Size::Fill, Color::hex(0x181A20))
    .on_pinch(move |_, _, pinch| {
        zoom *= pinch.scale;
        println!("zoom {zoom} around {:?}", pinch.local);
        true // used, so nothing behind gets it
    })
    .build(ui, |_| {});
```

Like a wheel handler, it returns whether it used the pinch, and `false` passes it on to what is behind. Pinches work on macOS and Wayland. winit does not report them on Windows and X11.

`on_touchpad` gets everything the fingers do on macOS and Wayland, alongside the handlers above:

```rust,ignore
// turn the square with two fingers
Rect::new(Size::Px(200.0), Size::Px(200.0), Color::hex(0xFFB454))
    .on_touchpad(|ui, square, event| {
        if let TouchpadKind::Rotate { degrees } = event.kind
            && let Some(mut frame) = ui.frame_mut(square)
        {
            frame.geometry.rotation += degrees;
        }
    })
    .build(ui);
```

| `event.kind` | | macOS | Wayland |
|---|---|---|---|
| `Scroll` | two fingers scrolling, without the glide | yes | yes |
| `Pinch` | what to multiply the zoom by | yes | yes |
| `Rotate` | degrees, clockwise | yes | yes |
| `Pan` | how far the middle of a pinch moved | no | yes |
| `Hold` | fingers resting | no | yes |
| `DoubleTap` | a double tap with two fingers | yes | no |

`event.phase` says whether the gesture started, moved, ended or was cancelled. The element it started on gets all of it.
