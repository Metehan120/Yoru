use std::{cell::RefCell, collections::BTreeMap, rc::Rc, time::Duration};

use crate::{
    FrameHandle, Ui,
    input::{KeyEvent, MouseEvent},
    mutable::FrameMut,
    raw_elements::{KeyHandler, MouseHandler},
    raw_elements::{NodeId, frame::Frame},
    utils::{Backdrop, Color, Size, Vec2},
    widgets::common::{after_layout, glass},
};

const FALLBACK: f32 = 40.0;
const SETTLE_PASSES: usize = 4;

type Fit = Box<dyn Fn(Vec2) -> Vec2>;
type RowBuilder = Box<dyn FnMut(&mut Ui, usize, &VirtualHandle)>;

/// Look of a `VirtualList`. `overscan` is how far beyond the visible part rows are built.
#[derive(Clone, Copy)]
pub struct VirtualListStyle {
    pub background: Color,
    pub radius: u32,
    pub gap: f32,
    pub overscan: f32,
    pub scroll_bar: bool,
}

impl Default for VirtualListStyle {
    fn default() -> Self {
        Self {
            background: Color::TRANSPARENT,
            radius: 0,
            gap: 8.0,
            overscan: 160.0,
            scroll_bar: true,
        }
    }
}

struct Fenwick(Vec<f64>);

impl Fenwick {
    fn new(len: usize) -> Self {
        Self(vec![0.0; len + 1])
    }

    fn add(&mut self, at: usize, delta: f64) {
        let mut i = at + 1;
        while i < self.0.len() {
            self.0[i] += delta;
            i += i & i.wrapping_neg();
        }
    }

    fn prefix(&self, end: usize) -> f64 {
        let (mut i, mut sum) = (end, 0.0);
        while i > 0 {
            sum += self.0[i];
            i &= i - 1;
        }
        sum
    }
}

struct Row {
    id: FrameHandle,
    y: f32,
}

struct State {
    viewport: FrameHandle,
    spacer: FrameHandle,
    width: f32,
    height: f32,
    /// The least width of the rows, which a `Table` scrolls sideways.
    wide: f32,
    style: VirtualListStyle,
    count: usize,
    measured: Vec<Option<f32>>,
    sums: Fenwick,
    counts: Fenwick,
    estimate: f32,
    rows: BTreeMap<usize, Row>,
    range: Option<(usize, usize)>,
    total: f32,
    window: Vec2,
    fit: Option<Fit>,
    build: RowBuilder,
}

impl State {
    fn resize(&mut self, ui: &mut Ui, size: Vec2) {
        if size.x() == self.width && size.y() == self.height {
            return;
        }
        self.width = size.x();
        self.height = size.y();
        if let Some(mut frame) = self.viewport.get_mut(ui) {
            frame.geometry.width = Size::Px(size.x());
            frame.geometry.height = Size::Px(size.y());
        }
        self.widen(ui);
    }

    /// Makes the rows as wide as the list, or wider.
    fn widen(&self, ui: &mut Ui) {
        if let Some(mut frame) = self.spacer.get_mut(ui) {
            frame.geometry.width = Size::Px(self.width.max(self.wide));
        }
    }

    fn height_of(&self, i: usize) -> f32 {
        self.measured[i].unwrap_or(self.estimate)
    }

    fn offset(&self, i: usize) -> f32 {
        let measured = self.counts.prefix(i);
        let unmeasured = i as f64 - measured;
        (self.estimate as f64 * unmeasured + self.sums.prefix(i)) as f32 + self.style.gap * i as f32
    }

    fn total_height(&self) -> f32 {
        if self.count == 0 {
            return 0.0;
        }
        self.offset(self.count) - self.style.gap
    }

    fn index_at(&self, y: f32) -> usize {
        if self.count == 0 {
            return 0;
        }
        let (mut lo, mut hi) = (0, self.count - 1);
        while lo < hi {
            let mid = (lo + hi + 1) / 2;
            if self.offset(mid) <= y {
                lo = mid;
            } else {
                hi = mid - 1;
            }
        }
        lo
    }

    fn range(&self, scroll: f32) -> (usize, usize) {
        if self.count == 0 {
            return (0, 0);
        }
        let first = self.index_at((scroll - self.style.overscan).max(0.0));
        let bottom = scroll + self.height + self.style.overscan;
        let (mut end, mut y) = (first, self.offset(first));
        while end < self.count && y < bottom {
            y += self.height_of(end) + self.style.gap;
            end += 1;
        }
        (first, end)
    }

