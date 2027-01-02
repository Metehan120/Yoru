use crate::UiError;
use crate::widgets::motion::Motion;
use std::{
    cell::RefCell,
    fmt,
    rc::Rc,
    time::{SystemTime, UNIX_EPOCH},
};

use crate::widgets::theme::Widget;
use crate::{
    FrameHandle, NodeId, TextHandle, Ui,
    input::{ElementState, Key, KeyEvent, NamedKey},
    raw_elements::frame::Frame,
    utils::{Backdrop, Color, Cursor, Direction, Font, Size, Vec2},
    widgets::{
        DropdownStyle, Popover, PopoverHandle, PopoverStyle, Text, TextInput, TextInputHandle,
        TextInputStyle,
        common::{Callback, LINE_HEIGHT, Placement, confirms, line_height, part, set_part},
    },
};

/// Six weeks, which every month fits in.
const CELLS: usize = 42;
/// The months of a year, or as many years, in rows of three.
const TILES: usize = 12;
/// How far the wheel turns for a month.
const TURN: f32 = 40.0;
const MONTH_NAMES: [&str; 12] = [
    "January",
    "February",
    "March",
    "April",
    "May",
    "June",
    "July",
    "August",
    "September",
    "October",
    "November",
    "December",
];
const DAY_NAMES: [&str; 7] = ["Mo", "Tu", "We", "Th", "Fr", "Sa", "Su"];

/// Look of a `DatePicker`. One made from a `DropdownStyle` looks like that `Dropdown`.
///
/// ```
/// # use yoru::{widgets::{DatePicker, DatePickerStyle}, utils::{Color, Vec2}};
/// # fn demo(ui: &mut yoru::Ui) {
/// let style = DatePickerStyle {
///     // a larger calendar with round days
///     cell: Vec2::splat(44.0),
///     cell_radius: 22,
///     today: Color::hex(0x7AA2F7),
///     ..DatePickerStyle::default()
/// };
/// DatePicker::new(200.0).style(style).build(ui);
/// # }
/// ```
#[derive(Clone, Copy)]
pub struct DatePickerStyle {
    pub field: TextInputStyle,
    /// The arrow in the field, and its button under the pointer.
    pub arrow: Color,
    pub arrow_size: Vec2,
    pub arrow_hover: Color,
    /// The calendar, and what follows is about it too.
    pub calendar: Color,
    pub border_color: Color,
    pub border_width: f32,
    pub radius: u32,
    /// Alpha 0 for no shadow.
    pub shadow: Color,
    /// The room around everything in it.
    pub padding: f32,
    pub text: Color,
    /// The weekdays, and the days of other months.
    pub faded: Color,
    /// What is out of the range.
    pub disabled: Color,
    pub font_size: f32,
    /// Of the weekdays and the buttons at the bottom.
    pub small_font_size: f32,
    pub font: Font,
    /// The day the arrow keys are at, and what is under the pointer.
    pub hover: Color,
    pub selected: Color,
    pub selected_text: Color,
    /// The border of today.
    pub today: Color,
    pub today_width: f32,
    /// The size of a day, which the calendar grows with.
    pub cell: Vec2,
    pub cell_radius: u32,
}

impl Default for DatePickerStyle {
    fn default() -> Self {
        DropdownStyle::of(Widget::DatePicker).into()
    }
}

impl From<DropdownStyle> for DatePickerStyle {
    fn from(style: DropdownStyle) -> Self {
        Self {
            field: style.into(),
            arrow: style.placeholder,
            arrow_size: Vec2::new(10.0, 6.0),
            arrow_hover: style.hover,
            calendar: style.list,
            border_color: style.border_color,
            border_width: style.border_width,
            radius: style.radius,
            shadow: PopoverStyle::default().shadow,
            padding: 12.0,
            text: style.text,
            faded: style.placeholder,
            disabled: style.border_color,
            font_size: style.font_size,
            small_font_size: style.font_size - 2.0,
            font: style.font,
            hover: style.hover,
            selected: style.selected,
            selected_text: style.selected_text,
            today: style.selected,
            today_width: 1.0,
            cell: Vec2::new(36.0, 32.0),
            cell_radius: style.radius.saturating_sub(2),
        }
    }
}

impl DatePickerStyle {
    /// The height of the names of the weekdays.
    fn weekdays(&self) -> f32 {
        (self.cell.y() * 0.875).round()
    }

    /// The size of the days with their weekdays, which the months and years take too.
    fn grid(&self) -> Vec2 {
        Vec2::new(7.0 * self.cell.x(), self.weekdays() + 6.0 * self.cell.y())
    }
}

/// A day of the Gregorian calendar, in the years 0 to 9999. It is written as `2026-12-29`.
///
/// ```
/// use yoru::widgets::Date;
///
/// let date = Date::new(2028, 2, 28).unwrap();
/// assert_eq!(date.add_days(2).to_string(), "2028-03-01");
/// assert_eq!(Date::new(2027, 2, 29), None);
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Date {
    // in the order they are compared in
    year: i32,
    month: u8,
    day: u8,
}

impl Date {
    const FIRST: Self = Self {
        year: 0,
        month: 1,
        day: 1,
    };
    const LAST: Self = Self {
        year: 9999,
        month: 12,
        day: 31,
    };

    /// `None` if there is no such day. Months and days start at 1.
    pub fn new(year: i32, month: u8, day: u8) -> Option<Self> {
        let valid = (0..=9999).contains(&year)
            && (1..=12).contains(&month)
            && (1..=days_in(year, month)).contains(&day);
        valid.then_some(Self { year, month, day })
    }

