# Containers

A widget that holds other widgets takes a closure that adds its children.

## Panel

A box with children. It is what most of a window is made of:

```rust,ignore
Panel::new(Size::Px(400.0), Size::Px(300.0), Color::hex(0x181A20))
    .radius(10)
    .border(1.0, Color::hex(0x2E313B))
    .scrollable(true)
    .build(ui, |ui| {
        Text::new("Inside the panel").build(ui);
    });
```

`ui.scroll_to(id)` scrolls an element into view, however deep it is inside scrolling panels, areas or stacks, and also right after it was added. `ui.scroll_offset_at(id)` only returns the offset that would take, to animate to it with `ui.set_scroll`. Both move no further than they have to. `ui.scroll_to_top(id)` and `ui.scroll_offset_at_top(id)` put it at the top instead, for a jump to a section.

`.block_input(true)` stops clicks, hover and the wheel from reaching what is behind it, for popups and modals. `.hover(color)` changes color under the pointer, and `.on_hover(..)` and `.on_leave(..)` run your own code. They work together.

## ScrollArea

Scrollbar thumbs are translucent white. On a light theme, give the window a darker one with
`ui.set_scroll_bar_color(Color::rgba(0, 0, 0, 90))`.

A scrolling column, or a row with `.horizontal(true)`:

```rust,ignore
let log = ScrollArea::new(Size::Px(320.0), Size::Px(200.0))
    .gap(4.0)
    .padding(8.0)
    .build(ui, |_| {});

// add a line
log.add(ui, |ui| {
    Text::new("one more line").build(ui);
});

// go back to the top
log.scroll_to(ui, Vec2::ZERO);

// remove every line
let _ = log.clear(ui);
```

## Splitter

Two panes with a divider between them that the user drags. Each pane is filled by a closure:

```rust,ignore
let split = Splitter::horizontal(Size::Fill, Size::Fill)
    .first_size(220.0)
    .min_sizes(140.0, 240.0)
    .on_resize(|_, width| println!("left pane is {width}"))
    .build(
        ui,
        |ui| {
            Text::new("left").build(ui);
        },
        |ui| {
            Text::new("right").build(ui);
        },
    );

// move the divider. The minimum sizes still hold
split.set_size(ui, 300.0);
```

`horizontal` puts the panes side by side, `vertical` one above the other. `first_size` is the size of the first pane along the divider, in pixels, and the second takes the rest. The handle has the ids of both panes and the divider (`first`, `divider`, `second`), if you want to change them.

## Collapsible

A header that shows and hides what is under it when it is clicked:

```rust,ignore
let advanced = Collapsible::new("Advanced", Size::Fill)
    .on_change(|_, open| println!("open: {open}"))
    .build(ui, |ui| {
        Checkbox::new("Verbose log", 200.0).build(ui);
    });

// open it from code. This does not call `on_change`
advanced.set_open(ui, true);
```

The content is a column that is built once, and keeps its state while hidden. In a column, what is below moves up when it closes. It is closed at first unless you set `.open(true)`. For an accordion, close the others in `on_change`.

## Tabs

Each tab has a label and a closure that builds its page:

```rust,ignore
let tabs = Tabs::new(400.0, 300.0)
    .tab("General", |ui| {
        Text::new("general settings").build(ui);
    })
    .tab("Audio", |ui| {
        Text::new("audio settings").build(ui);
    })
    .build(ui);

// show the second tab
tabs.select(ui, 1);
```

Every page is built once and hidden while not selected, so it keeps its state. `tabs.page(i)` is the id to add to it later.

## HoverArea

A region that reports the pointer entering, moving and leaving, over all of its children, with an optional marker that follows it:

```rust,ignore
// an area without a look of its own, which knows where the mouse is
HoverArea::new(Size::Px(300.0), Size::Px(160.0))
    .on_enter(|_| println!("in"))
    .on_leave(|_| println!("out"))
    .on_move(|_, mouse| println!("at {:?}", mouse.local))
    .build(ui, |ui| {
        Text::new("hover me").build(ui);
    });
```

`build` gives a `HoverAreaHandle`, with the frame in `root`. Its `set_style` changes the colors, the border and the marker, and keeps your callbacks.
