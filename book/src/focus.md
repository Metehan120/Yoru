# Focus and keyboard

Clicking focuses a text input, and anything marked `focus_on_click`. Everything else with a key handler is focused from code with `ui.focus(id)`. Escape unfocuses unless the element asks to stay focused. `ui.focused()` tells you who has it. A [screen reader](accessibility.md) is told of the focus when the node is in the tree you built for it.

## Tab

Tab and Shift+Tab go through what takes keys or is clicked, in the order it was built, and scroll to it. Enter and Space click a focused element that has no key handler. While a `Modal` or anything else that blocks input covers the window, the focus stays in it.

```rust,ignore
// move the focus from code, as Tab and Shift+Tab do
ui.focus_next();
ui.focus_previous();

// Tab passes this one
let _ = card.set_tab_stop(ui, false);

// this one wants Tab for its own key handler
let _ = editor.set_keeps_tab(ui, true);

// no Tab traversal in this window
ui.set_tab_focus(false);
```

## The focus ring

A ring shows where the keyboard is, and a mouse click hides it. `WindowColor::FocusRing` is its color for the window, and one element can have its own, or none:

```rust,ignore
let _ = ui.set_color(WindowColor::FocusRing, Color::hex(0xFFB454));

// its own color
let _ = card.set_focus_ring(ui, Color::WHITE);

// no ring on this one
let _ = card.set_focus_ring(ui, Color::TRANSPARENT);
```

## Escape

Escape closes only what was opened last, so a list in a modal closes without the modal. `on_escape` puts a thing of your own in that line:

```rust,ignore
let escape = ui.on_escape(move |ui| {
    let _ = panel.remove(ui);
});

// when it is closed another way
let _ = ui.remove_event(escape);
```

## Keys of the widgets

Some controls can be used with the keyboard:

| Widget | Keys |
|---|---|
| An open `Dropdown` or `Menu` | Up, Down, Home and End move, Enter or Space picks, Escape closes |
| `Dropdown` with the focus | Enter, Space, Up, Down, Home or End opens it |
| `ComboBox` with the focus | Typing searches, Up and Down move, Enter picks, Escape leaves it as it was |
| An open `DatePicker` | The arrow keys move by days and weeks, Page Up and Page Down by months, with Shift by years, Home and End to the ends of the week, Enter or Space picks, Delete clears, Escape closes |
| `DatePicker` with the focus | Enter takes the typed date, Down opens the calendar |
| `RadioGroup` with the focus | Up, Down, Home and End choose |
| `Slider` with the focus | The arrow keys move it by 5%, Home and End go to the ends |

An open list takes the focus by itself and gives it back when it closes. The others are given it by a click if you build them with `.focus_on_click(true)`, or by `ui.focus(handle.root)` after that. An `on_key` of your own replaces these keys.

Tab and Shift+Tab move the focus. Other keys are up to your app: handle them with `on_key` on what has the focus, or for the whole window with `ui.on_keyboard_event`. See [Events](input.md).
