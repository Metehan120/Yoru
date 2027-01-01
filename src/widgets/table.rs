use std::{
    cell::{Cell, RefCell},
    rc::Rc,
};

use crate::widgets::theme::{Widget, WidgetColor};
use crate::{
    NodeId, Ui,
    input::DragPhase,
    layout::{Align, Padding, StackLayout},
    raw_elements::frame::Frame,
    utils::{Backdrop, Color, Corners, Cursor, Direction, Font, Shape, Size, Vec2},
    widgets::{
        Text, VirtualHandle, VirtualList, VirtualListStyle,
        common::{Callback, LINE_HEIGHT, glass, line_height, step},
    },
};

/// How wide the part of a header is that resizes its column.
const GRIP: f32 = 8.0;
const MIN_WIDTH: f32 = 40.0;

/// Look of a `Table`.
#[derive(Clone, Copy)]
pub struct TableStyle {
    pub background: Color,
    pub header: Color,
    /// A header that sorts, under the pointer.
    pub header_hover: Color,
    pub header_text: Color,
    /// Shows the column it is sorted by.
    pub arrow: Color,
    /// Over every second row.
    pub stripe: Color,
    /// The row under the pointer, if rows can be selected.
    pub hover: Color,
    pub selected: Color,
    /// Between the headers, and where a column can be resized, under the pointer.
    pub divider: Color,
    pub divider_hover: Color,
    pub border_color: Color,
    pub border_width: f32,
    pub radius: u32,
    /// Of the headers. A cell has what you put in it.
    pub font_size: f32,
    pub font: Font,
    pub header_height: f32,
    pub row_height: f32,
    /// The room left and right of what is in a header or a cell.
    pub padding: f32,
    pub scroll_bar: bool,
}

impl Default for TableStyle {
    fn default() -> Self {
        Self {
            background: WidgetColor::Card.of(Widget::Table, Color::hex(0x181A20)),
            header: WidgetColor::Surface.of(Widget::Table, Color::hex(0x22242D)),
            header_hover: WidgetColor::SurfaceHover.of(Widget::Table, Color::hex(0x2E313B)),
            header_text: WidgetColor::Faint.of(Widget::Table, Color::hex(0x9A9DAA)),
            arrow: WidgetColor::Faint.of(Widget::Table, Color::hex(0x9A9DAA)),
            stripe: WidgetColor::Stripe.of(Widget::Table, Color::hex(0x1D1F26)),
            hover: WidgetColor::SurfaceHover.of(Widget::Table, Color::hex(0x282B35)),
            selected: WidgetColor::Selected.of(Widget::Table, Color::hex(0x43351F)),
            divider: WidgetColor::Border.of(Widget::Table, Color::hex(0x3A3D48)),
            divider_hover: Widget::Table.accent(),
            border_color: WidgetColor::Border.of(Widget::Table, Color::hex(0x3A3D48)),
            border_width: 1.0,
            radius: 8,
            font_size: 14.0,
            font: Font::Default,
            header_height: 36.0,
            row_height: 34.0,
            padding: 12.0,
            scroll_bar: true,
        }
    }
}

/// The column a `Table` is sorted by.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TableSort {
    pub column: usize,
    pub ascending: bool,
}

struct Column {
    width: Cell<f32>,
    /// The header without its grip, and what shows that it is sorted by.
    header: NodeId,
    /// What the title and the arrow are in.
    inside: NodeId,
    title: NodeId,
    arrow: NodeId,
    /// What it is resized with, and the line in that.
    grip: NodeId,
    line: NodeId,
}

struct State {
    style: Cell<TableStyle>,
    /// What the header and the list are in.
    inside: NodeId,
    header: NodeId,
    columns: Vec<Column>,
    count: Cell<usize>,
    /// The width of a column when its drag began.
    grabbed: Cell<f32>,
    sort: Cell<Option<TableSort>>,
    selected: Cell<Option<usize>>,
    on_sort: Callback<TableSort>,
    on_select: Callback<usize>,
}

impl State {
    fn color(&self, row: usize) -> Color {
        if self.selected.get() == Some(row) {
            self.style.get().selected
        } else if row % 2 == 1 {
            self.style.get().stripe
        } else {
            Color::TRANSPARENT
        }
    }

    fn width(&self) -> f32 {
        self.columns.iter().map(|column| column.width.get()).sum()
    }
}

/// Reads and changes a built `Table`.
#[derive(Clone)]
pub struct TableHandle {
    pub root: NodeId,
    list: VirtualHandle,
    state: Rc<State>,
}

handle_methods!(TableHandle);

