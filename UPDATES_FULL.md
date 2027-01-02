# Updates, in full

Every change since 0.1.2. The short version is in [UPDATES.md](UPDATES.md).

## 0.2.1

- `.drag_scroll(true)` on what scrolls: drag the content, and it glides on when you let go. Clicks inside wait for the button to come up, so a drag clicks nothing. `ui.set_drag_scroll_time(..)` sets how long it glides, and `.drag_scroll_time(..)` does for one element.
- `ui.set_autoscroll(true)`: scrolling with the middle mouse button, as in a browser.
- `ColorId::new(color)`: a color for all windows, made without a `Ui`, which `set_global_colors` can change.
- `ui.scroll_to_top(id)` and `ui.scroll_offset_at_top(id)`: to the top of the view, for a jump to a section.
- `ProgressBar::indeterminate(true)`, for work that cannot tell how far it is, and for `GlassProgressBar`.
- `Button::hover_border(color)`, and `Headless::waker()`.

## 0.2.0

### `yoru-glass`, a new crate

Widgets on glass: see-through, blurred, bent and animated.

- Controls: `GlassButton`, `GlassToggle`, `GlassSlider`, `GlassCheckbox`, `GlassRadioGroup`, `GlassTabBar`, and `GlassTabs` with a page under each tab.
- Pickers and inputs: `GlassDropdown`, `GlassComboBox`, `GlassMenu`, `GlassTextInput`, `GlassNumberInput`, `GlassDatePicker`.
- Surfaces and feedback: `GlassPanel`, `GlassModal`, `GlassPopover`, `GlassCollapsible`, `GlassToasts`, `GlassTooltip`, `GlassProgressBar`.
- What is built can be changed as with `yoru`: texts, options, ranges, widths and handlers, all placed widgets take `at`, `visible`, mouse and key handlers, buttons take icons (the `icons` feature, on by default), and menus have separators and disabled items.
- `GlassLoupe`, a magnifying glass that can be dragged around.
- Widgets of `yoru` on glass: `GlassTable`, `GlassColorPicker`, `GlassPasswordInput`, `GlassSpinner`, `GlassSplitter`, `GlassText`, `GlassMarkdown`, `GlassScrollArea`, `GlassVirtualList` and `GlassTreeView`. What has no glass look is there under `Plain` names: `PlainRect`, `PlainCircle` and the other shapes, `PlainImage`, `PlainCanvas`, `PlainHoverArea`, `PlainPanel` and `PlainText`.
- One widget can look different: every builder has `style`, which takes a `GlassStyle`, with colors for the parts: `text`, `faint`, `accent`, `on_accent`, `highlight`, `knob` and `track`. Most can be changed later with `set_style`.
- The `accessibility`, `clipboard-image` and `thread-pool` features, passed on to `yoru`.
- `GlassTitleBar`, for a window without decorations: minimize, maximize, close, dragging and a double click to maximize.
- `GlassMenuBar`, with `GlassMenu::shortcut`: menus that switch under the pointer and with Left and Right, and run the shortcuts of their items.
- `GlassTextInput` has `multiline`, `clear_on_submit` and `secret`.
- Widgets that animate have `animated`, and follow `GlobalWidgetTheme::set_animations`.
- `GlassPanel` has `scrollable_x`, `scroll_bar`, `clip`, `block_input` and `hover`.
- Glass over the see-through parts of a `transparent` window no longer turns dark.
- Its own theme: `GlobalGlassTheme::set_theme` with `GlassTheme::light()` (the default), `dark()`, `frosted()`, `clear()` or your own colors, opacity, blur, shine, rim and shadow. `GlassColor` names its colors. Colors change live, the rest applies to widgets built afterwards.
- The keys of `yoru`'s widgets work: arrows, Home, End and Enter in dropdowns and menus, arrows and Enter in combo boxes, arrows in sliders, radio groups and number inputs.
- Its focus ring is black, white with `GlassTheme::dark()`, and set by `GlassColor::FocusRing`.
- Glass is light by default, and makes the widgets of `yoru` light too where no `GlobalWidgetTheme` was set.
- Examples: `basic`, `more` and `studio`, which shows every widget, switches to the dark theme, opens a glass menu on right click, and has a Code tab with a live example and its source for each widget. The `studio` of `yoru` has the same tab.

### Colors and themes