    /// The day it is in UTC, which around midnight is not the one it is for the user. The standard
    /// library does not know their time zone.
    pub fn today_utc() -> Self {
        let passed = SystemTime::now().duration_since(UNIX_EPOCH);
        Self::from_days(passed.map_or(0, |time| time.as_secs() as i64 / 86_400))
    }

    pub fn year(&self) -> i32 {
        self.year
    }

    /// From 1 to 12.
    pub fn month(&self) -> u8 {
        self.month
    }

    pub fn day(&self) -> u8 {
        self.day
    }

    /// From 0 for Monday to 6 for Sunday.
    pub fn weekday(&self) -> u8 {
        // the first day of 1970 was a Thursday
        (self.to_days() + 3).rem_euclid(7) as u8
    }

    pub fn add_days(self, days: i64) -> Self {
        Self::from_days(self.to_days().saturating_add(days))
    }

    /// The same day in another month, or its last one if that is shorter.
    pub fn add_months(self, months: i32) -> Self {
        let month = (self.year * 12 + i32::from(self.month) - 1).saturating_add(months);
        let (year, month) = (month.div_euclid(12), month.rem_euclid(12) as u8 + 1);
        if year < 0 {
            return Self::FIRST;
        }
        if year > 9999 {
            return Self::LAST;
        }
        let day = self.day.min(days_in(year, month));
        Self { year, month, day }
    }

    /// Reads a date as people type it, as `DatePicker` does: with any signs between, and the month as
    /// a number or a name. Numbers are taken in the order `format` writes them in. A year or month
    /// left out is that of `near`, and a year of two digits is the one of the hundred around `today`.
    ///
    /// ```
    /// # use yoru::widgets::Date;
    /// let months = ["January", "February", "March", "April", "May", "June", "July", "August",
    ///     "September", "October", "November", "December"].map(String::from);
    /// let today = Date::new(2026, 12, 30).unwrap();
    /// let typed = Date::from_typed("2 feb", |date| date.to_string(), &months, today, today);
    /// assert_eq!(typed, Date::new(2026, 2, 2));
    /// ```
    pub fn from_typed(
        text: &str,
        format: impl Fn(Date) -> String,
        months: &[String; 12],
        near: Date,
        today: Date,
    ) -> Option<Date> {
        let (mut numbers, mut month, mut unknown) = (Vec::new(), None, false);
        for word in words(text) {
            if word.starts_with(|c: char| c.is_ascii_digit()) {
                numbers.push(word);
            } else if let Some(found) = month_of(&word, months) {
                month = Some(found);
            } else {
                unknown = true;
            }
        }
        // a misspelled month is not to be left out
        if unknown && month.is_none() && numbers.len() < 3 {
            return None;
        }

        let mut order = Self::order(&format, months).to_vec();
        // all in one, as in 29122026
        if let [number] = &numbers[..]
            && number.len() == 8
            && month.is_none()
        {
            let (number, mut at) = (number.clone(), 0);
            numbers.clear();
            for part in &order {
                let len = if *part == Part::Year { 4 } else { 2 };
                numbers.push(number[at..at + len].to_string());
                at += len;
            }
        }
        // a long number is the year wherever it is
        let long = numbers.iter().position(|number| number.len() > 2);
        let mut year = long.map(|i| numbers.remove(i));
        if month.is_some() {
            order = vec![Part::Day, Part::Year];
        } else if long == Some(0) {
            order = vec![Part::Month, Part::Day];
        } else if long.is_some() && order[0] == Part::Year {
            order = vec![Part::Day, Part::Month];
        }
        if year.is_some() || numbers.len() < order.len() {
            order.retain(|&part| part != Part::Year);
        }
        // only a day, which takes no year without a month
        if numbers.len() < order.len() && year.is_none() {
            order.retain(|&part| part != Part::Month);
        }
        if numbers.len() != order.len() {
            return None;
        }

        let mut day = 0;
        for (part, number) in order.into_iter().zip(numbers) {
            match part {
                Part::Year => year = Some(number),
                Part::Month => month = Some(number.parse().ok()?),
                Part::Day => day = number.parse::<u32>().ok()?,
            }
        }
        if long != Some(0)
            && let Some(other) = month.filter(|&month| month > 12)
        {
            // the other way around than here, which only some days show
            (month, day) = (Some(day), other);
        }
        let year = match year {
            None => near.year,
            Some(year) if year.len() > 2 => year.parse().ok()?,
            // the one of the hundred years around today
            Some(year) => {
                let first = today.year - 50;
                first + (year.parse::<i32>().ok()? - first).rem_euclid(100)
            }
        };
        let month = month.unwrap_or(near.month.into());
        Date::new(year, month.try_into().ok()?, day.try_into().ok()?)
    }

    /// The order dates are written in, found by writing one.
    fn order(format: &dyn Fn(Date) -> String, months: &[String; 12]) -> [Part; 3] {
        let sample = Date {
            year: 2033,
            month: 11,
            day: 22,
        };
        let mut order = Vec::new();
        for word in words(&format(sample)) {
            let part = match word.as_str() {
                "2033" | "33" => Part::Year,
                "11" => Part::Month,
                "22" => Part::Day,
                word if month_of(word, months) == Some(11) => Part::Month,
                _ => continue,
            };
            if !order.contains(&part) {
                order.push(part);
            }
        }
        if order.len() == 2 && !order.contains(&Part::Year) {
            order.push(Part::Year);
        }
        order
            .try_into()
            .unwrap_or([Part::Year, Part::Month, Part::Day])
    }