impl TableHandle {
    /// Sets how many rows there are and builds the visible ones again. Release the borrow of your
    /// data first.
    pub fn set_count(&self, ui: &mut Ui, count: usize) {
        self.state.count.set(count);
        if self.selected().is_some_and(|row| row >= count) {
            self.state.selected.set(None);
        }
        self.list.set_count(ui, count);
    }

    /// Builds the visible rows again, after their data changed.
    pub fn refresh(&self, ui: &mut Ui) {
        self.list.refresh(ui);
    }

    /// Scrolls just far enough to show a row, see `VirtualHandle::scroll_to_row`.
    pub fn scroll_to_row(&self, ui: &mut Ui, row: usize) {
        self.list.scroll_to_row(ui, row);
    }

    pub fn selected(&self) -> Option<usize> {
        self.state.selected.get()
    }

    /// Selects a row, or none, without calling `on_select`.
    pub fn select(&self, ui: &mut Ui, row: Option<usize>) {
        let row = row.filter(|&row| row < self.state.count.get());
        let old = self.state.selected.replace(row);
        for (i, id) in self.list.built() {
            if (old == Some(i) || row == Some(i))
                && let Some(&id) = ui.children(id).first()
                && let Some(mut frame) = ui.frame_mut(id)
            {
                frame.style.color = self.state.color(i);
            }
        }
    }

    pub fn sort(&self) -> Option<TableSort> {
        self.state.sort.get()
    }

    /// Shows which column the rows are sorted by, without calling `on_sort`. Sorting them is up to
    /// you.
    pub fn set_sort(&self, ui: &mut Ui, sort: Option<TableSort>) {
        self.state.sort.set(sort);
        for (i, column) in self.state.columns.iter().enumerate() {
            if let Some(mut arrow) = ui.frame_mut(column.arrow) {
                let sort = sort.filter(|sort| sort.column == i);
                arrow.visible = sort.is_some();
                let up = sort.is_none_or(|sort| sort.ascending);
                let direction = if up { Direction::Up } else { Direction::Down };
                arrow.style.shape = Shape::Triangle(direction);
            }
        }
    }

    pub fn column_width(&self, column: usize) -> Option<f32> {
        Some(self.state.columns.get(column)?.width.get())
    }

    /// A column keeps at least 40.
    pub fn set_column_width(&self, ui: &mut Ui, column: usize, width: f32) {
        let Some(it) = self.state.columns.get(column) else {
            return;
        };
        let width = width.max(MIN_WIDTH);
        if it.width.replace(width) == width {
            return;
        }
        if let Some(mut frame) = ui.frame_mut(it.header) {
            frame.geometry.width = Size::Px(width - GRIP);
        }
        for (_, id) in self.list.built() {
            // the row's frame, the stack in it, and its cells
            let inner = |ui: &Ui, id, at: usize| ui.children(id).get(at).copied();
            if let Some(cell) = inner(ui, id, 0)
                .and_then(|id| inner(ui, id, 0))
                .and_then(|id| inner(ui, id, column))
                && let Some(mut cell) = ui.stack_mut(cell)
            {
                cell.geometry.width = Size::Px(width);
            }
        }
        self.list.set_wide(ui, self.state.width());
    }

    /// Restyles the table and builds its rows again. The texts in the cells are yours.
    pub fn set_style(&self, ui: &mut Ui, style: TableStyle) {
        self.state.style.set(style);
        self.apply_style(ui);
        self.refresh(ui);
    }

    fn apply_style(&self, ui: &mut Ui) {
        let style = self.state.style.get();
        if let Some(mut frame) = ui.frame_mut(self.root) {
            frame.style.color = style.background;
            frame.style.radius = style.radius.into();
            frame.style.border = style.border_width;
            frame.style.border_color = style.border_color;
        }
        if let Some(mut stack) = ui.stack_mut(self.state.inside) {
            stack.padding = style.border_width.into();
        }
        if let Some(mut frame) = ui.frame_mut(self.state.header) {
            frame.style.color = style.header;
            frame.geometry.height = Size::Px(style.header_height);
        }
        for column in &self.state.columns {
            if let Some(mut stack) = ui.stack_mut(column.inside) {
                stack.padding = Padding::symmetric(style.padding, 0.0);
            }
            if let Some(mut text) = ui.text_mut(column.title) {
                text.style.color = style.header_text;
                text.style.font_size = style.font_size;
                text.style.font = style.font;
                text.geometry.height = Size::Px(line_height(style.font_size).ceil());
            }
            for (id, color) in [(column.arrow, style.arrow), (column.line, style.divider)] {
                if let Some(mut frame) = ui.frame_mut(id) {
                    frame.style.color = color;
                }
            }
        }
        if let Some(mut frame) = ui.frame_mut(self.list.list) {
            // so the scrollbars stay out of the table's corners
            let radius = (style.radius as f32 - style.border_width).max(0.0);
            frame.style.radius = Corners::new(0.0, 0.0, radius, radius);
            frame.geometry.scroll_bar = style.scroll_bar;
        }
    }