    fn measure(&mut self, i: usize, height: f32) {
        match self.measured[i] {
            Some(old) => self.sums.add(i, (height - old) as f64),
            None => {
                self.sums.add(i, height as f64);
                self.counts.add(i, 1.0);
            }
        }
        self.measured[i] = Some(height);

        let known = self.counts.prefix(self.count);
        if known > 0.0 {
            self.estimate = (self.sums.prefix(self.count) / known) as f32;
        }
    }

    fn reset(&mut self, ui: &mut Ui, count: usize) {
        let _ = self.spacer.clear(ui);
        self.rows.clear();
        self.range = None;
        self.count = count;
        self.measured = vec![None; count];
        self.sums = Fenwick::new(count);
        self.counts = Fenwick::new(count);
    }

    fn add_row(&mut self, ui: &mut Ui, handle: &VirtualHandle, i: usize) {
        let y = self.offset(i);
        let spacer = self.spacer;
        let build = &mut self.build;

        let mut row = None;
        spacer.add(ui, |ui| {
            let id = ui.frame(
                Frame::new(Size::Fill, Size::Auto, Color::TRANSPARENT).at(Vec2::new(0.0, y)),
            );
            id.add(ui, |ui| build(ui, i, handle));
            row = Some(id);
        });
        if let Some(id) = row {
            self.rows.insert(i, Row { id, y });
        }
    }

    fn place(&mut self, ui: &mut Ui) {
        let mut changed = false;
        let moves: Vec<(usize, f32)> = self.rows.keys().map(|&i| (i, self.offset(i))).collect();
        for (i, y) in moves {
            let Some(row) = self.rows.get_mut(&i) else {
                continue;
            };
            if (row.y - y).abs() > 0.01
                && let Some(mut frame) = row.id.get_mut(ui).map(FrameMut::no_redraw)
            {
                row.y = y;
                frame.geometry.offset = Vec2::new(0.0, y);
                changed = true;
            }
        }

        let total = self.total_height();
        if (total - self.total).abs() > 0.01
            && let Some(mut spacer) = self.spacer.get_mut(ui).map(FrameMut::no_redraw)
        {
            self.total = total;
            spacer.geometry.height = Size::Px(total);
            changed = true;
        }

        // unconditionally, this would redraw on every sync
        if changed {
            ui.relayout();
        }
    }

    /// Scrolls to a row that is not built yet, which builds it. The rows around it are only measured
    /// then, and that can move it.
    fn jump(&mut self, ui: &mut Ui, handle: &VirtualHandle, row: usize) {
        for _ in 0..SETTLE_PASSES {
            let Some(at) = self.viewport.scroll(ui) else {
                return;
            };
            let last = (self.total_height() - self.height).max(0.0);
            let y = self.offset(row).min(last);
            if self.rows.contains_key(&row) && (at.y() - y).abs() < 0.5 {
                return;
            }
            self.viewport.set_scroll(ui, Vec2::new(at.x(), y));
            self.sync(ui, handle);
        }
    }

    fn sync(&mut self, ui: &mut Ui, handle: &VirtualHandle) {
        let Some(at) = self.viewport.scroll(ui) else {
            return;
        };
        let mut scroll = at.y();

        for _ in 0..SETTLE_PASSES {
            let wanted = self.range(scroll);
            if self.range == Some(wanted) {
                return;
            }
            let (first, end) = wanted;

            let anchor = self.index_at(scroll);
            let before = self.offset(anchor);

            let gone: Vec<usize> = self
                .rows
                .keys()
                .copied()
                .filter(|&i| i < first || i >= end)
                .collect();
            for i in gone {
                if let Some(row) = self.rows.remove(&i) {
                    let _ = row.id.remove(ui);
                }
            }
            for i in first..end {
                if !self.rows.contains_key(&i) {
                    self.add_row(ui, handle, i);
                }
                // the ones already there too, a text only wraps in its first layout
                if let Some(size) = self.rows.get(&i).and_then(|row| row.id.wanted_size(ui)) {
                    self.measure(i, size.y());
                }
            }
            self.range = Some(wanted);
            self.place(ui);

            let shift = self.offset(anchor) - before;
            if shift.abs() > 0.01 {
                scroll = (scroll + shift).max(0.0);
                self.viewport.set_scroll(ui, Vec2::new(at.x(), scroll));
            }
        }
    }
}

/// Changes a built `VirtualList`.
#[derive(Clone)]
pub struct VirtualHandle {
    pub list: FrameHandle,
    state: Rc<RefCell<State>>,
}