    /// Days since the start of 1970. Years are counted from March, so the leap day is the last.
    fn to_days(self) -> i64 {
        let (month, day) = (i64::from(self.month), i64::from(self.day));
        let year = i64::from(self.year) - i64::from(month <= 2);
        let era = year.div_euclid(400);
        let year = year.rem_euclid(400);
        let day_of_year = (153 * ((month + 9) % 12) + 2) / 5 + day - 1;
        era * 146_097 + year * 365 + year / 4 - year / 100 + day_of_year - 719_468
    }

    /// The other way around, kept inside the years there are.
    fn from_days(days: i64) -> Self {
        let days = days.clamp(Self::FIRST.to_days(), Self::LAST.to_days()) + 719_468;
        let era = days.div_euclid(146_097);
        let day = days.rem_euclid(146_097);
        let year = (day - day / 1_460 + day / 36_524 - day / 146_096) / 365;
        let day = day - (365 * year + year / 4 - year / 100);
        let month = (5 * day + 2) / 153;
        let day = day - (153 * month + 2) / 5 + 1;
        let month = if month < 10 { month + 3 } else { month - 9 };
        Self {
            year: (era * 400 + year + i64::from(month <= 2)) as i32,
            month: month as u8,
            day: day as u8,
        }
    }
}

impl fmt::Display for Date {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{:04}-{:02}-{:02}", self.year, self.month, self.day)
    }
}

fn days_in(year: i32, month: u8) -> u8 {
    let leap = year % 4 == 0 && (year % 100 != 0 || year % 400 == 0);
    match month {
        2 if leap => 29,
        2 => 28,
        4 | 6 | 9 | 11 => 30,
        _ => 31,
    }
}

#[derive(Clone, Copy, PartialEq)]
enum Part {
    Year,
    Month,
    Day,
}

/// The number of the month that a word is the name of, or the start of only one.
fn month_of(word: &str, months: &[String; 12]) -> Option<u32> {
    let word = word.to_lowercase();
    let names = || months.iter().map(|name| name.to_lowercase());
    if let Some(i) = names().position(|name| name == word) {
        return Some(i as u32 + 1);
    }
    let mut found = names()
        .enumerate()
        .filter(|(_, name)| word.chars().count() >= 3 && name.starts_with(&word));
    match (found.next(), found.next()) {
        (Some((i, _)), None) => Some(i as u32 + 1),
        _ => None,
    }
}

/// The runs of digits and of letters in a text.
fn words(text: &str) -> Vec<String> {
    let mut words: Vec<String> = Vec::new();
    let mut before = ' ';
    for c in text.chars() {
        if c.is_alphanumeric() {
            match words.last_mut() {
                Some(word)
                    if before.is_alphanumeric()
                        && before.is_ascii_digit() == c.is_ascii_digit() =>
                {
                    word.push(c)
                }
                _ => words.push(c.to_string()),
            }
        }
        before = c;
    }
    words
}

/// What the calendar shows, from close to far.
#[derive(Clone, Copy, PartialEq)]
enum View {
    Days,
    Months,
    Years,
}

struct Open {
    popover: PopoverHandle,
    title: TextHandle,
    /// What holds the days, and the months or years.
    grids: [FrameHandle; 2],
    /// The frame and the text of every month or year.
    tiles: Vec<(FrameHandle, TextHandle)>,
    /// The buttons at the bottom.
    today: FrameHandle,
    clear: FrameHandle,
    /// The frame and the text of every day.
    cells: Vec<(FrameHandle, TextHandle)>,
    /// What had the focus.
    before: Option<NodeId>,
}

struct State {
    motion: Motion,
    value: Option<Date>,
    /// The day the arrow keys move. Its month is the one that shows.
    cursor: Date,
    view: View,
    today: Date,
    min: Date,
    max: Date,
    placeholder: String,
    months: [String; 12],
    weekdays: [String; 7],
    /// On the buttons at the bottom.
    today_text: String,
    clear_text: String,
    clearable: bool,
    sunday_first: bool,
    /// How far the wheel has turned since the last month.
    wheel: f32,
    format: Box<dyn Fn(Date) -> String>,
    style: DatePickerStyle,
    backdrop: Option<Backdrop>,
    open: Option<Open>,
}

impl State {
    /// The day in a cell. Those before and after the month are days of the ones next to it.
    fn day(&self, cell: usize) -> Date {
        let first = Date {
            day: 1,
            ..self.cursor
        };
        let before = (first.weekday() + u8::from(self.sunday_first)) % 7;
        first.add_days(cell as i64 - i64::from(before))
    }

    fn allows(&self, date: Date) -> bool {
        (self.min..=self.max).contains(&date)
    }

    fn show(&self, date: Option<Date>) -> String {
        date.map_or_else(String::new, |date| (self.format)(date))
    }

    /// The first day of a month or year in the grid of them.
    fn tile(&self, i: usize) -> Date {
        let (year, i) = (self.cursor.year, i as i32);
        let (year, month) = match self.view {
            View::Years => (year - year % TILES as i32 + i, 1),
            _ => (year, i as u8 + 1),
        };
        let day = 1;
        Date { year, month, day }
    }

    /// Whether a date is in the same month or year, by what the grid has.
    fn in_tile(&self, tile: Date, date: Date) -> bool {
        tile.year == date.year && (self.view == View::Years || tile.month == date.month)
    }

    /// Whether some day of a month or year can be picked.
    fn allows_tile(&self, tile: Date) -> bool {
        let months = if self.view == View::Years { 12 } else { 1 };
        let last = Date {
            month: tile.month + months - 1,
            day: 31,
            ..tile
        };
        tile.year <= 9999 && tile <= self.max && last >= self.min
    }