    /// A header was clicked.
    fn sort_by(&self, ui: &mut Ui, column: usize) {
        let ascending =
            !matches!(self.sort(), Some(sort) if sort.column == column && sort.ascending);
        let sort = TableSort { column, ascending };
        self.set_sort(ui, Some(sort));
        // another row is there now
        self.select(ui, None);
        self.state.on_sort.call(ui, &sort);
        self.refresh(ui);
    }

    /// A row was clicked, or reached with the keys.
    fn pick(&self, ui: &mut Ui, row: usize) {
        if self.selected() != Some(row) {
            self.select(ui, Some(row));
            self.state.on_select.call(ui, &row);
        }
    }

    fn add_row(&self, ui: &mut Ui, row: usize, selects: bool, cell: &mut CellBuilder) {
        let state = &self.state;
        let style = state.style.get();
        let height = Size::Px(style.row_height);
        let mut frame = Frame::new(Size::Fill, height, state.color(row));
        if selects {
            frame.cursor = Some(Cursor::Click);
            let on = state.clone();
            frame.set_on_hover(move |_, (mut style, _)| {
                if on.selected.get() != Some(row) {
                    style.color = on.style.get().hover;
                }
            });
            let on = state.clone();
            frame.set_on_leave(move |_, (mut style, _)| style.color = on.color(row));
            let handle = self.clone();
            frame.set_on_click(move |ui, _| {
                ui.focus(handle.list.list);
                handle.pick(ui, row);
            });
        }
        let frame = ui.frame(frame);
        // the table takes the keys, not its rows
        ui.set_tab_stop(frame, false);
        ui.child_of(frame, |ui| {
            ui.stack(StackLayout::horizontal(Size::Fill, Size::Fill), |ui| {
                for (i, column) in state.columns.iter().enumerate() {
                    let width = Size::Px(column.width.get());
                    let layout = StackLayout::horizontal(width, Size::Fill)
                        .align(Align::Center)
                        .padding(Padding::symmetric(style.padding, 0.0))
                        .clip(true);
                    let id = ui.stack(layout, |ui| cell(ui, row, i));
                    for at in 0..ui.children(id).len() {
                        let child = ui.children(id)[at];
                        if let Some(mut text) = ui.text_mut(child) {
                            // one that can be selected would keep the click from the row
                            text.selectable &= !selects;
                            // a `Text` is at the top of a box higher than its line
                            let line = text.style.line_px();
                            let room = line_height(text.style.font_size).max(line).ceil();
                            if text.geometry.height == Size::Px(room) {
                                text.geometry.height = Size::Px(line);
                            }
                        }
                    }
                }
            });
        });
    }
}

type CellBuilder = Box<dyn FnMut(&mut Ui, usize, usize)>;

/// Rows and columns under a header that stays in place. Like a `VirtualList` it only creates the
/// rows that can be seen, so its cost does not grow with their number.
///
/// Give it columns, a count, and a function that builds one cell from its row and column. All rows
/// are as high as the style's `row_height`.
///
/// - The edge of a header is dragged to resize its column. Columns wider than the table scroll
///   sideways.
/// - With `on_sort`, a click on a header sorts by it, and another one turns the order around. The
///   data is yours, so sorting it is up to you.
/// - With `on_select`, rows are selected with a click, and then with the arrow keys, Home and End.
///   The texts in the cells cannot be selected then, as a click on one is for its row.
/// - The data is not watched: call `set_count` when the number of rows changes, and `refresh` when
///   their contents do.
///
/// ```
/// # use yoru::{utils::Size, widgets::{Table, Text}};
/// # use std::{cell::RefCell, rc::Rc};
/// # fn demo(ui: &mut yoru::Ui) {
/// let files = Rc::new(RefCell::new(vec![("main.rs", 120), ("lib.rs", 80)]));
/// let (cells, sorted) = (files.clone(), files.clone());
/// let count = files.borrow().len();
///
/// Table::new(Size::Px(420.0), Size::Px(300.0))
///     .column("Name", 260.0)
///     .column("Lines", 100.0)
///     .count(count)
///     .cell(move |ui, row, column| {
///         let (name, lines) = cells.borrow()[row];
///         let text = if column == 0 { name.to_string() } else { lines.to_string() };
///         Text::new(&text).font_size(14.0).build(ui);
///     })
///     .on_sort(move |_, sort| {
///         let mut files = sorted.borrow_mut();
///         match sort.column {
///             0 => files.sort_by_key(|file| file.0),
///             _ => files.sort_by_key(|file| file.1),
///         }
///         if !sort.ascending {
///             files.reverse();
///         }
///     })
///     .on_select(move |_, row| println!("{}", files.borrow()[row].0))
///     .build(ui);
/// # }
/// ```
pub struct Table {
    width: Size,
    height: Size,
    at: Vec2,
    visible: bool,
    columns: Vec<(String, f32)>,
    count: usize,
    style: TableStyle,
    backdrop: Option<Backdrop>,
    cell: CellBuilder,
    on_sort: Option<Box<dyn FnMut(&mut Ui, TableSort)>>,
    on_select: Option<Box<dyn FnMut(&mut Ui, usize)>>,
}

