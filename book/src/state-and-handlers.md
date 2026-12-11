# State and handlers

## Handlers

A handler is a closure stored on an element: `on_click`, `on_hover`, `on_change` and so on. When one runs it gets `ui`, so it can add, remove or change **any** element, itself included.

That works because Yoru takes the handler out of the tree while it runs, and puts it back afterwards. Nothing is shared between widgets.

## Ids

Every element has a `NodeId`. It is small and `Copy`, so a closure can capture it freely. If the element is removed, the id finds nothing: calls on it do nothing, and they cannot reach something new that reused its place.

```rust,ignore
let title = Text::new("Hello").build(ui);

if let Some(mut text) = ui.text_mut(title) {
    text.style.color = Color::hex(0xFFB454);
}

ui.remove_element(title);
assert!(ui.text_mut(title).is_none());
```

`ui.frame_mut(id)`, `ui.text_mut(id)`, `ui.stack_mut(id)` and `ui.grid_mut(id)` give you the element itself to read or change.

## Changing the tree later

```rust,ignore
let list = Panel::new(Size::Px(240.0), Size::Px(320.0), Color::hex(0x181A20))
    .scrollable(true)
    .build(ui, |_| {});

ui.child_of(list, |ui| {
    Text::new("added later").build(ui);
});
ui.clear_children(list);
```

`child_of` adds under an existing element, `clear_children` empties it, and `remove_element` removes an element with everything under it, along with their tasks and animations.

## Intelligent mutables

You never say what to redraw. Yoru notices what you did:

- Reading marks nothing, so a handler that only reads causes no redraw.
- A write lays the window out again, because a size might have changed.
- A change to a frame's style through `borrow_mut_style()`, or through the style a hover or click handler is given, only repaints and keeps the cached sizes.

```rust,ignore
let mut card = Frame::new(Size::Px(100.0), Size::Px(100.0), Color::hex(0x181A20));
card.set_on_hover(|_, (mut style, _)| style.color = Color::hex(0x2E313B));
ui.frame(card);
```

[Change tracking](internals/changes.md) explains how this works.

## Sharing state

A handler has to own what it uses, so it cannot borrow a local variable. When several handlers need the same data, put it in an `Rc<RefCell<_>>`. `setup_with` makes one and passes it in:

```rust,ignore
fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut app = App::new();
    app.setup_with(Vec::<String>::new(), |ui, items| {
        let shown = Text::new("0 items").build(ui);
        Button::new("Add", 120.0, 36.0)
            .at(Vec2::new(0.0, 32.0))
            .on_click(move |ui| {
                let mut items = items.borrow_mut();
                items.push("milk".to_string());
                Text::set_text(ui, shown, &format!("{} items", items.len()));
            })
            .build(ui);
    });
    app.run()
}
```

Do not hold a `borrow_mut` across a call that runs another handler on the same state, or the `RefCell` panics.

## Connecting data to the UI

Yoru does not derive the UI from your data. For a label, the connecting line is `Text::set_text`. For a long list it is `list.set_count`, and otherwise `ui.clear_children(id)` and building the rows again. Keeping the two in step is your job, and in return nothing runs behind your back.