    fn tile_color(&self, tile: Date) -> Color {
        if self.value.is_some_and(|date| self.in_tile(tile, date)) {
            self.style.selected
        } else if self.in_tile(tile, self.cursor) {
            self.style.hover
        } else {
            Color::TRANSPARENT
        }
    }

    /// How many months an arrow of the header goes.
    fn page(&self) -> i32 {
        match self.view {
            View::Days => 1,
            View::Months => 12,
            View::Years => 12 * TILES as i32,
        }
    }

    /// What was typed, with what is left out taken from the date it has.
    fn parse(&self, text: &str) -> Option<Date> {
        let near = self.value.unwrap_or(self.today);
        Date::from_typed(text, &self.format, &self.months, near, self.today)
    }

    fn color(&self, date: Date) -> Color {
        if self.value == Some(date) {
            self.style.selected
        } else if self.cursor == date {
            self.style.hover
        } else {
            Color::TRANSPARENT
        }
    }

    fn text_color(&self, date: Date) -> Color {
        if !self.allows(date) {
            self.style.disabled
        } else if self.value == Some(date) {
            self.style.selected_text
        } else if date.month != self.cursor.month {
            self.style.faded
        } else {
            self.style.text
        }
    }
}

/// Reads and changes a built `DatePicker`.
#[derive(Clone)]
pub struct DatePickerHandle {
    pub root: FrameHandle,
    pub(super) input: TextInputHandle,
    /// The button in the field, and the arrow in it.
    button: FrameHandle,
    arrow: FrameHandle,
    state: Rc<RefCell<State>>,
    on_change: Callback<Option<Date>>,
}

handle_methods!(DatePickerHandle);

impl DatePickerHandle {
    /// Puts the caret in the field, to type a date.
    pub fn focus(&self, ui: &mut Ui) -> Result<(), UiError> {
        self.input.focus(ui)
    }

    pub fn value(&self) -> Option<Date> {
        self.state.borrow().value
    }

    /// Does not call `on_change`, and is not held to the range.
    pub fn set_value(&self, ui: &mut Ui, value: Option<Date>) {
        self.state.borrow_mut().value = value;
        let text = self.state.borrow().show(value);
        self.input.set_text(ui, &text);
        self.paint(ui);
    }

    /// The first and the last day that can be picked.
    pub fn set_range(&self, ui: &mut Ui, first: Date, last: Date) {
        {
            let mut state = self.state.borrow_mut();
            (state.min, state.max) = (first, last);
        }
        self.paint(ui);
    }

