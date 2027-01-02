# Updates

## 0.2.1

- `.drag_scroll(true)` on what scrolls: drag the content, and it glides on when you let go. Clicks inside wait for the button to come up, so a drag clicks nothing. `ui.set_drag_scroll_time(..)` sets how long it glides, and `.drag_scroll_time(..)` does for one element.
- `ui.set_autoscroll(true)`: scrolling with the middle mouse button, as in a browser.
- `ColorId::new(color)`: a color for all windows, made without a `Ui`, which `set_global_colors` can change.
- `ui.scroll_to_top(id)` and `ui.scroll_offset_at_top(id)`: to the top of the view, for a jump to a section.
- `ProgressBar::indeterminate(true)`, for work that cannot tell how far it is, and for `GlassProgressBar`.
- `Button::hover_border(color)`, and `Headless::waker()`.

## 0.2.0

The big one: a second widget library made of glass, themes, keyboard focus, drag and drop, screen readers, window controls and a reworked renderer.

### `yoru-glass`

A new crate with widgets on glass: see-through, blurred, bent and animated. All of them work from the keyboard.

- **Controls:** buttons, toggles, sliders, checkboxes, radio groups, tab bars and tabs with pages.
- **Pickers and inputs:** dropdowns, combo boxes, menus, text and number inputs, and a date picker.
- **Surfaces and feedback:** panels, modals, popovers, collapsibles, toasts, tooltips and progress bars.
- **`GlassLoupe`:** a magnifying glass you can drag around.
- **`GlassTitleBar`:** a title bar for a window without decorations.
- **`GlassMenuBar`:** menus along the top, with shortcuts.
- **Animations:** `animated` per widget, and `GlobalWidgetTheme::set_animations` turns them off for glass too.
- **Per widget looks:** `style` on a widget changes the glass of that one.
- **The rest of `yoru`:** table, color picker, password input, spinner, splitter, text, Markdown, scroll area and virtual list, all on glass. Shapes, images and canvases are there under `Plain` names.
- **Its own theme:** light by default, with `GlassTheme::dark()`, `frosted()` and `clear()`, or your own colors, opacity, blur, shine, rim and shadow.

The new `studio` example shows every widget, with a live example and its source for each. `yoru` has one too.

### Themes

- Shared looks: attach frames, texts, widgets or your own closures to one and change them all at once.
- `WidgetTheme::light()` is a white theme, and `GlobalWidgetTheme::set_theme` colors every window. You can make your own.
- `WidgetColor::Accent` colors all widgets, and `WidgetColor::Accent.on(Widget::Slider)` one kind of them. `WidgetTheme::change_all` does it for every kind at once.
- `ui.add_color(color)` makes a color of your own, and `ui.set_color(id, color)` changes everything that has it while the app runs. Nothing is measured again, it is only painted again.
- `.alpha(..)` and `.lighten(..)` make variants that follow their color, `ui.color(..)` reads one, and `ui.mix(..)` animates between two.
- The window behind everything, the scrollbar thumbs and the focus ring have colors too.

### Keyboard focus

- Tab and Shift+Tab move through what takes keys or is clicked, in the order it was built, and scroll to it. Enter and Space click.
- A ring shows where the keyboard is, and a mouse click hides it.
- A modal keeps the focus inside, and Escape closes only what was opened last.
- `ui.set_tab_stop`, `ui.set_keeps_tab`, `ui.set_focus_ring` and `ui.set_tab_focus` change how it behaves.

### Drag and drop

- `ui.on_drop(id, ..)` makes a node a target for what `ui.set_drag_data(..)` gives a drag.
- `ui.start_drag(..)` drags text or files out to other apps, on Wayland, Windows and macOS.

### Windows

- Windows can be see-through and blurred, drop their decorations, stay on top or at the bottom, open maximized or fullscreen, and have an icon, a position and a maximum size. `App::set_window_options` gives all of that to the main window.
- `TitleBar` is a title bar for a window without decorations, and `ui.drag_window()` moves it for one of your own.
- `Ui` also changes the level and size limits, asks for a size and focuses the window.

### A tree for screen readers

Off unless you turn the `accessibility` feature on. Only Linux has been tried so far, Windows and macOS are only known to compile. Nothing is in the tree unless you put it there, by id:

```rust,ignore
ui.access(save, Access::new(Role::Button).label("Save"));
ui.access(panel, Access::new("toolbar").children([save]));
ui.access_root([panel]);
```

A role can be one of `Role` or any string. A click from the screen reader runs the node's `on_click`. The widgets say nothing by themselves.

### Without a window

With the `headless` feature, on by default, `Headless` runs a UI that is never shown. It takes clicks, the wheel and keys, lets time pass when told to, and saves a screenshot or prints the tree. Good for screenshot tests, and for tools and AI that write UI code and cannot see it. Turn off the default features to leave it out.

