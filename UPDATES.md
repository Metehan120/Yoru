# Updates

## 0.2.0 (not released yet)

Glass widgets, themes, and a faster way to draw.

### `yoru-glass`

A new crate with widgets on glass: see-through, blurred, bent and animated. Buttons, toggles, sliders, checkboxes, radio groups, tab bars, tabs with pages, dropdowns, combo boxes, menus, text and number inputs, a date picker, progress bars, popovers, modals, collapsibles, toasts, tooltips, panels and a magnifying loupe. They all work from the keyboard.

`GlassPanel` and `GlassModal` hold other widgets, and `GlassTable`, `GlassColorPicker`, `GlassPasswordInput`, `GlassSpinner`, `GlassSplitter`, `GlassText`, `GlassMarkdown`, `GlassScrollArea` and `GlassVirtualList` put those of `yoru` on glass.

Glass has a theme of its own, `GlobalGlassTheme::set_theme`, apart from the one of `yoru`: light by default, with `GlassTheme::dark()`, `frosted()` and `clear()`, or your own colors, opacity, blur, shine, rim and shadow. `GlassColor` names its colors.

### Themes

- `ui.add_color(color)` adds a color a window can change. `ui.set_color(id, color)` changes everything that has it, at any time. Nothing is measured again, it is only painted again.
- `.alpha(..)` and `.lighten(..)` make a color more see-through or lighter, and a variable stays one.
- The default styles are made of such colors. `WidgetColor::Accent` colors all widgets, and `WidgetColor::Accent.on(Widget::Slider)` one kind of them.
- `GlobalWidgetTheme::set_theme` colors every window. `WidgetTheme::light()` is a white theme, and you can make your own.
- `WindowColor::Background` and `WindowColor::ScrollBar` are the window behind everything and the scrollbar thumbs.
- `ui.add_color(..)` and `ui.remove_color(..)` make and drop colors while the app runs.
- `ui.color(..)` reads a variable, and `ui.mix(..)` animates between two.
- `set_global_colors` gives colors to every window, for crates with widgets of their own.

### Faster

- What is behind a piece of glass is only looked at again when something there changed.
- The GPU renderer was reworked, so a frame has less to record.
- Selecting text in an input no longer lags with fonts that are slow to shape.
- Mouse moves are handled at most once per frame, however often the mouse reports. `ui.disable_move_coalescing(true)` gives every one.

### A tree for screen readers

Off unless you turn the `accessibility` feature on. Only Linux has been tried so far, Windows and macOS are only known to compile. Nothing is in the tree unless you put it there, by id:

```rust,ignore
ui.access(save, Access::new(Role::Button).label("Save"));
ui.access(panel, Access::new("toolbar").children([save]));
ui.access_root([panel]);
```

A role can be one of `Role` or any string. A click from the screen reader runs the node's `on_click`. The widgets say nothing by themselves.

### Also new

- Tab and Shift+Tab move the focus as in a browser: through what takes keys or is clicked, in the order it was built, and inside a modal while one is open. Enter and Space click, and a ring shows where the focus is (`WindowColor::FocusRing`, or per node with `ui.set_focus_ring`; black on glass, white on dark glass, `GlassColor::FocusRing`). `ui.set_tab_stop`, `ui.set_keeps_tab`, `ui.disable_tab_focus`, `ui.focus_next` and `ui.focus_previous` change this.
- `ui.on_drop(id, ..)` makes a node a drop target for what `ui.set_drag_data(..)` gives a drag.
- The `profile` feature also measures the time the GPU takes for a frame.
- `TextInputHandle::set_on_focus` tells when a field gets or loses the focus.
- `Date::from_typed` reads a date as people write it.
- `Markdown` draws tables.
- An example: `theme`.

### Upgrading from 0.1.2

Set the version to `0.2.0`. Code that uses the widgets and `Ui` needs no changes.

Three things look, compare or behave differently:

- Tab moves the focus now. A key handler that wants Tab for itself needs `ui.set_keeps_tab(id, true)`.
- `ACCENT`, `ACCENT_HOVER` and `ON_ACCENT` are variables now. They draw as before, but are no longer equal to the plain color.
- The background of selected text in a `Text` is the accent color.

## 0.1.2