    pub fn set_on_change<F: FnMut(&mut Ui, Option<Date>) + 'static>(&self, mut f: F) {
        self.on_change.set(move |ui, &date| f(ui, date));
    }

    /// What it shows while no date is picked.
    pub fn set_placeholder(&self, ui: &mut Ui, placeholder: &str) {
        self.input.set_placeholder(ui, placeholder);
    }

    /// Restyles the field and the calendar, which is closed if it is open.
    pub fn set_style(&self, ui: &mut Ui, style: impl Into<DatePickerStyle>) {
        self.close(ui);
        let style = style.into();
        self.state.borrow_mut().style = style;
        self.input.set_style(ui, style.field);
        self.place_button(ui);
    }

    pub fn set_width(&self, ui: &mut Ui, width: f32) {
        self.input.set_width(ui, width);
        self.place_button(ui);
    }

    fn place_button(&self, ui: &mut Ui) {
        let style = self.state.borrow().style;
        let arrow = style.arrow_size;
        let size = Vec2::new(arrow.x() + 18.0, (style.field.height - 8.0).max(0.0));
        self.input.set_trailing(ui, size.x());
        let at = Vec2::new(self.input.width() - size.x() - 4.0, 4.0);
        set_part(ui, self.button, at, size, Color::TRANSPARENT);
        if let Some(mut frame) = self.button.get_mut(ui) {
            frame.style.radius = style.field.radius.saturating_sub(2).into();
        }
        set_part(ui, self.arrow, (size - arrow) * 0.5, arrow, style.arrow);
    }

    pub fn is_open(&self) -> bool {
        self.state.borrow().open.is_some()
    }

    /// Shows the calendar, which has the focus then. See `DatePicker` for its keys.
    pub fn open(&self, ui: &mut Ui) {
        if self.is_open() {
            return;
        }
        self.commit(ui);
        let before = ui.focused();
        {
            let mut state = self.state.borrow_mut();
            (state.view, state.wheel) = (View::Days, 0.0);
            state.cursor = state.value.unwrap_or(state.today);
        }
        let open = self.build_calendar(ui, before);
        let (popover, card) = (open.popover.clone(), open.popover.card);
        self.state.borrow_mut().open = Some(open);
        self.paint(ui);
        popover.open_below(ui, self.root);
        let _ = card.focus(ui);
    }

    pub fn close(&self, ui: &mut Ui) {
        let open = self.state.borrow_mut().open.take();
        if let Some(open) = open {
            open.popover.remove(ui);
            if let Some(id) = open.before.filter(|&id| ui.is_shown(id)) {
                let _ = ui.focus(id);
            }
        }
    }

    /// The user gave it a value.
    fn change(&self, ui: &mut Ui, value: Option<Date>) {
        let changed = self.value() != value;
        self.set_value(ui, value);
        if changed {
            self.on_change.call(ui, &value);
        }
    }

    /// Typing is over: what was typed is taken if it is a date in the range, and the last one is
    /// put back if not.
    pub(super) fn commit(&self, ui: &mut Ui) {
        let typed = self.input.text();
        let state = self.state.borrow();
        // a format can leave out some of the date, so the text is not read back
        if typed == state.show(state.value) {
            return;
        }
        let value = if typed.trim().is_empty() && state.clearable {
            None
        } else {
            let date = state.parse(&typed).filter(|&date| state.allows(date));
            date.or(state.value)
        };
        drop(state);
        self.change(ui, value);
    }

    /// Writes what it shows into the open calendar.
    fn paint(&self, ui: &mut Ui) {
        let state = self.state.borrow();
        let Some(open) = &state.open else {
            return;
        };
        let (month, year) = (
            &state.months[usize::from(state.cursor.month) - 1],
            state.cursor.year,
        );
        let title = match state.view {
            View::Days => format!("{month} {year}"),
            View::Months => year.to_string(),
            View::Years => {
                let first = state.tile(0).year;
                format!("{first} – {}", (first + TILES as i32 - 1).min(9999))
            }
        };
        if let Some(mut element) = open.title.get_mut(ui) {
            element.text = title.to_string().into();
        }
        let days = state.view == View::Days;
        for (id, visible) in [
            (open.grids[0], days),
            (open.grids[1], !days),
            (open.today, state.allows(state.today)),
            (open.clear, state.clearable && state.value.is_some()),
        ] {
            if let Some(mut element) = id.get_mut(ui) {
                element.visible = visible;
            }
        }
        if !days {
            for (i, &(cell, label)) in open.tiles.iter().enumerate() {
                let tile = state.tile(i);
                let allowed = state.allows_tile(tile);
                if let Some(mut frame) = cell.get_mut(ui) {
                    frame.style.color = state.tile_color(tile);
                    frame.style.border = if state.in_tile(tile, state.today) {
                        state.style.today_width
                    } else {
                        0.0
                    };
                    frame.cursor = allowed.then_some(Cursor::Click);
                }
                if let Some(mut text) = label.get_mut(ui) {
                    text.text = match state.view {
                        View::Years if tile.year > 9999 => String::new(),
                        View::Years => tile.year.to_string(),
                        _ => state.months[i].clone(),
                    }
                    .into();
                    text.style.color = if !allowed {
                        state.style.disabled
                    } else if state.value.is_some_and(|date| state.in_tile(tile, date)) {
                        state.style.selected_text
                    } else {
                        state.style.text
                    };
                }
            }
            return;
        }
        for (i, &(cell, label)) in open.cells.iter().enumerate() {
            let date = state.day(i);
            if let Some(mut frame) = cell.get_mut(ui) {
                frame.style.color = state.color(date);
                frame.style.border = if date == state.today {
                    state.style.today_width
                } else {
                    0.0
                };
                frame.cursor = state.allows(date).then_some(Cursor::Click);
            }
            if let Some(mut text) = label.get_mut(ui) {
                text.text = date.day.to_string().into();
                text.style.color = state.text_color(date);
            }
        }
    }

    fn move_to(&self, ui: &mut Ui, date: Date) {
        self.state.borrow_mut().cursor = date;
        self.paint(ui);
    }

    fn set_view(&self, ui: &mut Ui, view: View) {
        self.state.borrow_mut().view = view;
        self.paint(ui);
    }

    /// Goes to the next month, or year, or years.
    fn turn(&self, ui: &mut Ui, forward: bool) {
        let state = self.state.borrow();
        let page = if forward { state.page() } else { -state.page() };
        let to = state.cursor.add_months(page);
        drop(state);
        self.move_to(ui, to);
    }

    fn wheel(&self, ui: &mut Ui, dy: f32) {
        let mut state = self.state.borrow_mut();
        // back the other way starts over
        state.wheel = if state.wheel * dy < 0.0 {
            dy
        } else {
            state.wheel + dy
        };
        let turned = state.wheel.abs() >= TURN;
        if turned {
            state.wheel = 0.0;
        }
        drop(state);
        if turned {
            self.turn(ui, dy > 0.0);
        }
    }

    /// Picks the day, or goes into the month or year.
    fn enter(&self, ui: &mut Ui) {
        let state = self.state.borrow();
        let (view, at) = (state.view, state.cursor);
        drop(state);
        match view {
            View::Days => self.pick(ui, at),
            View::Months => self.set_view(ui, View::Days),
            View::Years => self.set_view(ui, View::Months),
        }
    }

    fn key(&self, ui: &mut Ui, event: &KeyEvent) {
        if confirms(event) {
            self.enter(ui);
        }
        if event.state != ElementState::Pressed {
            return;
        }
        let state = self.state.borrow();
        let (at, page) = (state.cursor, state.page());
        let page = if ui.shift() { 12 * page } else { page };
        // days, months or years
        let by = |across: i32, count: i32| match state.view {
            View::Days => at.add_days((across * count).into()),
            View::Months => at.add_months(count.signum() * if across == 1 { 1 } else { 3 }),
            View::Years => at.add_months(count.signum() * if across == 1 { 12 } else { 36 }),
        };
        let column = (i64::from(at.weekday()) + i64::from(state.sunday_first)) % 7;
        let to = match &event.logical_key {
            Key::Named(NamedKey::ArrowLeft) => by(1, -1),
            Key::Named(NamedKey::ArrowRight) => by(1, 1),
            Key::Named(NamedKey::ArrowUp) => by(7, -1),
            Key::Named(NamedKey::ArrowDown) => by(7, 1),
            Key::Named(NamedKey::PageUp) => at.add_months(-page),
            Key::Named(NamedKey::PageDown) => at.add_months(page),
            Key::Named(NamedKey::Home) => at.add_days(-column),
            Key::Named(NamedKey::End) => at.add_days(6 - column),
            Key::Named(NamedKey::Delete | NamedKey::Backspace) if state.clearable => {
                drop(state);
                self.finish(ui, None);
                return;
            }
            _ => return,
        };
        drop(state);
        self.move_to(ui, to);
    }

    fn pick(&self, ui: &mut Ui, date: Date) {
        if self.state.borrow().allows(date) {
            self.finish(ui, Some(date));
        }
    }

    fn finish(&self, ui: &mut Ui, value: Option<Date>) {
        self.close(ui);
        self.change(ui, value);
    }

    /// A cell of a grid, with its text. `date` is what it stands for, if it can be picked, and its
    /// color at rest.
    fn cell(
        &self,
        ui: &mut Ui,
        (at, size): (Vec2, Vec2),
        style: &DatePickerStyle,
        date: impl Fn(&State) -> (Option<Date>, Color) + Copy + 'static,
        click: impl Fn(&Self, &mut Ui, Date) + 'static,
    ) -> (FrameHandle, TextHandle) {
        let mut cell = self.button(size, style).at(at).border(0.0, style.today);
        let state = self.state.clone();
        cell.set_on_hover(move |_, (mut s, _)| {
            let state = state.borrow();
            let (date, rest) = date(&state);
            if date.is_some() && rest != state.style.selected {
                s.color = state.style.hover;
            }
        });
        let state = self.state.clone();
        cell.set_on_leave(move |_, (mut s, _)| s.color = date(&state.borrow()).1);
        let inner = self.clone();
        cell.set_on_click(move |ui, _| {
            inner.refocus(ui);
            let date = date(&inner.state.borrow()).0;
            if let Some(date) = date {
                click(&inner, ui, date);
            }
        });
        let cell = ui.frame(cell);
        // the calendar takes the keys, not its days
        let _ = cell.set_tab_stop(ui, false);
        let mut label = None;
        cell.add(ui, |ui| {
            label = Some(centered("", size, style.font_size - 1.0, style.text, style).build(ui));
        });
        (cell, label.expect("child_of runs its closure"))
    }

    /// The calendar without its days, which `paint` fills in.
    fn build_calendar(&self, ui: &mut Ui, before: Option<NodeId>) -> Open {
        let state = self.state.borrow();
        let style = state.style;
        let (day, inset, grid) = (style.cell, style.padding, style.grid());
        let header = day.y();
        // three in a row, and four of the rows
        let tile_size = Vec2::new(grid.x() / 3.0, grid.y() / 4.0);
        let footer_size = Vec2::new(tile_size.x(), day.y());
        let width = grid.x() + 2.0 * inset;
        let height = header + grid.y() + 8.0 + footer_size.y() + 2.0 * inset;
        let mut popover = Popover::new(Size::Px(width), Size::Px(height)).style(PopoverStyle {
            background: style.calendar,
            border_color: style.border_color,
            border_width: style.border_width,
            radius: style.radius,
            shadow: style.shadow,
        });
        popover = popover.motion(state.motion);
        if let Some(backdrop) = state.backdrop {
            popover = popover.backdrop(backdrop);
        }
        let inner = self.clone();
        let popover = popover.on_close(move |ui| inner.close(ui));

        let small = style.small_font_size;
        let (mut title, mut grids, mut footer) = (None, [None; 2], [None; 2]);
        let (mut cells, mut tiles) = (Vec::with_capacity(CELLS), Vec::with_capacity(TILES));
        let popover = popover.build(ui, |ui| {
            let across = Vec2::new(width - 2.0 * (inset + header), header);
            let place = Frame::new(Size::Px(width), Size::Px(header), Color::TRANSPARENT);
            let place = ui.frame(place.at((0.0, inset)));
            place.add(ui, |ui| {
                let mut button = self.button(across, &style).at((inset + header, 0.0));
                let inner = self.clone();
                button.set_on_click(move |ui, _| {
                    let view = match inner.state.borrow().view {
                        View::Days => View::Months,
                        View::Months => View::Years,
                        // around to where it started
                        View::Years => View::Days,
                    };
                    inner.set_view(ui, view);
                    inner.refocus(ui);
                });
                let button = ui.frame(button);
                button.add(ui, |ui| {
                    title =
                        Some(centered("", across, style.font_size, style.text, &style).build(ui));
                });
                for (forward, direction, x) in [
                    (false, Direction::Left, inset),
                    (true, Direction::Right, width - inset - header),
                ] {
                    let mut button = self.button(Vec2::splat(header), &style).at((x, 0.0));
                    let inner = self.clone();
                    button.set_on_click(move |ui, _| {
                        inner.turn(ui, forward);
                        inner.refocus(ui);
                    });
                    let button = ui.frame(button);
                    button.add(ui, |ui| {
                        let (w, h) = (6.0, 10.0);
                        let arrow = Frame::new(Size::Px(w), Size::Px(h), style.text);
                        let at = ((header - w) / 2.0, (header - h) / 2.0);
                        ui.frame(arrow.triangle(direction).at(at));
                    });
                }
            });

            for id in &mut grids {
                let place = Frame::new(Size::Px(grid.x()), Size::Px(grid.y()), Color::TRANSPARENT);
                *id = Some(ui.frame(place.at((inset, inset + header))));
            }
            let [days, choices] = grids.map(|id| id.expect("just built"));
            days.add(ui, |ui| {
                for i in 0..7 {
                    let name = &state.weekdays[(i + if state.sunday_first { 6 } else { 0 }) % 7];
                    let size = Vec2::new(day.x(), style.weekdays());
                    let place =
                        Frame::new(Size::Px(size.x()), Size::Px(size.y()), Color::TRANSPARENT);
                    let place = ui.frame(place.at((i as f32 * day.x(), 0.0)));
                    place.add(ui, |ui| {
                        centered(name, size, small, style.faded, &style).build(ui);
                    });
                }
                for i in 0..CELLS {
                    let (x, y) = ((i % 7) as f32 * day.x(), (i / 7) as f32 * day.y());
                    let date = move |state: &State| {
                        let date = state.day(i);
                        (state.allows(date).then_some(date), state.color(date))
                    };
                    let place = (Vec2::new(x, style.weekdays() + y), day);
                    cells.push(self.cell(ui, place, &style, date, Self::pick));
                }
            });
            choices.add(ui, |ui| {
                for i in 0..TILES {
                    let at = Vec2::new(
                        (i % 3) as f32 * tile_size.x(),
                        (i / 3) as f32 * tile_size.y(),
                    );
                    let tile = move |state: &State| {
                        let tile = state.tile(i);
                        let allowed = state.allows_tile(tile).then_some(tile);
                        (allowed, state.tile_color(tile))
                    };
                    tiles.push(
                        self.cell(ui, (at, tile_size), &style, tile, |inner, ui, tile| {
                            let mut state = inner.state.borrow_mut();
                            let at = state.cursor;
                            let month = match state.view {
                                View::Years => at.month,
                                _ => tile.month,
                            };
                            let months =
                                (tile.year - at.year) * 12 + i32::from(month) - i32::from(at.month);
                            state.cursor = at.add_months(months);
                            drop(state);
                            inner.enter(ui);
                        }),
                    );
                }
            });

            let y = height - inset - footer_size.y();
            let right = width - inset - footer_size.x();
            for (i, (text, x)) in [(&state.today_text, inset), (&state.clear_text, right)]
                .into_iter()
                .enumerate()
            {
                let mut button = self.button(footer_size, &style).at((x, y));
                let inner = self.clone();
                button.set_on_click(move |ui, _| {
                    let today = inner.state.borrow().today;
                    inner.finish(ui, (i == 0).then_some(today));
                });
                let button = ui.frame(button);
                footer[i] = Some(button);
                button.add(ui, |ui| {
                    centered(text, footer_size, small, style.text, &style).build(ui);
                });
            }
        });
        if let Some(mut card) = popover.card.get_mut(ui) {
            // Escape is for closing it
            card.escape = false;
            let inner = self.clone();
            card.set_on_key(move |ui, _, event| inner.key(ui, event));
            let inner = self.clone();
            card.set_on_wheel(move |ui, dy| {
                inner.wheel(ui, dy);
                true
            });
        }
        Open {
            popover,
            title: title.expect("child_of runs its closure"),
            grids: grids.map(|id| id.expect("child_of runs its closure")),
            tiles,
            today: footer[0].expect("child_of runs its closure"),
            clear: footer[1].expect("child_of runs its closure"),
            cells,
            before,
        }
    }

    /// The box of the open calendar.
    pub(super) fn calendar(&self) -> Option<FrameHandle> {
        self.state.borrow().open.as_ref().map(|o| o.popover.card)
    }

    /// A click in the calendar takes the focus from it.
    fn refocus(&self, ui: &mut Ui) {
        if let Some(card) = self.calendar() {
            let _ = card.focus(ui);
        }
    }

    fn button(&self, size: Vec2, style: &DatePickerStyle) -> Frame {
        let hover = style.hover;
        let mut button = Frame::new(Size::Px(size.x()), Size::Px(size.y()), Color::TRANSPARENT)
            .radius(style.cell_radius);
        button.cursor = Some(Cursor::Click);
        button.set_on_hover(move |_, (mut s, _)| s.color = hover);
        button.set_on_leave(|_, (mut s, _)| s.color = Color::TRANSPARENT);
        button
    }
}

