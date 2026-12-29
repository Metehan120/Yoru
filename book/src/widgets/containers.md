# Containers and lists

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

`ui.scroll_to(id)` scrolls an element into view, however deep it is inside scrolling panels, areas or stacks, and also right after it was added. `ui.scroll_offset_at(id)` only returns the offset that would take, to animate to it with `ui.set_scroll`.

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

log.add(ui, |ui| {
    Text::new("one more line").build(ui);
});
log.scroll_to(ui, Vec2::new(0.0, 0.0));
log.clear(ui);
```

## Splitter

Two panes with a divider between them that the user drags. Each pane is filled by a closure:

```rust,ignore
let split = Splitter::horizontal(Size::Fill, Size::Fill)
    .first_size(220.0)
    .min_sizes(140.0, 240.0)
    .on_resize(|_, size| println!("first pane is {size}"))
    .build(
        ui,
        |ui| { Text::new("left").build(ui); },
        |ui| { Text::new("right").build(ui); },
    );

split.set_size(ui, 300.0); // clamped to the minimums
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

advanced.set_open(ui, true); // does not call on_change
```

The content is a column that is built once, and keeps its state while hidden. In a column, what is below moves up when it closes. It is closed at first unless you set `.open(true)`. For an accordion, close the others in `on_change`.

## Modal

A card over a dimmed backdrop that takes all the input, so nothing behind it can be reached while it is open. It is built hidden, and the closure adds the content of the card:

```rust,ignore
let confirm = Modal::new(Size::Px(320.0), Size::Px(120.0))
    .on_close(|_| println!("closed"))
    .build(ui, |ui| {
        Text::new("Delete this file?").at((24.0, 24.0)).build(ui);
    });

// a button that closes it needs the handle, so it is added to the card afterwards
let cancel = confirm.clone();
ui.child_of(confirm.card, |ui| {
    Button::new("Cancel", 100.0, 36.0)
        .at((24.0, 64.0))
        .on_click(move |ui| cancel.close(ui))
        .build(ui);
});

confirm.open(ui);
```

A click on the backdrop and Escape close it, unless you turn that off with `close_on_backdrop(false)` or `close_on_escape(false)`. `open`, `close` and `toggle` do not call `on_close` twice. Menus and dropdowns opened from inside it appear above it. `remove` takes it out of the window for good.

## Popover

A box with any content that opens under a button, without a shade over the window:

```rust,ignore
let colors = Popover::new(Size::Px(272.0), Size::Px(270.0)).build(ui, |ui| {
    ColorPicker::new(240.0).at((16.0, 16.0)).build(ui);
});

let button = Button::new("Color", 120.0, 36.0).build(ui);
button.set_on_click(ui, move |ui| colors.open_below(ui, button.root));
```

It goes above the button when only that fits, and stays inside the window. A click outside or Escape closes it and calls `on_close`. The content is built once and keeps its state. For a list of actions, use a [`Menu`](controls.md).

## VirtualList

For long lists. It builds only the rows that are on screen, plus a little around them, so a list with tens of thousands of items stays cheap:

```rust,ignore
let list = VirtualList::new(320.0, 400.0)
    .count(100_000)
    .row(|ui, index, _| {
        Text::new(&format!("item {index}")).build(ui);
    })
    .build(ui);

list.set_count(ui, 200_000);
list.refresh(ui);
```

- The row closure is called when a row comes into view, with its index. Take the content from your own data.
- Rows can have different heights. The list measures each row it builds and estimates the rest.
- The list does not watch your data. Call `set_count` when the number of items changes, and `refresh` when their content does.
- A row's own state is gone once it scrolls away, so keep state in your data.
- `.fit(|window| size)` resizes the list with the window.
- `.fill()` makes it take the room its parent has, such as a pane of a `Splitter`, and follow it.
- `list.scroll_to_row(ui, 5_000)` shows a row, also one that is not built yet. It moves no further than it has to, and a row far away goes to the top.

## Table

Rows and columns under a header that stays in place. It is a `VirtualList` inside, so only the rows on screen are built:

```rust,ignore
let table = Table::new(Size::Px(600.0), Size::Px(400.0))
    .column("Name", 300.0)
    .column("Size", 120.0)
    .count(count)
    .cell(move |ui, row, column| {
        let file = &cells.borrow()[row];
        let text = if column == 0 { file.name.clone() } else { file.size.to_string() };
        Text::new(&text).build(ui);
    })
    .on_sort(move |_, sort| sort_files(&mut files.borrow_mut(), sort.column, sort.ascending))
    .on_select(|_, row| println!("row {row}"))
    .build(ui);

table.scroll_to_row(ui, 5_000);
```

- A cell can hold any widget, not only a text. It is cut off where its column ends.
- Drag the edge of a header to resize its column. When the columns are wider than the table, it scrolls sideways.
- With `.on_sort`, clicking a header sorts by it, and clicking again turns the order around. Yoru only shows the arrow: sort your data in the callback, and the rows are built again after it. The selection is cleared, as another row is there now.
- With `.on_select`, a click selects a row, and then the arrow keys, Home and End move the selection. The texts in the cells cannot be selected then.
- Like the list, it does not watch your data: call `set_count` and `refresh`.
- All rows have the height `row_height` of the style. `set_style` changes it later, with the colors and the rest, and `.backdrop(..)` makes the table glass.

## HoverArea

A region that reports the pointer entering, moving and leaving, over all of its children, with an optional marker that follows it:

```rust,ignore
HoverArea::new(Size::Px(300.0), Size::Px(160.0))
    .on_enter(|_| println!("in"))
    .on_leave(|_| println!("out"))
    .on_move(|_, pointer| println!("{:?}", pointer.local))
    .build(ui, |ui| {
        Text::new("hover me").build(ui);
    });
```
