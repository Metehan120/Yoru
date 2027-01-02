# Text input

```rust,ignore
let search = TextInput::new(240.0).placeholder("Search").build(ui);
let hint = Text::new("").at(Vec2::new(0.0, 48.0)).build(ui);

// while typing
search.set_on_change(move |ui, text| {
    hint.set_text(ui, format!("looking for {text}"));
});

// on Enter
search.set_on_submit(|_, text| println!("search for {text}"));
```

The handle reads and writes the content with `text()` and `set_text(ui, ..)`, and `focus(ui)` gives it the keyboard.

## Options

- `.multiline(true)`: several lines, with wrapping. Enter adds a line, and Ctrl+Enter submits.
- `.clear_on_submit(true)`: empties the field after Enter.
- `.secret(true)`, or `PasswordInput`: hides what is typed. A secret cannot be copied out.
- `.style(TextInputStyle { .. })`: colors, sizes, caret and blink time.

## NumberInput

A field for a number, with buttons to step it. The up and down arrow keys do the same:

```rust,ignore
// from 0.5 to 4, in steps of 0.25
NumberInput::new(120.0)
    .range(0.5, 4.0)
    .step(0.25)
    .value(1.0)
    .on_change(|_, zoom| println!("zoom {zoom}"))
    .build(ui);
```

What is typed counts as soon as it is a number in the range. Enter or leaving the field moves it into the range, or puts the last value back if it is no number. It has as many decimals as the step, unless `.decimals(n)` says otherwise, and a comma works as the point.

`.style(..)` and `set_style` take a `TextInputStyle` to look like other fields, or a `NumberInputStyle`, which also has the colors and sizes of the buttons. A `button_width` of 0 leaves them out.

## Editing

| Key | Does |
|---|---|
| Arrows, Home, End | Move the caret. With Shift, select |
| Ctrl+Left, Ctrl+Right | Move by word |
| Backspace, Delete | Delete. With Ctrl, a word |
| Ctrl+A | Select all |
| Ctrl+C, Ctrl+X, Ctrl+V | Copy, cut, paste |
| Ctrl+Z | Undo |
| Ctrl+Shift+Z, Ctrl+Y | Redo |
| Escape | Leave the field |

On macOS the shortcuts use Command, and words are moved over with Option. Command with left and right goes to the ends of the line, and with up and down to those of the text. `ui.shortcut()` and `ui.word_jump()` report the right key for the system.

The mouse places the caret and selects, a double click takes a word and a triple click a block. Input methods for Chinese, Japanese and Korean work, with the text being composed shown in place. Combined emoji and accents are edited as one character.

Undo takes back a word of typing, a run of deleting, or one paste or cut at a time, and calls `on_change` like any edit. `set_text` with a new text and `clear_on_submit` start over, so there is nothing to undo after them.