/// A line of text in the middle of a box.
fn centered(text: &str, size: Vec2, font_size: f32, color: Color, style: &DatePickerStyle) -> Text {
    Text::new(text)
        .font(style.font)
        .font_size(font_size)
        .color(color)
        .line_height(LINE_HEIGHT)
        .width(Size::Px(size.x()))
        .centered(true)
        .selectable(false)
        .at((0.0, (size.y() - line_height(font_size)) / 2.0))
}

/// A field to type a date in, with a button that opens a calendar to pick one.
///
/// Dates can be typed in many ways: `2026-12-29`, `29.12.2026`, `29 dec`, `12/29`, or only `29`
/// for a day of the month it is at. Where the day and the month could be either, the order of the
/// `format` counts. Enter or leaving the field takes it, and puts the last date back if there is
/// no such day or it is out of the range.
///
/// A click on the field or its button, or the down key, opens the calendar. There the arrow keys move, Page Up and Page Down go to another
/// month, with Shift to another year, Home and End to the ends of the week, Enter or Space picks,
/// and Delete clears. The wheel turns the months, and a click on the title shows all months, then
/// the years.
///
/// ```
/// # use yoru::widgets::{Date, DatePicker};
/// # fn demo(ui: &mut yoru::Ui) {
/// let today = Date::today_utc();
/// DatePicker::new(200.0)
///     .placeholder("Due")
///     .range(today, today.add_months(12))
///     .on_change(|_, date| println!("due on {date:?}"))
///     .build(ui);
/// # }
/// ```
pub struct DatePicker {
    width: f32,
    state: State,
    placement: Placement,
    on_change: Callback<Option<Date>>,
}