impl VirtualHandle {
    /// The rows are built again.
    pub fn set_style(&self, ui: &mut Ui, style: VirtualListStyle) {
        let Ok(mut state) = self.state.try_borrow_mut() else {
            let handle = self.clone();
            ui.timeout(Duration::ZERO, move |ui| handle.set_style(ui, style));
            return;
        };
        state.style = style;
        drop(state);
        if let Some(mut list) = self.list.get_mut(ui) {
            list.style.color = style.background;
            list.style.radius = yoru_core::utils::Corners::all(style.radius as f32);
            list.geometry.scroll_bar = style.scroll_bar;
        }
        self.refresh(ui);
    }

    /// Takes up what the last layout gave: the heights of the rows, and the size of the list, which
    /// a splitter or a `Fill` can change with the window staying as it is.
    fn follow(&self, ui: &mut Ui) {
        let Some(size) = self.list.area(ui).map(|area| area.size) else {
            return;
        };
        {
            let mut state = self.state.borrow_mut();
            // a hidden list, or one not laid out yet, has no size to take
            if size.y() <= 0.0 {
                return;
            }
            if size.x() != state.width || size.y() != state.height {
                (state.width, state.height) = (size.x(), size.y());
                state.widen(ui);
            }
            state.range = None;
        }
        self.sync(ui);
    }

    fn sync(&self, ui: &mut Ui) {
        let window = ui.window_size();
        {
            let mut state = self.state.borrow_mut();
            if state.window.get() != window.get() {
                state.window = window;
                let size = state.fit.as_ref().map(|fit| fit(window));
                if let Some(size) = size {
                    state.resize(ui, size);
                }
            }
        }
        self.state.borrow_mut().sync(ui, self);
    }

    /// Sets how many rows there are and builds the visible ones again.
    ///
    /// Release the borrow of your data first, as the rows are built right away:
    ///
    /// ```
    /// # use yoru::{widgets::{Button, Text, VirtualList}};
    /// # fn demo(ui: &mut yoru::Ui) {
    /// # use std::{cell::RefCell, rc::Rc};
    /// let items = Rc::new(RefCell::new(vec!["first".to_string()]));
    /// let rows = items.clone();
    /// let list = VirtualList::new(320.0, 240.0)
    ///     .count(1)
    ///     .row(move |ui, i, _| {
    ///         Text::new(&rows.borrow()[i]).build(ui);
    ///     })
    ///     .build(ui);
    ///
    /// Button::new("Add", 80.0, 32.0)
    ///     .on_click(move |ui| {
    ///         items.borrow_mut().push("more".to_string());
    ///         let count = items.borrow().len();
    ///         list.set_count(ui, count);
    ///     })
    ///     .build(ui);
    /// # }
    /// ```
    pub fn set_count(&self, ui: &mut Ui, count: usize) {
        self.reset(ui, Some(count));
    }

    /// Builds the visible rows again, after their data changed.
    pub fn refresh(&self, ui: &mut Ui) {
        self.reset(ui, None);
    }

    /// Scrolls just far enough to show a row, and what the list is in too, like `Ui::scroll_to`. One
    /// far away goes to the top of the list. Without such a row nothing happens.
    ///
    /// ```
    /// # use yoru::widgets::{Button, Text, VirtualList};
    /// # fn demo(ui: &mut yoru::Ui) {
    /// let log = VirtualList::new(320.0, 240.0)
    ///     .count(10_000)
    ///     .row(|ui, i, _| {
    ///         Text::new(&format!("line {i}")).build(ui);
    ///     })
    ///     .build(ui);
    ///
    /// Button::new("Latest", 80.0, 32.0)
    ///     .on_click(move |ui| log.scroll_to_row(ui, 9_999))
    ///     .build(ui);
    /// # }
    /// ```
    pub fn scroll_to_row(&self, ui: &mut Ui, row: usize) {
        let Ok(mut state) = self.state.try_borrow_mut() else {
            // a row is being built
            let handle = self.clone();
            ui.timeout(Duration::ZERO, move |ui| handle.scroll_to_row(ui, row));
            return;
        };
        if row >= state.count {
            return;
        }
        if !state.rows.contains_key(&row) {
            state.jump(ui, self, row);
        }
        if let Some(row) = state.rows.get(&row) {
            let _ = row.id.scroll_to(ui);
        }
    }

    /// The rows there are now, each a frame around what was built for it. None while one is built.
    pub(crate) fn built(&self) -> Vec<(usize, FrameHandle)> {
        self.state.try_borrow().map_or(Vec::new(), |state| {
            state.rows.iter().map(|(&i, row)| (i, row.id)).collect()
        })
    }

