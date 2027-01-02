# Layout

Layout decides where elements go and how big they are. `StackLayout`, `GridLayout`, `Align`, `Justify` and `Padding` are in `yoru::layout`, and `Size` and `Vec2` in `yoru::utils`.

## Sizes

Every element asks for a width and a height, as a `Size`:

| Size | Meaning |
|---|---|
| `Px(n)` | exactly `n` logical pixels |
| `Fill` | the parent's size, or in a row or column, an equal share of what the others leave |
| `Percent(n)` | a share of the parent's inner size, out of 100 |
| `Auto` | as big as the contents |

A `Fill` or `Percent` child counts as nothing towards an `Auto` parent, since it depends on that parent. A hidden child (`.visible(false)`) takes no room, and no gap in a row, column or grid.

Sizes are in **logical pixels**. They follow the display scale, so a layout looks the same on a HiDPI screen, while text and edges are drawn at full resolution.

## Fixed positions

Without a layout, `.at(Vec2::new(x, y))` puts an element at an offset inside its parent.

## Rows and columns

`ui.stack` adds a row or a column, and the closure adds its children:

```rust,ignore
// a column that fills the window
let page = StackLayout::vertical(Size::Fill, Size::Fill)
    .gap(12.0)
    .padding(16.0);

// a row of buttons, pushed to the right
let buttons = StackLayout::horizontal(Size::Fill, Size::Px(40.0))
    .gap(8.0)
    .justify(Justify::End);

ui.stack(page, |ui| {
    Text::new("Settings").build(ui);

    ui.stack(buttons, |ui| {
        Button::new("Cancel", 100.0, 40.0).build(ui);
        Button::new("Save", 100.0, 40.0).build(ui);
    });
});
```

- `gap` is the space between children, and `padding` the space inside the edges (`Padding::all`, `Padding::symmetric`, or a single number).
- `align` places children across the stack: for a row, up and down.
- `justify` places them along it, including `SpaceBetween`.

## Grids

`ui.grid` places children in cells that wrap to the width. Here, as many cells of at least 150 pixels as fit:

```rust,ignore
// as many columns as fit, each at least 150 wide
let gallery = GridLayout::new(Size::Fill, Size::Auto)
    .min_cell(150.0)
    .gap(16.0);

ui.grid(gallery, |ui| {
    for _ in 0..12 {
        Rect::new(Size::Fill, Size::Px(200.0), Color::hex(0xFFB454)).build(ui);
    }
});
```

Use `.columns(n)` instead for a fixed number of columns. A row is as high as its highest child.

## Scrolling and clipping

A panel with `.scrollable(true)` scrolls vertically, and `.scrollable_x(true)` horizontally. A scrolling element clips its children and shows draggable scrollbars, which `.scroll_bar(false)` hides. Shift and the wheel scrolls sideways. `.clip(true)` clips without scrolling. Both cut square, also with a `.radius(n)`, unless `.round_clip(true)` makes the content end at the round corners, and inside of the border. `Panel`, `ScrollArea`, `VirtualList` and `HoverArea` have it too, and a `Table` and the lists of a `Dropdown` and a `ComboBox` always do it.

[`ScrollArea`](widgets/containers.md) wraps this up for a scrolling column or row, and [`VirtualList`](widgets/lists.md) for very long ones.

## Layers

Children are drawn above their parents. Within one layer, rects are drawn first, then images, then text, so overlapping siblings in the same layer do not cover each other the way you might expect. Give the one on top a higher layer with `.layer(n)`, which counts from its parent, whether it is set when building or later through `frame_mut`.

## Rotation

Any element can be rotated, in degrees, clockwise around the middle of its box. Its children, clipping and input follow it. Rotation does not change the space the element takes in a layout.

```rust,ignore
let card = Rect::new(Size::Px(100.0), Size::Px(140.0), Color::hex(0xFFB454)).build(ui);

if let Some(geometry) = card.get_geometry(ui) {
    geometry.rotation = 8.0; // degrees
}
```

## Following the window

`ui.on_resize(|ui, size| ..)` runs with the window size, once at first and again whenever it changes. Grids and `Fill` sizes follow the window on their own.