impl DatePicker {
    pub fn new(width: f32) -> Self {
        let today = Date::today_utc();
        Self {
            width,
            state: State {
                motion: Motion::default(),
                value: None,
                cursor: today,
                view: View::Days,
                wheel: 0.0,
                today_text: "Today".to_string(),
                clear_text: "Clear".to_string(),
                clearable: true,
                today,
                min: Date::FIRST,
                max: Date::LAST,
                placeholder: "Select a date".to_string(),
                months: MONTH_NAMES.map(String::from),
                weekdays: DAY_NAMES.map(String::from),
                sunday_first: false,
                format: Box::new(|date| date.to_string()),
                style: DatePickerStyle::default(),
                backdrop: None,
                open: None,
            },
            placement: Placement::new(Some(Cursor::Select)),
            on_change: Callback::default(),
        }
    }

    placement_builders!();
    animated_builder!(state.motion);

    backdrop_builder!("the field and the calendar", placement.backdrop);

    pub fn value(mut self, date: Date) -> Self {
        self.state.value = Some(date);
        self
    }

    /// The first and the last day that can be picked.
    pub fn range(mut self, first: Date, last: Date) -> Self {
        (self.state.min, self.state.max) = (first, last);
        self
    }

    /// The day that is marked, and shown first without a value. `Date::today_utc` unless set, so
    /// set it if you know the user's time zone.
    pub fn today(mut self, today: Date) -> Self {
        self.state.today = today;
        self
    }

