use crate::colors;
use crate::common::time;
use crate::common::{Callback, Place};
use std::{
    cell::{Cell, OnceCell, RefCell},
    rc::Rc,
    time::Duration,
};
use yoru::__private::Motion;
use yoru::widgets::Widget;
use yoru_core::UiError;

use yoru::widgets::{Date, TextInput, TextInputHandle};
use yoru_core::{
    FrameHandle, NodeId, TaskId, TextHandle, Ui,
    input::{ElementState, Key, KeyEvent, NamedKey},
    raw_elements::{frame::Frame, text::RawText},
    utils::{Color, Cursor, Direction, Ease, Size, TextAlign, Vec2},
};

use crate::{
    GlassButton, GlassButtonHandle, GlassPopover, GlassPopoverHandle, GlassStyle,
    wrapped::{field, field_glass, restyle_field, unhook},
};

const FIELD: f32 = 40.0;
const CELL: f32 = 32.0;
const PAD: f32 = 12.0;
const WEEKDAYS: f32 = 22.0;
const GRID: f32 = 7.0 * CELL;
/// The days with their names, or the months or years in their place.
const BODY: f32 = WEEKDAYS + 6.0 * CELL;
const BODY_Y: f32 = PAD + CELL + 4.0;
const BUTTON: f32 = 30.0;
const FOOTER_Y: f32 = BODY_Y + BODY + 8.0;
const WIDTH: f32 = GRID + 2.0 * PAD;
const HEIGHT: f32 = FOOTER_Y + BUTTON + PAD;
/// Months or years on one page of them.
const TILES: usize = 12;
/// How far the wheel turns for one page.
const TURN: f32 = 40.0;
const SLIDE: Duration = Duration::from_millis(240);
const FADE: Duration = Duration::from_millis(140);
const KIND: Widget = Widget::DatePicker;
const MONTHS: [&str; 12] = [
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
const DAYS: [&str; 7] = ["Mo", "Tu", "We", "Th", "Fr", "Sa", "Su"];

/// The first of the 42 days shown for the month of `date`: the last start of a week up to the 1st.
pub(crate) fn first_shown(date: Date, sunday_first: bool) -> Date {
    let first = date.add_days(1 - i64::from(date.day()));
    let before = (first.weekday() + u8::from(sunday_first)) % 7;
    first.add_days(-i64::from(before))
}

fn centered(text: &str, width: f32, height: f32, size: f32, color: Color) -> RawText {
    let line = size * 1.6;
    let mut text = RawText::new(text.into(), Size::Px(width), Size::Px(line), size, color)
        .at(Vec2::new(0.0, (height - line) / 2.0));
    text.style.line_height = 1.6;
    text.align = TextAlign::Center;
    text
}

fn area(width: f32, height: f32) -> Frame {
    Frame::new(Size::Px(width), Size::Px(height), Color::TRANSPARENT)
}

/// What the calendar shows, from close to far.
#[derive(Clone, Copy, PartialEq, Debug)]
pub(crate) enum View {
    Days,
    Months,
    Years,
}

struct State {
    /// The look of the calendar.
    glass: Option<GlassStyle>,
    value: Option<Date>,
    /// The day the arrow keys move. Its month is the one that shows.
    cursor: Date,
    view: View,
    today: Date,
    range: Option<(Date, Date)>,
    months: [String; 12],
    weekdays: [String; 7],
    clearable: bool,
    sunday_first: bool,
    /// How far the wheel has turned since the last page.
    wheel: f32,
    format: Box<dyn Fn(Date) -> String>,
}

impl State {
    fn text(&self) -> Color {
        self.glass
            .and_then(|glass| glass.text)
            .unwrap_or_else(|| colors::text(KIND))
    }

    fn faint(&self) -> Color {
        self.glass
            .and_then(|glass| glass.faint)
            .unwrap_or_else(|| colors::faint(KIND, 140))
    }

    fn accent(&self) -> Color {
        self.glass
            .and_then(|glass| glass.accent)
            .unwrap_or_else(|| colors::accent(KIND))
    }

    fn on_accent(&self) -> Color {
        self.glass
            .and_then(|glass| glass.on_accent)
            .unwrap_or_else(|| colors::on_accent(KIND))
    }

    /// Of a tile under the mouse.
    fn hover(&self) -> Color {
        self.glass
            .and_then(|glass| glass.highlight)
            .map_or_else(|| colors::highlight(KIND, 45), |c| c.alpha(45))
    }

    /// The color of `hover` unseen, so that fading from it does not pass through gray.
    fn clear(&self) -> Color {
        self.hover().alpha(0)
    }

    fn allows(&self, date: Date) -> bool {
        self.range
            .is_none_or(|(first, last)| (first..=last).contains(&date))
    }

    fn show(&self, date: Option<Date>) -> String {
        date.map_or_else(String::new, |date| (self.format)(date))
    }

    fn day(&self, cell: usize) -> Date {
        first_shown(self.cursor, self.sunday_first).add_days(cell as i64)
    }

    /// The month or year in a tile, as months from the one the cursor is in.
    fn tile(&self, i: usize) -> i32 {
        let (i, month) = (i as i32, i32::from(self.cursor.month()) - 1);
        match self.view {
            View::Years => (i - self.cursor.year().rem_euclid(TILES as i32)) * 12,
            _ => i - month,
        }
    }

    /// Whether some day of the month or year around `date` can be picked.
    fn allows_around(&self, date: Date) -> bool {
        let Some((first, last)) = self.range else {
            return true;
        };
        let key = |date: Date| match self.view {
            View::Years => (date.year(), 0),
            _ => (date.year(), date.month()),
        };
        (key(first)..=key(last)).contains(&key(date))
    }

    /// Whether two dates are in the same tile.
    fn same_tile(&self, a: Date, b: Date) -> bool {
        a.year() == b.year() && (self.view == View::Years || a.month() == b.month())
    }

    /// The color of a day or a tile without the mouse over it.
    fn rest(&self, i: usize) -> Color {
        let (date, picked) = if self.view == View::Days {
            let date = self.day(i);
            (date, self.value == Some(date))
        } else {
            let date = self.cursor.add_months(self.tile(i));
            (date, self.value.is_some_and(|v| self.same_tile(v, date)))
        };
        let at_cursor = if self.view == View::Days {
            date == self.cursor
        } else {
            self.same_tile(date, self.cursor)
        };
        if picked {
            self.accent()
        } else if at_cursor {
            self.hover()
        } else {
            self.clear()
        }
    }

    fn can_click(&self, i: usize) -> bool {
        match self.view {
            View::Days => self.allows(self.day(i)),
            _ => self.allows_around(self.cursor.add_months(self.tile(i))),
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

    fn title(&self) -> String {
        let (month, year) = (
            &self.months[usize::from(self.cursor.month()) - 1],
            self.cursor.year(),
        );
        match self.view {
            View::Days => format!("{month} {year}"),
            View::Months => year.to_string(),
            View::Years => {
                let first = year - year.rem_euclid(TILES as i32);
                format!("{first} – {}", first + TILES as i32 - 1)
            }
        }
    }
}

/// A day, month or year in the calendar.
#[derive(Clone)]
struct Tile {
    motion: Motion,
    frame: FrameHandle,
    label: TextHandle,
    fade: Rc<Cell<Option<TaskId>>>,
}

impl Tile {
    fn set(&self, ui: &mut Ui, color: Color) {
        if let Some(task) = self.fade.take() {
            let _ = ui.cancel(task);
        }
        if let Some(mut frame) = self.frame.get_mut(ui) {
            frame.style.color = color;
        }
    }

    fn fade_to(&self, ui: &mut Ui, to: Color) {
        if let Some(task) = self.fade.take() {
            let _ = ui.cancel(task);
        }
        let Some(from) = self.frame.get_mut(ui).map(|frame| frame.style.color) else {
            return;
        };
        let surface = self.frame;
        let task = self
            .frame
            .animate(ui, time(self.motion, FADE), Ease::Out, move |ui, _, t| {
                let color = ui.mix(from, to, t);
                if let Some(mut frame) = surface.get_mut(ui) {
                    frame.style.color = color;
                }
            });
        self.fade.set(Some(task));
    }
}

/// The nodes of the calendar in the popover.
#[derive(Clone)]
struct Calendar {
    motion: Motion,
    title: GlassButtonHandle,
    /// What holds the days with their names, and the months or years.
    grids: [FrameHandle; 2],
    /// The days alone, which slide under their names.
    days: FrameHandle,
    cells: Rc<[Tile]>,
    tiles: Rc<[Tile]>,
    today: GlassButtonHandle,
    clear: GlassButtonHandle,
    arrows: Rc<[GlassButtonHandle]>,
    /// The names of the days.
    names: Rc<[TextHandle]>,
    slide: Rc<Cell<Option<TaskId>>>,
}

/// Reads and changes a built `GlassDatePicker`.
#[derive(Clone)]
pub struct GlassDatePickerHandle {
    /// The frame of the whole widget.
    pub root: FrameHandle,
    pub(crate) input: TextInputHandle,
    arrow: FrameHandle,
    popover: GlassPopoverHandle,
    calendar: Calendar,
    state: Rc<RefCell<State>>,
    /// What had the focus before the calendar.
    before: Rc<Cell<Option<NodeId>>>,
    on_change: Callback<Option<Date>>,
}

impl GlassDatePickerHandle {
    /// Puts the caret in the field, to type a date.
    pub fn focus(&self, ui: &mut Ui) -> Result<(), UiError> {
        self.input.focus(ui)
    }

    /// The chosen date, or `None` while there is none.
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
        self.state.borrow_mut().range = Some((first, last));
        self.paint(ui);
    }

    /// Replaces what `on_change` runs. It is given `None` when the date is cleared.
    pub fn set_on_change(&self, f: impl FnMut(&mut Ui, Option<Date>) + 'static) {
        self.on_change.set(f);
    }

    /// The look of the field.
    pub fn set_style(&self, ui: &mut Ui, style: GlassStyle) {
        restyle_field(ui, Widget::DatePicker, &self.input, style);
        for &mark in ui.children(self.arrow.id).to_vec().iter() {
            if let Some(mut mark) = ui.frame_mut(mark) {
                mark.style.color = style.text_or(KIND);
            }
        }
    }

    /// The look of the calendar, its buttons and what is written in it.
    pub fn set_calendar_style(&self, ui: &mut Ui, style: GlassStyle) {
        let faint = {
            let mut state = self.state.borrow_mut();
            state.glass = Some(style);
            state.faint()
        };
        self.popover.set_style(ui, style);
        let calendar = &self.calendar;
        // a pill, as the buttons are without a style
        let button = |height: f32| GlassStyle {
            radius: (height / 2.0) as u32,
            ..style
        };
        for arrow in calendar.arrows.iter() {
            arrow.set_style(ui, button(CELL));
        }
        calendar.title.set_style(ui, button(CELL));
        calendar.today.set_style(ui, button(BUTTON));
        calendar.clear.set_style(ui, button(BUTTON));
        for name in calendar.names.iter() {
            if let Some(mut name) = name.get_mut(ui) {
                name.style.color = faint;
            }
        }
        self.paint(ui);
    }

    /// Changes what the empty field says.
    pub fn set_placeholder(&self, ui: &mut Ui, placeholder: &str) {
        self.input.set_placeholder(ui, placeholder);
    }

    /// Resizes the field.
    pub fn set_width(&self, ui: &mut Ui, width: f32) {
        if let Some(mut root) = self.root.get_mut(ui) {
            root.geometry.width = Size::Px(width);
        }
        self.input.set_width(ui, width);
        if let Some(mut arrow) = self.arrow.get_mut(ui) {
            arrow.geometry.offset = Vec2::new(width - FIELD, 0.0);
        }
    }

    /// Whether the calendar is open.
    pub fn is_open(&self) -> bool {
        self.popover.is_open()
    }

    /// Shows the calendar, which has the focus then. See `GlassDatePicker` for its keys.
    pub fn open(&self, ui: &mut Ui) {
        if self.is_open() {
            return;
        }
        self.commit(ui);
        self.before.set(ui.focused());
        {
            let mut state = self.state.borrow_mut();
            (state.view, state.wheel) = (View::Days, 0.0);
            state.cursor = state.value.unwrap_or(state.today);
        }
        self.rest_grids(ui);
        self.paint(ui);
        self.popover.open_below(ui, self.root.id);
        let _ = self.popover.card.focus(ui);
    }

    /// Closes the calendar, and gives the focus back to what had it.
    pub fn close(&self, ui: &mut Ui) {
        if !self.is_open() {
            return;
        }
        self.popover.close(ui);
        if let Some(id) = self.before.take().filter(|&id| ui.is_shown(id)) {
            let _ = ui.focus(id);
        }
    }

    #[cfg(test)]
    pub(crate) fn title(&self) -> NodeId {
        self.calendar.title.root.id
    }

    #[cfg(test)]
    pub(crate) fn card(&self) -> NodeId {
        self.popover.card.id
    }

    pub(crate) fn view(&self) -> View {
        self.state.borrow().view
    }

    /// The user gave it a value.
    fn change(&self, ui: &mut Ui, value: Option<Date>) {
        let changed = self.value() != value;
        self.set_value(ui, value);
        if changed {
            self.on_change.call(ui, value);
        }
    }

    /// Typing is over: what was typed is taken if it is a date in the range, and the last one is
    /// put back if not.
    pub(crate) fn commit(&self, ui: &mut Ui) {
        let typed = self.input.text();
        let state = self.state.borrow();
        // a format can leave out some of the date, so the text is not read back
        if typed == state.show(state.value) {
            return;
        }
        let value = if typed.trim().is_empty() && state.clearable {
            None
        } else {
            let near = state.value.unwrap_or(state.today);
            let date = Date::from_typed(&typed, &state.format, &state.months, near, state.today);
            date.filter(|&date| state.allows(date)).or(state.value)
        };
        drop(state);
        self.change(ui, value);
    }

    /// Writes what it shows into the calendar.
    fn paint(&self, ui: &mut Ui) {
        let state = self.state.borrow();
        let calendar = &self.calendar;
        calendar.title.set_text(ui, &state.title());
        let days = state.view == View::Days;
        for (id, visible) in [
            (calendar.grids[0], days),
            (calendar.grids[1], !days),
            (calendar.today.root, state.allows(state.today)),
            (
                calendar.clear.root,
                state.clearable && state.value.is_some(),
            ),
        ] {
            if let Some(mut element) = id.get_mut(ui) {
                element.visible = visible;
            }
        }
        let tiles = if days {
            &calendar.cells
        } else {
            &calendar.tiles
        };
        for (i, tile) in tiles.iter().enumerate() {
            tile.set(ui, state.rest(i));
            let (date, text, faded) = if days {
                let date = state.day(i);
                let faded = date.month() != state.cursor.month();
                (date, date.day().to_string(), faded)
            } else {
                let date = state.cursor.add_months(state.tile(i));
                let text = match state.view {
                    View::Years => date.year().to_string(),
                    _ => state.months[i].clone(),
                };
                (date, text, false)
            };
            let today = if days {
                date == state.today
            } else {
                state.same_tile(date, state.today)
            };
            let allowed = state.can_click(i);
            if let Some(mut frame) = tile.frame.get_mut(ui) {
                frame.style.border = if today { 1.5 } else { 0.0 };
                frame.style.border_color = state.accent();
                frame.cursor = allowed.then_some(Cursor::Click);
            }
            if let Some(mut label) = tile.label.get_mut(ui) {
                label.text = text.into();
                let alpha = match (allowed, faded) {
                    (false, _) => 45,
                    (true, true) => 110,
                    (true, false) => 255,
                };
                let picked = state.rest(i) == state.accent();
                label.style.color = if picked {
                    state.on_accent().alpha(alpha)
                } else {
                    state.text().alpha(alpha)
                };
            }
        }
    }

    /// Stops a slide, and puts what slides back in place.
    fn rest_grids(&self, ui: &mut Ui) {
        if let Some(task) = self.calendar.slide.take() {
            let _ = ui.cancel(task);
        }
        let Calendar { grids, days, .. } = self.calendar;
        for (id, at) in [
            (grids[0], Vec2::ZERO),
            (grids[1], Vec2::ZERO),
            (days, Vec2::new(0.0, WEEKDAYS)),
        ] {
            if let Some(mut frame) = id.get_mut(ui) {
                frame.geometry.offset = at;
            }
        }
    }

    /// Lets `id` come to its place at `to` from `from` away.
    fn slide(&self, ui: &mut Ui, id: FrameHandle, to: Vec2, from: Vec2) {
        self.rest_grids(ui);
        let page = id;
        let task = id.animate(
            ui,
            time(self.calendar.motion, SLIDE),
            Ease::Out,
            move |ui, _, t| {
                if let Some(mut frame) = page.get_mut(ui) {
                    frame.geometry.offset = to + from * (1.0 - t);
                }
            },
        );
        self.calendar.slide.set(Some(task));
    }

    /// Moves the cursor, and slides to its page if that is another one.
    fn move_to(&self, ui: &mut Ui, date: Date) {
        let page = |state: &State| match state.view {
            View::Days => (state.cursor.year(), i32::from(state.cursor.month())),
            View::Months => (state.cursor.year(), 0),
            View::Years => (state.cursor.year().div_euclid(TILES as i32), 0),
        };
        let (from, to, view) = {
            let mut state = self.state.borrow_mut();
            let from = page(&state);
            state.cursor = date;
            (from, page(&state), state.view)
        };
        self.paint(ui);
        if from == to {
            return;
        }
        let from = Vec2::new(if to > from { 60.0 } else { -60.0 }, 0.0);
        match view {
            View::Days => self.slide(ui, self.calendar.days, Vec2::new(0.0, WEEKDAYS), from),
            _ => self.slide(ui, self.calendar.grids[1], Vec2::ZERO, from),
        }
    }

    /// Goes further out from below, or closer in from above.
    fn set_view(&self, ui: &mut Ui, view: View) {
        let out = {
            let mut state = self.state.borrow_mut();
            let out = view as u8 > state.view as u8;
            state.view = view;
            out
        };
        self.paint(ui);
        let grid = self.calendar.grids[usize::from(view != View::Days)];
        let from = Vec2::new(0.0, if out { 40.0 } else { -40.0 });
        self.slide(ui, grid, Vec2::ZERO, from);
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

    fn pick(&self, ui: &mut Ui, date: Date) {
        if self.state.borrow().allows(date) {
            self.close(ui);
            self.change(ui, Some(date));
        }
    }

    fn click(&self, ui: &mut Ui, i: usize) {
        let mut state = self.state.borrow_mut();
        if !state.can_click(i) {
            return;
        }
        if state.view == View::Days {
            let date = state.day(i);
            drop(state);
            self.pick(ui, date);
        } else {
            state.cursor = state.cursor.add_months(state.tile(i));
            drop(state);
            self.enter(ui);
        }
    }

    fn key(&self, ui: &mut Ui, event: &KeyEvent) {
        if event.state != ElementState::Pressed || !self.is_open() {
            return;
        }
        let key = &event.logical_key;
        if *key == Key::Named(NamedKey::Enter) || *key == Key::Character(" ".into()) {
            if !event.repeat {
                self.enter(ui);
            }
            return;
        }
        let state = self.state.borrow();
        let (at, page) = (state.cursor, state.page());
        let page = if ui.shift() { 12 * page } else { page };
        // days, months or years
        let by = |across: i32, count: i32| match state.view {
            View::Days => at.add_days((across * count).into()),
            View::Months => at.add_months(count * if across == 1 { 1 } else { 3 }),
            View::Years => at.add_months(count * if across == 1 { 12 } else { 36 }),
        };
        let column = (i64::from(at.weekday()) + i64::from(state.sunday_first)) % 7;
        let to = match key {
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
                self.close(ui);
                self.change(ui, None);
                return;
            }
            _ => return,
        };
        drop(state);
        self.move_to(ui, to);
    }

    /// A click in the calendar takes the focus from it.
    fn refocus(&self, ui: &mut Ui) {
        if self.is_open() {
            let _ = self.popover.card.focus(ui);
        }
    }
}

/// A glass field to type a date in, with a calendar to pick one from. Dates can be typed in the order
/// they are written in, such as `2026-12-29`, `29 dec` or just `29`, and are taken on Enter or when
/// the field is left.
///
/// A click on the field or the arrow, or Down in the field, opens the calendar. A click on its title shows the months and
/// then the years, the wheel turns pages, and it takes the arrow keys, Page Up and Down (a year with
/// Shift), Home, End, Enter, Delete and Escape.
///
/// ```
/// # use yoru_glass::GlassDatePicker;
/// # fn demo(ui: &mut yoru_core::Ui) {
/// GlassDatePicker::new(200.0)
///     .on_change(|_, date| println!("{date:?}"))
///     .build(ui);
/// # }
/// ```
pub struct GlassDatePicker {
    motion: Motion,
    width: f32,
    place: Place,
    style: Option<GlassStyle>,
    calendar_style: Option<GlassStyle>,
    placeholder: String,
    today_text: String,
    clear_text: String,
    state: State,
    on_change: Option<Box<dyn FnMut(&mut Ui, Option<Date>)>>,
}

impl GlassDatePicker {
    animated_builder!();

    /// An empty field `width` wide with a calendar.
    pub fn new(width: f32) -> Self {
        let today = Date::today_utc();
        Self {
            motion: Motion::default(),
            width,
            place: Place::default(),
            style: None,
            calendar_style: None,
            placeholder: "Pick a date".into(),
            today_text: "Today".into(),
            clear_text: "Clear".into(),
            state: State {
                glass: None,
                value: None,
                cursor: today,
                view: View::Days,
                today,
                range: None,
                months: MONTHS.map(String::from),
                weekdays: DAYS.map(String::from),
                clearable: true,
                sunday_first: false,
                wheel: 0.0,
                format: Box::new(|date| date.to_string()),
            },
            on_change: None,
        }
    }

    style_builder!(
        /// The look of the field. The calendar has its own, see `calendar_style`.
    );

    /// The look of the calendar.
    pub fn calendar_style(mut self, style: GlassStyle) -> Self {
        self.calendar_style = Some(style);
        self
    }

    /// The date it starts with.
    pub fn value(mut self, date: Date) -> Self {
        self.state.value = Some(date);
        self
    }

    placement_builders!();

    /// The first and the last day that can be picked.
    pub fn range(mut self, first: Date, last: Date) -> Self {
        self.state.range = Some((first, last));
        self
    }

    /// The day that is marked, and shown first without a value. `Date::today_utc` unless set.
    pub fn today(mut self, today: Date) -> Self {
        self.state.today = today;
        self
    }

    /// What it shows while no date is picked.
    pub fn placeholder(mut self, placeholder: impl Into<String>) -> Self {
        self.placeholder = placeholder.into();
        self
    }

    /// How the date is written in the field, `2026-12-29` unless set.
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
        (self.today_text, self.clear_text) = (today.into(), clear.into());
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

    /// Called when another date is picked or typed, or with `None` when it is cleared.
    pub fn on_change(mut self, f: impl FnMut(&mut Ui, Option<Date>) + 'static) -> Self {
        self.on_change = Some(Box::new(f));
        self
    }

    /// Adds the date picker to `ui`.
    pub fn build(self, ui: &mut Ui) -> GlassDatePickerHandle {
        let root = ui.frame(area(self.width, FIELD));
        crate::colors::ringed(ui, root.into());
        self.place.outer(ui, root);
        // the field is built before what its keys reach
        let opens: Rc<OnceCell<GlassDatePickerHandle>> = Rc::default();
        let (mut input, mut arrow) = (None, root);
        let glass = self
            .style
            .unwrap_or_else(|| field_glass(Widget::DatePicker));
        root.add(ui, |ui| {
            let opener = opens.clone();
            let raw = self.place.on_key.clone();
            let built = self
                .place
                .field(TextInput::new(self.width))
                .placeholder(&self.placeholder)
                .style(field(Widget::DatePicker, &glass))
                .backdrop(glass.backdrop)
                .on_key(move |ui, id, event| {
                    if let Some(f) = &raw {
                        (f.borrow_mut())(ui, id, event);
                    }
                    if event.state == ElementState::Pressed
                        && event.logical_key == Key::Named(NamedKey::ArrowDown)
                        && let Some(handle) = opener.get()
                    {
                        handle.open(ui);
                    }
                })
                .build(ui);
            input = Some(built);

            let mut hit = area(FIELD, FIELD).at(Vec2::new(self.width - FIELD, 0.0));
            hit.geometry.layer = 1;
            hit.cursor = Some(Cursor::Click);
            arrow = ui.frame(hit);
            arrow.add(ui, |ui| {
                ui.frame(
                    Frame::new(Size::Px(11.0), Size::Px(7.0), glass.text_or(KIND))
                        .triangle(Direction::Down)
                        .at(Vec2::new(12.0, (FIELD - 7.0) / 2.0)),
                );
            });
        });
        let input = input.expect("the field is built with its parent");

        let weekdays = self.state.weekdays.clone();
        let sunday_first = self.state.sunday_first;
        let (mut title, mut today, mut clear) = (None, None, None);
        let mut arrows = Vec::with_capacity(2);
        let (mut grids, mut days) = (None, None);
        let mut names = Vec::with_capacity(7);
        let (mut cells, mut tiles) = (Vec::with_capacity(42), Vec::with_capacity(TILES));
        let motion = self.motion;
        let popover = GlassPopover::new(WIDTH, HEIGHT)
            .motion(motion)
            .build(ui, |ui| {
                for (text, x) in [("‹", PAD), ("›", WIDTH - PAD - CELL)] {
                    let arrow = GlassButton::new(text, CELL, CELL).at((x, PAD));
                    arrows.push(arrow.motion(motion).build(ui));
                }
                let across = WIDTH - 2.0 * (PAD + CELL) - 8.0;
                title = Some(
                    GlassButton::new("", across, CELL)
                        .at((PAD + CELL + 4.0, PAD))
                        .motion(motion)
                        .build(ui),
                );

                let body = ui.frame(area(GRID, BODY).at(Vec2::new(PAD, BODY_Y)).clip(true));
                body.add(ui, |ui| {
                    let pages = [(); 2].map(|_| ui.frame(area(GRID, BODY)));
                    grids = Some(pages);
                    pages[0].add(ui, |ui| {
                        for i in 0..7 {
                            let name = &weekdays[(i + if sunday_first { 6 } else { 0 }) % 7];
                            let faint = colors::faint(Widget::DatePicker, 140);
                            let mut name = centered(name, CELL, WEEKDAYS, 12.0, faint);
                            name.geometry.offset += Vec2::new(i as f32 * CELL, 0.0);
                            names.push(ui.text(name));
                        }
                        let frame = ui.frame(area(GRID, 6.0 * CELL).at(Vec2::new(0.0, WEEKDAYS)));
                        days = Some(frame);
                        frame.add(ui, |ui| {
                            for i in 0..42 {
                                let at = Vec2::new((i % 7) as f32 * CELL, (i / 7) as f32 * CELL);
                                cells.push(tile(ui, at, Vec2::splat(CELL), 13.0, motion));
                            }
                        });
                    });
                    let size = Vec2::new(GRID / 3.0, BODY / 4.0);
                    pages[1].add(ui, |ui| {
                        for i in 0..TILES {
                            let at =
                                Vec2::new((i % 3) as f32 * size.x(), (i / 3) as f32 * size.y());
                            tiles.push(tile(ui, at, size, 13.0, motion));
                        }
                    });
                });

                let size = (GRID - 8.0) / 2.0;
                let [left, right] = [
                    (&self.today_text, PAD),
                    (&self.clear_text, PAD + size + 8.0),
                ]
                .map(|(text, x)| {
                    GlassButton::new(text, size, BUTTON)
                        .at((x, FOOTER_Y))
                        .motion(motion)
                        .build(ui)
                });
                (today, clear) = (Some(left), Some(right));
            });

        let built = "the popover builds what is in it at once";
        let calendar = Calendar {
            motion,
            title: title.expect(built),
            grids: grids.expect("child_of runs its closure"),
            days: days.expect("child_of runs its closure"),
            cells: cells.into(),
            tiles: tiles.into(),
            today: today.expect(built),
            clear: clear.expect(built),
            arrows: arrows.clone().into(),
            names: names.into(),
            slide: Rc::default(),
        };
        let value = self.state.value;
        let handle = GlassDatePickerHandle {
            root: root,
            input: input.clone(),
            arrow: arrow,
            popover,
            calendar,
            state: Rc::new(RefCell::new(self.state)),
            before: Rc::default(),
            on_change: Callback::new(self.on_change),
        };
        handle.set_value(ui, value);
        let _ = opens.set(handle.clone());

        let typed = handle.clone();
        input.set_on_submit(move |ui, _| typed.commit(ui));
        let left = handle.clone();
        input.set_on_focus(move |ui, focused| {
            if !focused {
                left.commit(ui);
            }
        });
        let popover = handle.popover.clone();
        unhook(ui, root.into(), input, move |ui| popover.remove(ui));
        // Escape and a click outside go through the popover, and not through `close`
        let before = handle.before.clone();
        handle.popover.set_on_close(move |ui| {
            if let Some(id) = before.take().filter(|&id| ui.is_shown(id)) {
                let _ = ui.focus(id);
            }
        });
        handle.listen(ui, &arrows);
        if let Some(style) = self.calendar_style {
            handle.set_calendar_style(ui, style);
        }
        handle
    }
}

/// An empty cell of the calendar with its text.
fn tile(ui: &mut Ui, at: Vec2, size: Vec2, font_size: f32, motion: Motion) -> Tile {
    let frame = area(size.x(), size.y())
        .radius((CELL / 2.0) as u32)
        .border(0.0, colors::accent(KIND))
        .at(at);
    let frame = ui.frame(frame);
    let mut label = None;
    frame.add(ui, |ui| {
        let color = colors::text(Widget::DatePicker);
        label = Some(ui.text(centered("", size.x(), size.y(), font_size, color)));
    });
    Tile {
        frame: frame,
        label: label.expect("child_of runs its closure"),
        fade: Rc::default(),
        motion,
    }
}

impl GlassDatePickerHandle {
    /// What the mouse and the keys do.
    fn listen(&self, ui: &mut Ui, arrows: &[GlassButtonHandle]) {
        let opener = self.clone();
        if let Some(mut field) = self.input.root.get_mut(ui) {
            field.set_on_click(move |ui, _| opener.open(ui));
        }
        let opener = self.clone();
        if let Some(mut element) = self.arrow.get_mut(ui) {
            element.set_on_click(move |ui, _| opener.open(ui));
        }
        for (arrow, forward) in arrows.iter().zip([false, true]) {
            let handle = self.clone();
            arrow.set_on_click(ui, move |ui| {
                handle.turn(ui, forward);
                handle.refocus(ui);
            });
        }
        let handle = self.clone();
        self.calendar.title.set_on_click(ui, move |ui| {
            let view = match handle.view() {
                View::Days => View::Months,
                View::Months => View::Years,
                // around to where it started
                View::Years => View::Days,
            };
            handle.set_view(ui, view);
            handle.refocus(ui);
        });
        let handle = self.clone();
        self.calendar.today.set_on_click(ui, move |ui| {
            let today = handle.state.borrow().today;
            handle.pick(ui, today);
        });
        let handle = self.clone();
        self.calendar.clear.set_on_click(ui, move |ui| {
            handle.close(ui);
            handle.change(ui, None);
        });

        for tiles in [&self.calendar.cells, &self.calendar.tiles] {
            for (i, tile) in tiles.iter().enumerate() {
                let (enter, leave, click) = (self.clone(), self.clone(), self.clone());
                let (lit, unlit) = (tile.clone(), tile.clone());
                let Some(mut frame) = tile.frame.get_mut(ui) else {
                    continue;
                };
                frame.set_on_hover(move |ui, _| {
                    let state = enter.state.borrow();
                    if state.can_click(i) && state.rest(i) != state.accent() {
                        let hover = state.hover();
                        drop(state);
                        lit.fade_to(ui, hover);
                    }
                });
                frame.set_on_leave(move |ui, _| {
                    let rest = leave.state.borrow().rest(i);
                    unlit.fade_to(ui, rest);
                });
                frame.set_on_click(move |ui, _| {
                    click.refocus(ui);
                    click.click(ui, i);
                });
                drop(frame);
                // the calendar takes the keys, not its days
                let _ = tile.frame.set_tab_stop(ui, false);
            }
        }

        let (keys, wheel) = (self.clone(), self.clone());
        if let Some(mut card) = self.popover.card.get_mut(ui) {
            card.set_on_key(move |ui, _, event| keys.key(ui, event));
            card.set_on_wheel(move |ui, dy| {
                wheel.wheel(ui, dy);
                true
            });
        }
    }
}

handle_methods!(GlassDatePickerHandle);