impl Table {
    pub fn new(width: Size, height: Size) -> Self {
        Self {
            width,
            height,
            at: Vec2::ZERO,
            visible: true,
            columns: Vec::new(),
            count: 0,
            style: TableStyle::default(),
            backdrop: None,
            cell: Box::new(|_, _, _| {}),
            on_sort: None,
            on_select: None,
        }
    }

    /// Adds a column to the right of the others.
    pub fn column(mut self, title: impl Into<String>, width: f32) -> Self {
        self.columns.push((title.into(), width.max(MIN_WIDTH)));
        self
    }

    pub fn count(mut self, count: usize) -> Self {
        self.count = count;
        self
    }

    pub fn at(mut self, offset: impl Into<Vec2>) -> Self {
        self.at = offset.into();
        self
    }

    pub fn visible(mut self, visible: bool) -> Self {
        self.visible = visible;
        self
    }

    backdrop_builder!("the table", backdrop);

    pub fn style(mut self, style: TableStyle) -> Self {
        self.style = style;
        self
    }

    /// Builds what is in a cell, given its row and column. It is put in the middle of the row's
    /// height, and cut off where the column ends.
    pub fn cell<F: FnMut(&mut Ui, usize, usize) + 'static>(mut self, f: F) -> Self {
        self.cell = Box::new(f);
        self
    }

    /// Makes the headers sort. Called after a click on one: sort your data, and the rows are built
    /// again after it. Nothing is selected then.
    pub fn on_sort<F: FnMut(&mut Ui, TableSort) + 'static>(mut self, f: F) -> Self {
        self.on_sort = Some(Box::new(f));
        self
    }

    /// Makes the rows selectable, and is called with the row when another one is selected.
    pub fn on_select<F: FnMut(&mut Ui, usize) + 'static>(mut self, f: F) -> Self {
        self.on_select = Some(Box::new(f));
        self
    }

    pub fn build(self, ui: &mut Ui) -> TableHandle {
        let style = self.style;
        let (sorts, selects) = (self.on_sort.is_some(), self.on_select.is_some());
        let frame = Frame::new(self.width, self.height, style.background)
            .at(self.at)
            .visible(self.visible)
            .round_clip(true);
        let root = ui.frame(glass(frame, self.backdrop));
        // the size is only known after a layout, and this decides how many rows are built before
        let window = ui.window_size();
        let guess = |size, window| if let Size::Px(px) = size { px } else { window };
        let guess = [
            guess(self.width, window.x()),
            guess(self.height, window.y()),
        ];

        let (mut header, mut columns) = (root, Vec::new());
        let mut table = None;
        ui.child_of(root, |ui| {
            let inside = ui.stack(StackLayout::vertical(Size::Fill, Size::Fill), |_| {});
            ui.child_of(inside, |ui| {
                header = ui.frame(Frame::new(Size::Fill, Size::Px(0.0), style.header).clip(true));
                ui.child_of(header, |ui| {
                    ui.stack(StackLayout::horizontal(Size::Auto, Size::Fill), |ui| {
                        for (title, width) in self.columns {
                            columns.push(add_header(ui, &title, width));
                        }
                    });
                });

                let state = Rc::new(State {
                    style: Cell::new(style),
                    inside,
                    header,
                    columns,
                    count: Cell::new(self.count),
                    grabbed: Cell::new(0.0),
                    sort: Cell::new(None),
                    selected: Cell::new(None),
                    on_sort: Callback::default(),
                    on_select: Callback::default(),
                });
                let (rows, cell) = (state.clone(), RefCell::new(self.cell));
                let list = VirtualList::new(guess[0], guess[1])
                    .fill()
                    .style(VirtualListStyle {
                        gap: 0.0,
                        ..VirtualListStyle::default()
                    })
                    .count(self.count)
                    .row(move |ui, row, list| {
                        let handle = TableHandle {
                            root,
                            list: list.clone(),
                            state: rows.clone(),
                        };
                        handle.add_row(ui, row, selects, &mut cell.borrow_mut());
                    })
                    .build(ui);
                table = Some(TableHandle { root, list, state });
            });
        });
        let table = table.expect("child_of runs its closure");
        let (state, list) = (&table.state, table.list.list);

        table.apply_style(ui);
        table.list.set_wide(ui, state.width());
        if let Some(mut frame) = ui.frame_mut(list) {
            frame.geometry.scrollable_x = true;
            frame.round_clip = true;
            if selects {
                let handle = table.clone();
                frame.set_on_key(move |ui, _, event| {
                    let count = handle.state.count.get();
                    if let Some(row) = step(event, handle.selected(), count, |_| true) {
                        handle.pick(ui, row);
                        handle.scroll_to_row(ui, row);
                    }
                });
            }
        }
        ui.on_update(header, move |ui, header| {
            let x = |ui: &Ui, id| ui.scroll_of(id).map_or(0.0, |scroll| scroll.x());
            let to = x(ui, list);
            if x(ui, header) != to {
                ui.set_scroll(header, (to, 0.0));
            }
        });

        for (i, column) in state.columns.iter().enumerate() {
            if sorts && let Some(mut frame) = ui.frame_mut(column.header) {
                frame.cursor = Some(Cursor::Click);
                let on = state.clone();
                frame.set_on_hover(move |_, (mut s, _)| s.color = on.style.get().header_hover);
                frame.set_on_leave(move |_, (mut s, _)| s.color = Color::TRANSPARENT);
                let handle = table.clone();
                frame.set_on_click(move |ui, _| handle.sort_by(ui, i));
            }
            if let Some(mut frame) = ui.frame_mut(column.grip) {
                let line = column.line;
                let paint = move |ui: &mut Ui, color| {
                    if let Some(mut line) = ui.frame_mut(line) {
                        line.style.color = color;
                    }
                };
                let on = state.clone();
                frame.set_on_hover(move |ui, _| paint(ui, on.style.get().divider_hover));
                let on = state.clone();
                frame.set_on_leave(move |ui, _| paint(ui, on.style.get().divider));
                let handle = table.clone();
                frame.set_on_drag(move |ui, _, drag| {
                    let state = &handle.state;
                    if drag.phase == DragPhase::Start {
                        state.grabbed.set(state.columns[i].width.get());
                        return;
                    }
                    let width = state.grabbed.get() + drag.total.x();
                    handle.set_column_width(ui, i, width);
                });
            }
        }
        if let Some(mut f) = self.on_sort {
            state.on_sort.set(move |ui, &sort| f(ui, sort));
        }
        if let Some(mut f) = self.on_select {
            state.on_select.set(move |ui, &row| f(ui, row));
        }
        table
    }
}

