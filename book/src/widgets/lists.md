# Lists and tables

## VirtualList

For long lists. It builds only the rows that are on screen, plus a little around them, so a list with tens of thousands of items stays cheap:

```rust,ignore
// only the rows on screen are built
VirtualList::new(320.0, 400.0)
    .count(100_000)
    .row(|ui, index, _| {
        Text::new(&format!("item {index}")).build(ui);
    })
    .build(ui);
```

- The row closure is called when a row comes into view, with its index. Take the content from your own data.
- Rows can have different heights. The list measures each row it builds and estimates the rest.
- The list does not watch your data. Call `set_count` when the number of items changes, and `refresh` when their content does.
- A row's own state is gone once it scrolls away, so keep state in your data.
- `.fit(|window| size)` resizes the list with the window.
- `.fill()` makes it take the room its parent has, such as a pane of a `Splitter`, and follow it.
- `list.scroll_to_row(ui, 5_000)` shows a row, also one that is not built yet. It moves no further than it has to, and a row far away goes to the top.

## TreeView

Things in things, such as folders. Your data stays with you: a node is a `u64` of your choosing, and the tree asks for the ones under it when it opens.

```rust,ignore
let tree = TreeView::new(240.0, 400.0)
    .roots([ROOT])
    .children(move |node| files.children(node))
    .has_children(move |node| folders.is_folder(node))
    .row(move |ui, node| {
        Text::new(&names.of(node)).build(ui);
    })
    .on_select(|_, node| println!("{node}"))
    .build(ui);
```

What you build in a row sits side by side and centered, such as an icon and then a text, and a click on it is a click on the row. Only the rows on screen are built. Right and Left open and close, and the arrows, Home and End move. Call `refresh` after your data changed. `has_children` decides which rows get an arrow; without it `children` is asked for each row that is built. `set_style` on the handle restyles a built tree, and `GlassTreeView` is the one on [glass](glass.md).

## Table

Rows and columns under a header that stays in place. It is a `VirtualList` inside, so only the rows on screen are built:

```rust,ignore
let files = [("notes.txt", "2 KB"), ("photo.png", "3 MB")];

Table::new(Size::Px(600.0), Size::Px(400.0))
    .column("Name", 300.0)
    .column("Size", 120.0)
    .count(files.len())
    // called for each cell that is on screen
    .cell(move |ui, row, column| {
        let (name, size) = files[row];
        let shown = if column == 0 { name } else { size };
        Text::new(shown).build(ui);
    })
    .on_select(|_, row| println!("row {row}"))
    .build(ui);
```

- A cell can hold any widget, not only a text. It is cut off where its column ends.
- Drag the edge of a header to resize its column. When the columns are wider than the table, it scrolls sideways.
- With `.on_sort`, clicking a header sorts by it, and clicking again turns the order around. Yoru only shows the arrow: sort your data in the callback, and the rows are built again after it. The selection is cleared, as another row is there now.
- With `.on_select`, a click selects a row, and then the arrow keys, Home and End move the selection. The texts in the cells cannot be selected then.
- Like the list, it does not watch your data: call `set_count` and `refresh`.
- All rows have the height `row_height` of the style. `set_style` changes it later, with the colors and the rest, and `.backdrop(..)` makes the table glass.