    /// What it shows while no date is picked.
    pub fn placeholder(mut self, placeholder: impl Into<String>) -> Self {
        self.state.placeholder = placeholder.into();
        self
    }

    /// How the date is written in the field, `2026-12-29` unless set. Dates are typed in the same
    /// order, and with the months of `names` if it has names in it.
    ///
    /// ```
    /// # use yoru::widgets::DatePicker;
    /// let _picker = DatePicker::new(200.0)
    ///     .format(|date| format!("{}.{}.{}", date.day(), date.month(), date.year()));
    /// ```
    pub fn format(mut self, f: impl Fn(Date) -> String + 'static) -> Self {
        self.state.format = Box::new(f);
        self
    }

    /// The names of the months, and those of the days from Monday, for another language.
    pub fn names(mut self, months: [&str; 12], weekdays: [&str; 7]) -> Self {
        self.state.months = months.map(String::from);
        self.state.weekdays = weekdays.map(String::from);
        self
    }

    /// What the buttons under the calendar say, `Today` and `Clear` unless set.
    pub fn button_texts(mut self, today: impl Into<String>, clear: impl Into<String>) -> Self {
        (self.state.today_text, self.state.clear_text) = (today.into(), clear.into());
        self
    }

    /// Whether the user can take the date away again, which they can unless told otherwise.
    pub fn clearable(mut self, clearable: bool) -> Self {
        self.state.clearable = clearable;
        self
    }

    /// Weeks start on Sunday instead of Monday.
    pub fn sunday_first(mut self, sunday: bool) -> Self {
        self.state.sunday_first = sunday;
        self
    }

    /// A `DatePickerStyle`, or a `DropdownStyle` to look like a `Dropdown`.
    pub fn style(mut self, style: impl Into<DatePickerStyle>) -> Self {
        self.state.style = style.into();
        self
    }

    /// Called when another date is picked or typed, or with `None` when it is cleared.
    pub fn on_change<F: FnMut(&mut Ui, Option<Date>) + 'static>(self, mut f: F) -> Self {
        self.on_change.set(move |ui, &date| f(ui, date));
        self
    }

    pub fn build(mut self, ui: &mut Ui) -> DatePickerHandle {
        self.state.backdrop = self.placement.backdrop;
        let input = TextInput::new(self.width)
            .placeholder(&self.state.placeholder)
            .style(self.state.style.field)
            .placed(self.placement)
            .build(ui);
        let mut parts = None;
        input.root.add(ui, |ui| {
            let mut frame = part(Color::TRANSPARENT);
            frame.cursor = Some(Cursor::Click);
            let button = ui.frame(frame);
            button.add(ui, |ui| {
                parts = Some((
                    button,
                    ui.frame(part(Color::TRANSPARENT).triangle(Direction::Down)),
                ));
            });
        });
        let (button, arrow) = parts.expect("child_of runs its closure");

        let handle = DatePickerHandle {
            root: input.root,
            input: input.without_callbacks(),
            button,
            arrow,
            state: Rc::new(RefCell::new(self.state)),
            on_change: self.on_change,
        };
        handle.place_button(ui);
        let value = handle.value();
        handle.set_value(ui, value);

        let inner = handle.clone();
        input.set_on_submit(move |ui, _| inner.commit(ui));
        let inner = handle.clone();
        input.on_focus.set(move |ui, &focused| {
            if !focused {
                inner.commit(ui);
            }
        });
        let inner = handle.clone();
        input.on_key.set(move |ui, event| {
            if event.state == ElementState::Pressed
                && event.logical_key == Key::Named(NamedKey::ArrowDown)
            {
                inner.open(ui);
            }
        });

        let inner = handle.clone();
        if let Some(mut field) = handle.root.get_mut(ui) {
            field.set_on_click(move |ui, _| inner.open(ui));
        }
        if let Some(mut frame) = button.get_mut(ui) {
            let state = handle.state.clone();
            frame.set_on_hover(move |_, (mut s, _)| s.color = state.borrow().style.arrow_hover);
            frame.set_on_leave(|_, (mut s, _)| s.color = Color::TRANSPARENT);
            let inner = handle.clone();
            frame.set_on_click(move |ui, _| inner.open(ui));
        }
        handle
    }
}