/// The header of a column, which `apply_style` gives its look.
fn add_header(ui: &mut Ui, title: &str, width: f32) -> Column {
    let header = Frame::new(Size::Px(width - GRIP), Size::Fill, Color::TRANSPARENT);
    let header = ui.frame(header.clip(true));
    let (mut inside, mut text, mut arrow) = (header, header, header);
    ui.child_of(header, |ui| {
        let layout = StackLayout::horizontal(Size::Fill, Size::Fill)
            .align(Align::Center)
            .gap(8.0);
        inside = ui.stack(layout, |ui| {
            text = Text::new(title)
                .line_height(LINE_HEIGHT)
                .selectable(false)
                .width(Size::Auto)
                .build(ui);
            let frame = Frame::new(Size::Px(8.0), Size::Px(5.0), Color::TRANSPARENT);
            arrow = ui.frame(frame.triangle(Direction::Up).visible(false));
        });
    });

    let mut grip = Frame::new(Size::Px(GRIP), Size::Fill, Color::TRANSPARENT);
    grip.cursor = Some(Cursor::ResizeHorizontal);
    let grip = ui.frame(grip);
    let mut line = grip;
    ui.child_of(grip, |ui| {
        let frame = Frame::new(Size::Px(1.0), Size::Fill, Color::TRANSPARENT);
        line = ui.frame(frame.at((GRIP - 1.0, 0.0)));
    });
    Column {
        width: Cell::new(width),
        header,
        inside,
        title: text,
        arrow,
        grip,
        line,
    }
}
