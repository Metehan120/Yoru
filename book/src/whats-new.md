# New APIs in 0.2

A short tour of what 0.2 adds to write apps with. [Updates](updates.md) lists every change, and [Migrating to 0.2](migration.md) shows what no longer builds.

## Handles

Adding an element gives a handle, which knows what kind of element it is. The element is changed and removed through it:

```rust,ignore
let title = Text::new("Hello").build(ui);

title.set_text(ui, "Saved");

if let Some(style) = title.get_style(ui) {
    style.color = Color::hex(0xFFB454);
}

let _ = title.remove(ui);
```

`get_mut` gives the whole element, `get_geometry` and `get_style` only that part. See [Elements and handles](elements.md).

## Reacting to input

`set_handlers` sets any number of handlers with one lookup. Each is given the handle, so there is no id to capture:

```rust,ignore
let idle = Color::hex(0x181A20);
let hovered = Color::hex(0x2E313B);

if let Some(mut handlers) = card.set_handlers(ui) {
    handlers
        .on_hover(move |_, _, (mut style, _)| style.color = hovered)
        .on_leave(move |_, _, (mut style, _)| style.color = idle)
        .on_click(|ui, card, _| {
            let _ = card.remove(ui);
        });
}
```

There is nothing to subscribe to and nothing to redraw by hand: Yoru sees what a handler writes to, and lays out or repaints as needed. See [Handlers](handlers.md).

## Errors that say why

What could only answer `false` before now returns `Result<(), UiError>`, and `load_font` says why a font was not taken:

```rust,ignore
if let Err(error) = card.focus(ui) {
    println!("not focused: {error}");
}
```

## Colors that change live

A `ColorId` is a color of a window. Everything drawn in it follows when it changes:

```rust,ignore
let canvas = ui.add_color(Color::hex(0x181A20));
ui.frame(Frame::new(Size::Fill, Size::Fill, canvas.color()));

let _ = ui.set_color(canvas, Color::hex(0xF4F4F6));

// the white theme, for every window
GlobalWidgetTheme::set_theme(WidgetTheme::light());
```

See [Themes](widgets/themes.md).

## Changing looks later

Every widget with a style has `set_style` on its handle. A [shared look](shared-looks.md) changes many things at once: frames, texts, widgets, or anything a closure applies.

```rust,ignore
let card = ui.create_shared();
card.attach(ui, sidebar)?;
card.attach(ui, toolbar)?;
card.set_backdrop(ui, Backdrop::blur(14.0))?;

let sliders = ui.create_shared();
sliders.attach_widget(ui, &volume)?;
sliders.set_value(ui, SliderStyle::default())?;
```

## Keyboard focus

Tab and Shift+Tab move through what takes keys or is clicked, and Enter and Space click it. It needs no code. To change it:

```rust,ignore
// this field wants Tab for itself
let _ = ui.set_keeps_tab(field, true);

// or no Tab traversal in this window at all
ui.set_tab_focus(false);
```

See [Focus and keyboard](focus.md).

## Drag and drop

A drag can carry a value, and a frame or a text can take it:

```rust,ignore
card.set_on_drag(|ui, _, drag| {
    if drag.phase == DragPhase::Start {
        let _ = ui.set_drag_data(7_usize);
    }
});

let _ = bin.on_drop(ui, |_, _, event| {
    if event.phase == DropPhase::Drop
        && let Some(number) = event.data::<usize>()
    {
        println!("dropped card {number}");
    }
});
```

`ui.start_drag` takes text and files to other apps. See [Dragging and dropping](dragging.md).

## Windows

`WindowOptions` can make a window without decorations, see-through or blurred, and `TitleBar` draws the title bar for the first:

```rust,ignore
TitleBar::new("Player").build(ui);
```

See [Windows](windows.md) and [See-through windows and title bars](window-looks.md).

## Screen readers

With the `accessibility` feature, you say what your nodes are, and build the tree a screen reader reads:

```rust,ignore
use yoru::access::{Access, Role};

ui.access(save, Access::new(Role::Button).label("Save"));
ui.access_root([save.id]);
```

See [Screen readers](accessibility.md).

## Without a window

`Headless` runs a UI that is never shown, for tests and screenshots:

```rust,ignore
let mut app = Headless::new(800.0, 600.0, 1.0)?;
app.setup(|ui| {
    Text::new("Hello").build(ui);
});

app.click(120.0, 40.0);
app.screenshot()?.save_png("hello.png")?;
```

See [Debugging](debugging.md).

## Animated widgets

Hover colors fade, and lists, popups and pages move into place. One widget is set with `animated(duration)` or `animated(None)` on its builder, and all of them are turned off with:

```rust,ignore
GlobalWidgetTheme::set_animations(false);
```

## App shell

Shortcuts for the whole window, a menu bar that shows and runs them, and a virtualized tree:

```rust,ignore
ui.on_shortcut(Shortcut::cmd('f'), move |ui| search.focus(ui));
```

See [Events](input.md#shortcuts), [MenuBar](widgets/pickers.md#menubar), [TreeView](widgets/lists.md#treeview) and, with the `svg` feature, [SVG](widgets/images-and-shapes.md#svg). The tree is on [glass](widgets/glass.md) too, as `GlassTreeView`.

## Tray

An icon in the system tray, with the `tray` feature, and hiding the window while the app keeps running. Closing the window can leave the app in the background:

```rust,ignore
ui.set_tray(Tray::new(rgba, 32, 32).item("Quit").run_in_background())?;
```

Without an icon, `unsafe { ui.set_run_in_background(true) }` does the same for closing, and you provide the way back. See [Windows](windows.md#hiding-and-the-system-tray).

## Also new

- [Glass widgets](widgets/glass.md), in the new `yoru-glass` crate.
- [Markdown](widgets/markdown.md) has tables, images, footnotes, alerts and definition lists.
- [Smooth scrolling](scrolling.md) for mouse wheels, off unless you turn it on.