- `ColorId` is a color a window can change, and `ColorId::color` what goes where a color does. Yoru hands out the ids.
- `Color::alpha` and `Color::lighten` keep a variable a variable.
- `Ui::set_color`, `Ui::color` and `Ui::mix` set, read and animate between colors.
- `Ui::add_color` and `Ui::remove_color` make and drop colors while the app runs.
- `set_color` and `remove_color` give `UiError::NoColor` for a removed one, and repaint only when something changed.
- `Ui::create_shared` makes a `Shared` look that elements are attached to: frame and text styles, gradient stops, backdrop and cursor, and with `attach_with` any value of a widget's own. A change is written into what is attached. Every widget with a style now has `set_style`: the color picker, splitter, progress bar, virtual list, collapsible, menu, menu bar, modal, popover, tooltip, toasts, hover area and spinner got one, on glass the color picker, splitter, spinner, loupe and toasts. `HoverArea::build` and `Spinner::build` give `HoverAreaHandle` and `SpinnerHandle`, with the element in `root`. `Ui::parent_of` and `Ring::set_look` are new. `attach_widget` takes the handle of any widget of `yoru` or `yoru-glass` with a style, and your own through `Styled`. `AsGlass` gives a `GlassStyle` to panels and to the glass widgets that return a handle of `yoru`. `Ui::remove_shared` drops it.
- `set_global_colors` and `ColorLayer` give colors to every window, for crates with widgets of their own.
- `WindowColor` has `Background`, `ScrollBar` and `FocusRing`.
- `WidgetColor` names the colors of the widgets, `Widget` the kinds of widget, and `WidgetColor::on` colors one kind only.
- `WidgetTheme`, with `WidgetTheme::light()`, and `GlobalWidgetTheme::set_theme`.
- `WidgetTheme::change_all` sets a color, such as the accent, for every widget at once.
- The default styles of all widgets, and of Markdown, are made of these variables.
- A color change only paints again. Nothing is measured again.
- `ACCENT`, `ACCENT_HOVER` and `ON_ACCENT` are variables.

### Keyboard focus

- Escape closes only what was opened last: a list in a modal closes without the modal. `ui.on_escape` does the same for your own.
- Tab passes the rows of a table and the days of a calendar, which the arrows move through.
- Tab and Shift+Tab go through what takes keys or is clicked, in the order it was built, and scroll to it.
- While something that blocks input covers the window, such as a modal, the focus stays in it.
- Enter and Space click a focused node that has no key handler.
- A focus ring shows where the keyboard is. A mouse click hides it.
- `Ui::focus` also takes nodes with only a click handler.
- `Ui::focus_next`, `Ui::focus_previous`, `Ui::set_tab_stop`, `Ui::set_keeps_tab`, `Ui::set_tab_focus` and `Ui::set_focus_ring`.
- Sliders, radio groups and dropdowns take keys without `focus_on_click`, which now only decides whether a click focuses them. Tab stops once at a radio group.

### A tree for screen readers

- A cargo feature, `accessibility`, off by default. It uses AccessKit, on Linux, Windows and macOS. Only Linux has been run.
- `Ui::access`, `Ui::access_root` and `Ui::clear_access`, with `access::{Access, Role, Value}`. Without the feature they are not there, and on other systems than those they do nothing.
- Only nodes you put in the tree are looked at, and only what changed is sent. Hidden and removed nodes are left out.
- A screen reader can click and focus a node, and nothing under a modal.
- What you say about a node does not follow the node: call `Ui::access` again when it changes. There are no text carets yet.
- An example: `screen_reader`.

### Without a window

- The `headless` feature, on by default, in `yoru-core`, `yoru` and `yoru-glass`.
- `Headless::new(width, height, scale)` builds a UI with no window, which needs a GPU but no display. `setup` builds it.
- Input: `move_to`, `click`, `mouse_down`, `mouse_up`, `scroll`, `key`, `type_text` and `set_modifiers`.
- Time only passes with `advance`, for animations, timers and multi-clicks.
- `screenshot` gives a `Screenshot` with `pixel` and `save_png`. `debug_tree` and `debug_at` are the reports of `Ui`.
- `input::ModifiersState` is exported.
- `Ui::debug_tree` flags a node that a clip or the window cuts (`CUT`) or leaves nothing of (`OUTSIDE`).
- The `studio` of `yoru-glass` takes `--click`, `--move`, `--wait`, `--type`, `--key`, `--scroll`, `--screenshot`, `--tree` and `--at`.