    pub(crate) fn set_wide(&self, ui: &mut Ui, wide: f32) {
        let Ok(mut state) = self.state.try_borrow_mut() else {
            let handle = self.clone();
            ui.timeout(Duration::ZERO, move |ui| handle.set_wide(ui, wide));
            return;
        };
        state.wide = wide;
        state.widen(ui);
    }

    /// Without a count it stays as it is. Asked for while a row is being built, it waits until the
    /// rows are done.
    fn reset(&self, ui: &mut Ui, count: Option<usize>) {
        let Ok(mut state) = self.state.try_borrow_mut() else {
            let handle = self.clone();
            ui.timeout(Duration::ZERO, move |ui| handle.reset(ui, count));
            return;
        };
        let count = count.unwrap_or(state.count);
        state.reset(ui, count);
        drop(state);
        self.sync(ui);
    }
}

/// A long scrolling list that only creates the rows that can be seen, so its cost does not grow
/// with the number of items. For a few hundred, a `ScrollArea` is simpler.
///
/// Give it a count and a function that builds one row. Rows are built as they come into view, and
/// removed when they leave it, with a margin of `overscan` beyond the edges.
///
/// - Rows can differ in height. Each is learned when the row is built, and the scroll position is
///   adjusted so the view does not jump.
/// - The data is not watched: call `set_count` when the number of items changes, and `refresh`
///   when their contents do.
/// - A row that leaves the view is destroyed, so keep what has to survive in your data, not in the
///   row's widgets.
///
/// ```
/// # use yoru::widgets::{Text, VirtualList};
/// # fn demo(ui: &mut yoru::Ui) {
/// let items: Vec<String> = (0..100_000).map(|i| format!("item {i}")).collect();
/// let list = VirtualList::new(560.0, 470.0)
///     .count(items.len())
///     .row(move |ui, i, _| {
///         Text::new(&items[i]).build(ui);
///     })
///     .build(ui);
/// # }
/// ```
pub struct VirtualList {
    width: f32,
    height: f32,
    count: usize,
    at: Vec2,
    visible: bool,
    on_mouse: Option<MouseHandler>,
    focus_on_click: bool,
    stay_focused_on_escape: bool,
    on_key: Option<KeyHandler>,
    style: VirtualListStyle,
    backdrop: Option<Backdrop>,
    fit: Option<Fit>,
    row: Option<RowBuilder>,
    fill: bool,
    round_clip: bool,
    drag_scroll: bool,
    drag_scroll_time: Option<Duration>,
}

impl VirtualList {
    pub fn new(width: f32, height: f32) -> Self {
        Self {
            width,
            height,
            count: 0,
            at: Vec2::ZERO,
            visible: true,
            on_mouse: None,
            focus_on_click: false,
            stay_focused_on_escape: false,
            on_key: None,
            fill: false,
            round_clip: false,
            drag_scroll: false,
            drag_scroll_time: None,
            style: VirtualListStyle::default(),
            backdrop: None,
            fit: None,
            row: None,
        }
    }

    pub fn count(mut self, count: usize) -> Self {
        self.count = count;
        self
    }

    /// Takes the room its parent has instead of the size given to `new`, and follows it as that
    /// changes, as in a pane of a `Splitter`.
    pub fn fill(mut self) -> Self {
        self.fill = true;
        self
    }

    /// Scrolls with a drag of its rows too, see `Frame::drag_scroll`.
    pub fn drag_scroll(mut self, drag_scroll: bool) -> Self {
        self.drag_scroll = drag_scroll;
        self
    }

    /// How long it goes on after a drag is let go, instead of the window's
    /// `Ui::set_drag_scroll_time`.
    pub fn drag_scroll_time(mut self, time: Duration) -> Self {
        self.drag_scroll_time = Some(time);
        self
    }

