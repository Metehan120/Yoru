# Controls

Some controls can be used with the keyboard:

| Widget | Keys |
|---|---|
| An open `Dropdown` or `Menu` | Up, Down, Home and End move, Enter or Space picks, Escape closes |
| `Dropdown` with the focus | Enter, Space, Up, Down, Home or End opens it |
| `RadioGroup` with the focus | Up, Down, Home and End choose |
| `Slider` with the focus | The arrow keys move it by 5%, Home and End go to the ends |

An open list takes the focus by itself and gives it back when it closes. The others are given it by a click if you build them with `.focus_on_click(true)`, or by `ui.focus(handle.root)` after that. An `on_key` of your own replaces these keys.

The rest is up to your app, and Tab does not move the focus: handle keys with `on_key` on what has the focus, or for the whole window with `ui.on_keyboard_event`. See [Input](../input.md).

## Button

```rust,ignore
let save = Button::new("Save", 120.0, 36.0)
    .on_click(|_| println!("saved"))
    .build(ui);

save.set_text(ui, "Saved");
save.set_on_click(ui, |_| println!("saved already"));
```

## Checkbox and Toggle

```rust,ignore
let wrap = Checkbox::new("Wrap lines", 160.0)
    .checked(true)
    .on_change(|_, checked| println!("{checked}"))
    .build(ui);

let dark = Toggle::new()
    .at(Vec2::new(0.0, 40.0))
    .animated(Duration::from_millis(120))
    .on_change(|_, on| println!("{on}"))
    .build(ui);

wrap.set_checked(ui, false);
dark.set_on(ui, !dark.is_on());
```

`animated` slides the knob. Without it the toggle jumps.

## Slider and ProgressBar

Values go from 0 to 1:

```rust,ignore
let progress = ProgressBar::new(240.0).value(0.25).build(ui);

Slider::new(240.0)
    .at(Vec2::new(0.0, 24.0))
    .value(0.25)
    .on_change(move |ui, value| progress.set(ui, value))
    .build(ui);
```

## ColorPicker

A square for the saturation and brightness, a bar for the hue, and a field for the hex code:

```rust,ignore
let brush = ColorPicker::new(240.0)
    .value(Color::hex(0xFFB454))
    .on_change(|_, color| println!("{:?}", color.get_color()))
    .build(ui);

brush.set_value(ui, Color::hex(0x3E63DD)); // does not call on_change
let color = brush.value();
```

Colors are opaque: an alpha you pass in is ignored. The knobs stick out by half their size at the edges, so leave them some room inside anything that clips. To open it from a button, put it in a [`Popover`](containers.md).

## Spinner

A turning ring, for work that takes an unknown time:

```rust,ignore
let loading = Spinner::new(24.0).build(ui);
Spinner::set_visible(ui, loading, false);
```

Frames are drawn as long as it turns. When it or a parent is hidden it stops, and goes on once it is shown again. One that is only scrolled out of view keeps turning.

## RadioGroup

Round options, one under the other, of which one is chosen by clicking it:

```rust,ignore
let size = RadioGroup::new(["Small", "Medium", "Large"], 200.0)
    .selected(1)
    .on_change(|_, index| println!("picked {index}"))
    .build(ui);

size.set_selected(ui, Some(2)); // does not call on_change
assert_eq!(size.selected(), Some(2));
```

Nothing is selected until the user clicks or you call `.selected(..)`. `set_text` renames one option, and `set_style` changes colors and sizes.

## Dropdown

```rust,ignore
let speed = Dropdown::new(["0.5x", "1x", "2x"], 120.0)
    .selected(1)
    .on_change(|_, index| println!("{index}"))
    .build(ui);

speed.set_options(ui, ["slow", "fast"]);
```

The list opens above everything else and blocks input behind it, scrolled to the selected option. A click outside or Escape closes it. `set_style` changes the colors and sizes of the button and the list, and `set_placeholder` what it shows while nothing is selected.

## Menu

A list of items that opens at a point or under a node, over everything else. A click outside, a click on an item or Escape closes it. Unlike the other widgets it is built without a `ui`, and added when it first opens:

```rust,ignore
let menu = Menu::new(160.0)
    .item("Rename")
    .item("Duplicate")
    .separator()
    .disabled_item("Paste")
    .item("Delete")
    .on_select(|_, index| println!("item {index}"))
    .build();

// at the pointer, from a right click
menu.open_at(ui, event.cursor);
// or under a button
menu.open_below(ui, button);
```

`on_select` gets the index among the items, not counting separators. Disabled items and separators cannot be picked. The menu keeps itself inside the window.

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

tabs.select(ui, 1);
```

Every page is built once and hidden while not selected, so it keeps its state. `tabs.page(i)` is the id to add to it later.

## Tooltip

A tooltip is attached to something that is already there:

```rust,ignore
let delete = Button::new("Delete", 100.0, 36.0).build(ui);
Tooltip::new("This cannot be undone")
    .side(Direction::Down)
    .delay(Duration::from_millis(300))
    .attach(ui, delete.root);
```

It shows after the pointer rests on the target, and goes away on a press, the wheel, or when the pointer leaves. If it does not fit on the asked side, it goes to the other. It uses the target's hover and leave handlers, so setting those on the target afterwards replaces it.

## Toast

Short messages at the edge of the window that go away by themselves. Build one for the window, and show as many messages as you need:

```rust,ignore
let toast = Toast::new()
    .duration(Duration::from_secs(3))
    .align(Align::Center)
    .build(ui);

toast.show(ui, "Saved");

let error = ToastStyle { border_color: Color::hex(0xE5484D), ..ToastStyle::default() };
toast.show_styled(ui, "Could not save", error);
```

They stack up at the bottom right unless you set `align` or `top(true)`. A click takes a message away early, `clear` takes all of them, and `show` returns the id of the message for `ui.remove_element`.