This one is about widgets: four new ones, rounded clipping, and scrolling to anything you want.

### New widgets

- **`Table`**: rows and columns under a header that stays in place. Click a header to sort, drag its edge to resize the column, and select rows with the mouse or the keyboard. Only the rows on screen are built, so 100,000 of them are fine.
- **`NumberInput`**: a number field with a range, a step and decimals. The buttons and the up and down keys step it, and a comma works as the point.
- **`ComboBox`**: a dropdown to type in, which shows only the options that fit. It can hold thousands.
- **`DatePicker`**: a field to type a date in, with a calendar.
  - It reads dates as people write them: `2026-12-29`, `29.12.2026`, `29 dec`, `12/29`, or only `29`.
  - In the calendar the wheel turns the months, and a click on the title goes to all months, then the years.
  - The date format, the names of months and days, and the first day of the week can be changed.

All four can be restyled down to the details, also later with `set_style`. `ComboBox` and `DatePicker` also take the `DropdownStyle` you may already have, and `NumberInput` a `TextInputStyle`.

### Rounded clips

A frame with `.round_clip(true)` cuts what is inside it to its rounded corners, also when it is rotated, scrolled or inside another one. Texts and images are cut too.

`Panel`, `ScrollArea`, `HoverArea` and `VirtualList` have the option. An open `Dropdown` and the new `Table` and `ComboBox` list do it by themselves.

It is part of the shaders that draw everything anyway, so there is no extra render pass or texture.

### Scrolling

- `ui.scroll_to(id)` scrolls just far enough to show an element, also one that was only just added.
- `ui.scroll_offset_at(id)` tells where that would be without going there, so you can animate it.
- `scroll_to_row(ui, row)` does it for a `VirtualList` or a `Table`, also for rows that are not built yet.

### Also new

- `ui.system_theme()` and `ui.on_system_theme(..)` tell whether the system is light or dark. Linux does not report it, so there it is `None`.
- `ui.is_stale(id)` tells whether an element is gone.
- Two examples: `table` and `round_clip`.

### Faster

- Texts that did not change are no longer copied every time something else does.
- Measuring a text no longer works out where each of its letters is.

### Fixed

- A `Splitter` keeps the least room of both panes when the window gets smaller, and goes back to its size when there is room again.
- A `Toggle` that is changed while it slides no longer ends up showing the old state.
- A removed `ColorPicker` is freed.

### Upgrading from 0.1.1

Set the version to `0.1.2`. Code that uses the widgets and `Ui` needs no changes.

Only one thing can break: `raw_elements::frame::Frame` has a new public field, `round_clip`. If you write a `Frame { .. }` with every field by hand, add it, or use `Frame::new`.

### Good to know

- `Date::today_utc` is the day in UTC, as Rust's standard library does not know the user's time zone. If your app does, pass it to `DatePicker::today`.
- All rows of a `Table` have the same height.
- A round clip follows rounded rectangles and circles. Other shapes, such as stars, are cut at their box.

## 0.1.1

Glass, and touchpads.

### Backdrops

Any frame can show what is behind it: blurred, bent at the edges like thick glass, or magnified.

```rust,ignore
Panel::new(Size::Px(320.0), Size::Px(64.0), Color::rgba(20, 20, 30, 90))
    .radius(32)
    .layer(5)
    .backdrop(Backdrop::blur(16.0).bend(1.0))
    .build(ui, |ui| { /* what is on the glass */ });
```

- It works on real elements: texts, images and other glass.
- Most widgets with a surface take one too, such as buttons, text inputs, dropdowns, menus, modals, popovers, tooltips and toasts. Their default styles are opaque, so set a see-through background.
- It sees the layers below its own, so give it a `.layer(..)` above what it should show.
- An app that uses none does not pay for it.

The `liquid_glass` example is built on it, with no shader of its own.

### Touchpads

- Scrolling glides on after the fingers are lifted, now on Wayland too. X11 cannot tell a touchpad from a wheel, so there it still stops.
- `on_pinch` is for zooming, and `on_touchpad` for the raw gestures, such as rotating. Both work on macOS and Wayland.

### Upgrading from 0.1.0

`raw_elements::frame::Frame` has a new public field, `backdrop`. Only code that writes a `Frame { .. }` with every field by hand has to add it.