```rust,ignore
let mut app = Headless::new(800.0, 600.0, 1.0)?;
app.setup(|ui| { /* build */ });
app.click(120.0, 40.0);
app.advance(Duration::from_millis(300));
app.screenshot()?.save_png("ui.png")?;
```

### Also new

- `ColorPicker::alpha` adds a bar for how see-through the color is.
- `ui.debug_tree()` flags what is cut off by a clip or the window.
- `ui.set_smooth_scrolling(true)` makes a mouse wheel glide. On by itself in a window with glass widgets.
- `Markdown` draws tables.
- `Date::from_typed` reads a date as people write it.
- `TextInputHandle::set_on_focus` tells when a field gets or loses the focus.
- The `profile` feature also measures the time the GPU takes for a frame.
- New examples besides the studios: `theme`, `shared_looks`, `app_shell`, `drag_and_drop`, `tray` and `screen_reader`.

### App shell

- `ui.on_shortcut(Shortcut::cmd('s'), ..)` for keyboard shortcuts.
- `MenuBar`, with shortcuts shown beside the items, and `TreeView`, which only builds the rows on screen and opens a node on a double click.
- `Svg`, with the `svg` feature.
- Failures say why: removing, cancelling and loading a font return `Result`. Window settings made in `setup` are no longer lost.
- A system tray icon with a menu, and `ui.set_window_visible`. `Tray::run_in_background` keeps the app running when its window is closed, and `unsafe ui.set_run_in_background` does so without an icon.
- `GlassTreeView` in `yoru-glass`.

### Animations

The widgets of `yoru` animate: hover colors fade, checkmarks grow in, and lists, popups and pages slide into place. `GlobalWidgetTheme::set_animations(false)` turns it off, and `animated` on a widget's builder sets that one alone.

### Faster

- The GPU renderer was reworked, so a frame has less to record.
- What is behind a piece of glass is only looked at again when something there changed, and a wide blur takes far fewer samples.
- Glass that is far apart, such as a toolbar and a tab bar, no longer pays for the window between them.
- Mouse moves are handled at most once per frame, however often the mouse reports.
- A color change only paints again.
- `Markdown` draws images (you give the pixels with `images`), footnotes, GitHub alerts and definition lists, and leaves out front matter.

### Fixed

- Selecting text in an input no longer lags with fonts that are slow to shape.
- Blurred and bent glass looks less pixelated.

### Upgrading from 0.1.2

Set the version to `0.2.0`. `MIGRATION.md` shows each change with code before and after.

`Ui::frame`, `Ui::text`, `Ui::stack` and `Ui::grid` return a handle now (`FrameHandle`, `TextHandle`, `StackHandle`, `GridHandle`) instead of a `NodeId`. Passing one to `Ui` works as before. Where you keep it as a `NodeId`, use its `id`. Each handle also has `get_mut(ui)` for its own element, and the common `Ui` methods, such as `remove`, `add` and `animate`, and `set_handlers(ui)` for setting its handlers.

The widgets that returned a `NodeId` do the same: `Text` gives a `TextHandle`, and `Panel`, `Image`, `Canvas`, `Spinner`, `HoverArea` and the shapes give a `FrameHandle`. The parts in widget handles, such as `ButtonHandle::root`, are handles too, and so is what `yoru-glass`, `Toast::show`, `Tabs` pages and the title bar buttons give. `Text::set_text(ui, id, ..)` and `Text::set_rich(ui, id, ..)` are now `handle.set_text(ui, ..)` and `handle.set_rich(ui, ..)`.

`Ui::shrink_memory` frees only GPU memory now, and no longer shrinks the tree.

`Ui::disable_global_select(true)` is now `Ui::set_global_select(false)`.

`no_relayout()` on `FrameMut` and the other wrappers is now `no_redraw()`.

What can fail, such as `focus`, `load_texture` and `drag_window`, returns `Result<(), UiError>` instead of `bool`.

These behave differently:

- Tab moves the focus now. A key handler that wants Tab for itself needs `ui.set_keeps_tab(id, true)`.
- `on_mouse`, `on_mouse_event`, `on_move` and `on_drag` get one move per frame. A drawing app that needs every point uses `ui.set_move_coalescing(false)`.
- `ACCENT`, `ACCENT_HOVER` and `ON_ACCENT` are variables now. They draw as before, but are no longer equal to the plain color.
- The background of selected text in a `Text` is the accent color.

`WindowOptions` has new public fields, so writing a `WindowOptions { .. }` with every field by hand no longer builds. Start from `WindowOptions::new`.

### Good to know

- A see-through window takes a compositor, and DirectX on Windows usually cannot do it.
- Wayland lets a window choose neither its position nor whether it stays on top.
- Nothing can be dragged out to other apps on X11.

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