### App shell

- `Ui::on_shortcut` and `input::Shortcut`. A field to type in keeps its editing keys.
- `Menu::shortcut` shows keys beside an item.
- `MenuBar`, `MenuBarStyle` and `MenuBarHandle`: menus that switch under the pointer and with Left and Right, and run the shortcuts of their items.
- `TreeView`, `TreeViewStyle` and `TreeViewHandle`, and `Widget::TreeView` for its theme colors. A double click on a row opens or closes it. `TreeViewHandle::set_style` restyles a built one.
- The studios have a tree view, as a card and in the Code tab. The one of `yoru` also has a menu bar with zoom, and an SVG example and folder icons.
- `Svg`, behind the new `svg` feature.
- `Tray`, `Ui::set_tray` and `remove_tray`, behind the new `tray` feature. On Linux without GTK. `Tray::run_in_background` hides the window instead of closing it.
- Window settings asked for before the window exists, such as `set_title` or `set_fullscreen` in `setup`, are applied when it opens, and are kept over hiding it.
- `Tray::on_error`, for an icon the system will not take.
- `remove_element`, `clear_children`, `unload_texture`, `cancel`, `remove_event`, `remove_state` and `load_font` return `Result`, with the new errors `NoTask`, `NoEvent`, `NoState` and `BadFont`.
- `unsafe Ui::set_run_in_background`, the same without a tray icon. The caller promises a way to show the window again or to quit.
- `Ui::set_window_visible` and `window_visible`.
- Examples: `app_shell` and `tray`.

### Windows

- `TitleBar`, for a window without decorations, with `TitleBarStyle`.
- `WindowOptions` has `max_size`, `decorations`, `transparent`, `blur`, `position`, `maximized`, `fullscreen`, `level` and `icon`, and `App::set_window_options` gives them to the main window.
- `Ui::set_window_level`, `set_min_window_size`, `set_max_window_size`, `request_window_size`, `focus_window` and `drag_window`.
- `transparent` windows show what is behind them where `WindowColor::Background` is see-through. Not with DirectX on Windows.

### Drag and drop

- `Ui::on_drop` and `set_on_drop` make a frame or a text a drop target.
- `Ui::set_drag_data` gives a drag something to carry.
- `DropEvent` and `DropPhase` (`Enter`, `Over`, `Leave`, `Drop`). `DropEvent::data` reads what is carried.
- `Ui::start_drag` drags text or files out to other apps, with `input::DragOut`. On Wayland, Windows and macOS.

### Other additions

- `ColorPicker::alpha` and `GlassColorPicker::alpha` add a bar for how see-through the color is, and take `#RRGGBBAA` in the field.
- `ui.set_smooth_scrolling(true)` makes a mouse wheel glide to where each notch takes it. Off unless turned on, but on in a window with glass widgets. `ui.set_smooth_scroll_time` sets how long a notch takes.
- `TextInputHandle::set_on_focus` tells when a field gets or loses the focus.
- `Date::from_typed` reads a date as people write it.
- `Markdown` draws tables: a bold head, a line under each row, and the column alignment of the source. Columns are equally wide.
- The `profile` feature also measures the GPU: `gpu frame` and `gpu backdrops`.
- Examples: `theme`, `shared_looks`, `drag_and_drop` and `studio`, which shows every widget. `studio` takes the place of `widgets`, and `slider`, `hover`, `tabs`, `text_input` and `anime_small` are gone.

### Rendering

- What is behind a piece of glass is only looked at again when something below it changed.
- A frame is one render pass, and one more for each layer of glass with something new behind it.
- Glass reads the window itself where the system allows it, and a canvas of the renderer's own elsewhere.
- Only the areas and the sizes a blur can read are made, two sizes in one pass where possible. Glass that is far apart, such as a toolbar and a tab bar, is looked behind apart, in up to 4 areas of the same pass.
- The pipelines share the screen and transform bindings (`gpu/pipeline.rs`) and their common shader code (`wgsl/common.wgsl`).
- Blurred and bent glass looks less pixelated.
- A wide blur is done once on the small versions and kept with them, so a pixel of glass takes 4 samples of it instead of 25. It costs a texture of a third of the window for each layer with glass.
- Mouse moves are handled at most once per frame, however often the mouse reports. `Ui::set_move_coalescing(false)` turns it off.