    /// Cuts the rows at the round corners of its style's `radius`, see `Frame::round_clip`.
    pub fn round_clip(mut self, round: bool) -> Self {
        self.round_clip = round;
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

    /// Whether a click gives it the focus, which key events go to.
    pub fn focus_on_click(mut self, focus: bool) -> Self {
        self.focus_on_click = focus;
        self
    }

    pub fn stay_focused_on_escape(mut self, stay: bool) -> Self {
        self.stay_focused_on_escape = stay;
        self
    }

    /// Key events while it has the focus.
    ///
    /// Keys arrive while it has the focus:
    ///
    /// ```
    /// # use yoru::{widgets::VirtualList, input::{ElementState, Key, NamedKey}};
    /// # fn demo(ui: &mut yoru::Ui) {
    /// VirtualList::new(320.0, 240.0)
    ///     .focus_on_click(true)
    ///     .on_key(|_, _, event| {
    ///         if event.state == ElementState::Pressed && event.logical_key == Key::Named(NamedKey::Home) {
    ///             println!("home");
    ///         }
    ///     })
    ///     .build(ui);
    /// # }
    /// ```
    pub fn on_key<F>(mut self, f: F) -> Self
    where
        F: FnMut(&mut Ui, NodeId, &KeyEvent) + 'static,
    {
        self.on_key = Some(Box::new(f));
        self
    }

    /// ```
    /// # use yoru::{widgets::VirtualList};
    /// # fn demo(ui: &mut yoru::Ui) {
    /// VirtualList::new(320.0, 240.0)
    ///     .on_mouse(|_, _, event| println!("{:?}", event.kind))
    ///     .build(ui);
    /// # }
    /// ```
    pub fn on_mouse<F>(mut self, f: F) -> Self
    where
        F: FnMut(&mut Ui, NodeId, &MouseEvent) + 'static,
    {
        self.on_mouse = Some(Box::new(f));
        self
    }

    backdrop_builder!("the list", backdrop);

    pub fn style(mut self, style: VirtualListStyle) -> Self {
        self.style = style;
        self
    }

    /// The list's size for a window size, applied when the window is resized.
    ///
    /// A list as tall as the window, less 80 px:
    ///
    /// ```
    /// # use yoru::{widgets::VirtualList, utils::Vec2};
    /// # fn demo(ui: &mut yoru::Ui) {
    /// VirtualList::new(320.0, 240.0)
    ///     .fit(|window| Vec2::new(320.0, window.y() - 80.0))
    ///     .build(ui);
    /// # }
    /// ```
    pub fn fit<F: Fn(Vec2) -> Vec2 + 'static>(mut self, f: F) -> Self {
        self.fit = Some(Box::new(f));
        self
    }

    /// Builds the row with the given index.
    pub fn row<F: FnMut(&mut Ui, usize, &VirtualHandle) + 'static>(mut self, f: F) -> Self {
        self.row = Some(Box::new(f));
        self
    }

    pub fn build(self, ui: &mut Ui) -> VirtualHandle {
        let VirtualList {
            width,
            height,
            count,
            at,
            visible,
            style,
            backdrop,
            fit,
            row,
            on_mouse,
            focus_on_click,
            stay_focused_on_escape,
            on_key,
            fill,
            round_clip,
            drag_scroll,
            drag_scroll_time,
        } = self;

        let (wide, tall) = if fill {
            (Size::Fill, Size::Fill)
        } else {
            (Size::Px(width), Size::Px(height))
        };
        let mut frame = Frame::new(wide, tall, style.background)
            .radius(style.radius)
            .scrollable(true)
            .scroll_bar(style.scroll_bar)
            .round_clip(round_clip)
            .drag_scroll(drag_scroll)
            .visible(visible)
            .at(at);
        frame.geometry.drag_scroll_time = drag_scroll_time;
        let list = ui.frame(glass(frame, backdrop));
        if let Some(mut frame) = list.get_mut(ui) {
            if on_mouse.is_some() {
                frame.handlers.get_or_insert_default().input.mouse = on_mouse;
            }
            frame.focus_on_click = focus_on_click;
            frame.escape = !stay_focused_on_escape;
            if on_key.is_some() {
                frame.handlers.get_or_insert_default().input.key = on_key;
            }
        }
        let mut spacer = None;
        list.add(ui, |ui| {
            spacer = Some(ui.frame(Frame::new(
                Size::Px(width),
                Size::Px(0.0),
                Color::TRANSPARENT,
            )));
        });

        let state = Rc::new(RefCell::new(State {
            viewport: list,
            spacer: spacer.expect("child_of runs its closure"),
            width,
            height,
            wide: 0.0,
            style,
            count: 0,
            measured: Vec::new(),
            sums: Fenwick::new(0),
            counts: Fenwick::new(0),
            estimate: FALLBACK,
            rows: BTreeMap::new(),
            range: None,
            total: 0.0,
            window: Vec2::ZERO,
            fit,
            build: row.unwrap_or_else(|| Box::new(|_, _, _| {})),
        }));
        let handle = VirtualHandle { list, state };
        handle.set_count(ui, count);

        let hook = handle.clone();
        list.on_update(ui, move |ui, _| hook.sync(ui));
        // the size is only known after a layout, and `on_update` runs before it
        let laid_out = handle.clone();
        after_layout(ui, list, move |ui| laid_out.follow(ui));
        handle
    }
}
