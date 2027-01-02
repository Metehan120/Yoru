# Pickers and menus

## Dropdown

```rust,ignore
let speeds = ["0.5x", "1x", "2x"];

Dropdown::new(speeds, 120.0)
    .selected(1) // 1x
    .on_change(move |_, index| println!("{}", speeds[index]))
    .build(ui);
```

The list opens above everything else and blocks input behind it, scrolled to the selected option. A click outside or Escape closes it. `set_style` changes the colors and sizes of the button and the list, and `set_placeholder` what it shows while nothing is selected.

## ComboBox

A `Dropdown` to type in, for when there are many options. It shows those that have what was typed in them:

```rust,ignore
let cities = ["Ankara", "Istanbul", "Izmir"];

// type to narrow the list down
ComboBox::new(cities, 240.0)
    .placeholder("City")
    .on_change(move |_, index| println!("{}", cities[index]))
    .build(ui);
```

The index is the one among all options, not among those that show. Only the rows in view are built, so there can be thousands. `.style(..)` takes a `DropdownStyle` to look like a `Dropdown`, or a `ComboBoxStyle` to set everything: the field with its caret and focus border, the arrow, and the list with its row height, shadow and how many rows show.

## DatePicker

A field to type a date in. A click on it or on its button opens a calendar:

```rust,ignore
let today = Date::today_utc();

// any day within a year from now
DatePicker::new(200.0)
    .placeholder("Due")
    .range(today, today.add_months(12))
    .on_change(|_, date| match date {
        Some(date) => println!("due {date}"),
        None => println!("cleared"),
    })
    .build(ui);
```

- People can type `2026-12-29`, `29.12.2026`, `29 dec`, `12/29`, or only `29` for a day of the month it is at. Where the day and the month could be either, the order of the `format` counts. What is no date, or out of the range, puts the last one back.
- In the calendar the wheel turns the months, and a click on the title shows all months, then the years. The buttons at the bottom pick today and clear the date. `.clearable(false)` is for a date that has to be there.
- `Date` is a year, a month and a day. It can be compared, printed as `2026-12-29`, and moved with `add_days` and `add_months`.
- The standard library does not know the user's time zone, so the day it marks as today is the one in UTC. If your app knows better, pass it to `.today(date)`.
- `.style(..)` takes a `DropdownStyle` too, or a `DatePickerStyle`, where the calendar has its own colors, fonts and size of a day.
- `.format(|date| ..)` writes the date another way, `.names(months, weekdays)` and `.button_texts(today, clear)` translate the calendar, and `.sunday_first(true)` starts the weeks on Sunday.

Every part of these styles can be changed on its own, and later with `set_style`, as when the app switches themes:

```rust,ignore
let paper = Color::hex(0xFFFFFF);
let ink = Color::hex(0x1A1B20);

let look = DropdownStyle {
    background: paper,
    text: ink,
    ..DropdownStyle::default()
};
city.set_style(ui, look);

// a date picker takes the same look, with bigger days
due.set_style(
    ui,
    DatePickerStyle {
        cell: Vec2::splat(44.0),
        cell_radius: 22,
        ..look.into()
    },
);
```

`Date::from_typed` reads dates the same way for a field of your own. It takes the text, how your app writes a date, the month names, the day to fill in what is left out, and today:

```rust,ignore
let months = [
    "January", "February", "March", "April", "May", "June",
    "July", "August", "September", "October", "November", "December",
]
.map(String::from);

let today = Date::today_utc();
let date = Date::from_typed("2 feb", |date| date.to_string(), &months, today, today);
```

## MenuBar

A row of titles that each open a `Menu`:

```rust,ignore
let file = Menu::new(220.0)
    .item("Save")
    .shortcut(Shortcut::cmd('s'))
    .separator()
    .item("Quit")
    .on_select(|ui, index| if index == 1 { ui.close() });

MenuBar::new().menu("File", file).build(ui);
```

While one menu is open, the others open under the pointer, and Left and Right go between them. A `shortcut` is shown beside its item, and in a `MenuBar` also picks it while the menu is shut. It is drawn in the window, and is not the menu bar of macOS.

## Menu

A list of items that opens at a point or under a node, over everything else. A click outside, a click on an item or Escape closes it. Unlike the other widgets it is built without a `ui`, and added when it first opens:

```rust,ignore
let menu = Menu::new(160.0)
    .item("Rename")
    .item("Duplicate")
    .separator()
    .item("Delete")
    .on_select(|_, index| println!("item {index}"))
    .build();

// open it under a button
let button = Button::new("File", 100.0, 36.0).build(ui);
button.set_on_click(ui, move |ui| menu.open_below(ui, button.root.id));
```

`on_select` gets the index among the items, not counting separators. Disabled items and separators cannot be picked. The menu keeps itself inside the window.