### Fixed

- Selecting text in an input no longer lags with fonts that are slow to shape: the last text layout is kept.
- `GlassLoupe` no longer folds what is near its rim back over itself.

### Markdown

- Images: `Markdown::images`, `MarkdownHandle::set_images` and `GlassMarkdown::images` take a function that gives the pixels of an address as a `MarkdownImage`. An image is made smaller where it does not fit.
- Footnotes, listed at the end.
- GitHub alerts, such as `> [!NOTE]`.
- Definition lists.
- Front matter is left out. HTML shows as text, as written.

### Typed handles

- `Ui::frame`, `Ui::text`, `Ui::stack` and `Ui::grid` return `FrameHandle`, `TextHandle`, `StackHandle` and `GridHandle`, each the `NodeId` with its kind in the type. This breaks code that keeps the result as a `NodeId`: use its `id`.
- The widgets that returned a `NodeId` return a handle too: `Text` a `TextHandle`; `Panel`, `Image`, `Canvas`, `Spinner`, `HoverArea` and the shapes a `FrameHandle`.
- `Text::set_text(ui, id, ..)` and `Text::set_rich(ui, id, ..)` are gone: call `set_text` and `set_rich` on the `TextHandle`.
- The parts in widget handles (`ButtonHandle::root`, `ScrollAreaHandle::content`, `SplitterHandle::first` and the like) are handles of their kind, and so is what `Toast::show`, `TabsHandle::page` and `TitleBarHandle::buttons` give.
- In `yoru-glass`, the builds that returned a `NodeId`, such as `GlassPanel` and `GlassSpinner`, return a handle.
- `get_mut(ui)` on a handle reads or changes its element, and gives `None` once it is removed.
- Handles have the common `Ui` methods on them: `remove`, `focus`, `add`, `clear`, `animate`, `after` and more. Their callbacks are given the handle.
- `get_geometry(ui)` on any handle, and `get_style(ui)` on a `FrameHandle` or `TextHandle`, give only that part to change.
- `set_handlers(ui)` on a `FrameHandle` or `TextHandle` sets any number of handlers with one lookup: `on_click`, `on_hover`, `on_drag`, `on_key` and the rest, each given the handle.
- `Ui` methods take a handle or a `NodeId`.

`Ui::disable_global_select(true)` is now `Ui::set_global_select(false)`: like the other switches on `Ui`, it takes whether the thing is on.

`no_relayout()` on `FrameMut` and the other wrappers is now `no_redraw()`.

### Errors

- `focus`, `on_drop`, `set_focus_ring`, `set_tab_stop`, `set_keeps_tab`, `change_cursor`, `load_texture`, `scroll_to`, `set_drag_data`, `start_drag` and `drag_window` return `Result<(), UiError>` instead of `bool`, on `Ui` and on the handles. The error says why: the node was removed, it cannot be focused, the pixels do not match the size and so on. Code that ignored the `bool` gets a warning: write `let _ = ..`, or handle it.

### Changed memory behaviour

- `Ui::shrink_memory` frees only GPU memory, the empty image pages. It no longer shrinks the tree.

### Upgrading from 0.1.2

Set the version to `0.2.0`; `MIGRATION.md` shows each change with code before and after. Code that keeps what `Ui` or a plain widget returns as a `NodeId`, or calls `Text::set_text` or `Text::set_rich`, needs the changes under "Typed handles". These behave differently:

- `on_mouse`, `on_mouse_event`, `on_move` and `on_drag` get one move per frame while frames are being drawn, and a drag has the whole way moved in `delta`. Where every point counts, as in a drawing app, use `ui.set_move_coalescing(false)`.
- The widgets animate, and `Toggle` slides unless its handle is told not to. `GlobalWidgetTheme::set_animations(false)` turns animations off, and `animated(duration)` or `animated(None)` on a widget's builder goes over that for the one widget.
- Tab moves the focus. A key handler that wants Tab for itself needs `ui.set_keeps_tab(id, true)`, and `ui.set_tab_focus(false)` turns it off for a window.
- A focused node with only a click handler is clicked by Enter and Space.
- Sliders, radio groups and dropdowns can be focused without `focus_on_click`.
- `ACCENT`, `ACCENT_HOVER` and `ON_ACCENT` draw as before, but are no longer equal to the plain color.
- The background of selected text in a `Text` is the accent color.
