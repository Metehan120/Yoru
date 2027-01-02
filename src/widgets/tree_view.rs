use std::{
    cell::{Cell, RefCell},
    collections::{BTreeMap, BTreeSet},
    rc::Rc,
};

use crate::widgets::table::center_texts;
use crate::widgets::theme::{Widget, WidgetColor};
use crate::widgets::virtual_list::{VirtualHandle, VirtualList, VirtualListStyle};
use crate::{
    FrameHandle, Ui,
    input::{ElementState, Key, KeyEvent, NamedKey},
    layout::{Align, StackLayout},
    raw_elements::frame::Frame,
    utils::{Color, Cursor, Direction, Size, Vec2},
};

/// The room for the arrow of a row.
const ARROW: f32 = 20.0;
/// Between the things in a row.
const GAP: f32 = 6.0;

/// Colors and sizes of a `TreeView`.
#[derive(Clone, Copy)]
pub struct TreeViewStyle {
    pub background: Color,
    pub hover: Color,
    pub selected: Color,
    pub arrow: Color,
    pub radius: u32,
    pub row_height: f32,
    /// How far each level goes in.
    pub indent: f32,
}

impl Default for TreeViewStyle {
    fn default() -> Self {
        Self {
            background: Color::TRANSPARENT,
            hover: WidgetColor::SurfaceHover.of(Widget::TreeView, Color::hex(0x23262E)),
            selected: WidgetColor::Highlight.of(Widget::TreeView, Color::hex(0x33384A)),
            arrow: Widget::TreeView.text(),
            radius: 6,
            row_height: 28.0,
            indent: 16.0,
        }
    }
}

type Children = Rc<dyn Fn(u64) -> Vec<u64>>;
type HasChildren = Rc<dyn Fn(u64) -> bool>;
type RowContent = Rc<RefCell<dyn FnMut(&mut Ui, u64)>>;
type OnSelect = Rc<RefCell<dyn FnMut(&mut Ui, u64)>>;

/// A node that shows.
#[derive(Clone, Copy)]
struct Shown {
    key: u64,
    depth: u16,
}

struct State {
    roots: Vec<u64>,
    /// The nodes that show, from the top.
    shown: Vec<Shown>,
    /// Also those inside a closed one, which open again with it.
    open: BTreeSet<u64>,
    selected: Option<u64>,
    /// The backgrounds of the rows that were built, to mark the selected one without building
    /// them again.
    backs: BTreeMap<u64, FrameHandle>,
}

impl State {
    fn position(&self, key: u64) -> Option<usize> {
        self.shown.iter().position(|row| row.key == key)
    }

    /// The rows of `keys` at `depth`, with what is open under them. A stack instead of recursion,
    /// so a deep tree is safe.
    fn rows(&self, keys: Vec<u64>, depth: u16, children: &Children) -> Vec<Shown> {
        let mut left: Vec<Shown> = keys
            .into_iter()
            .rev()
            .map(|key| Shown { key, depth })
            .collect();
        let mut rows = Vec::new();
        while let Some(row) = left.pop() {
            rows.push(row);
            if self.open.contains(&row.key) {
                let depth = row.depth.saturating_add(1);
                let under = children(row.key).into_iter().rev();
                left.extend(under.map(|key| Shown { key, depth }));
            }
        }
        rows
    }

    /// Where the rows under the one at `at` end.
    fn end(&self, at: usize) -> usize {
        let depth = self.shown[at].depth;
        let under = self.shown[at + 1..].iter();
        at + 1 + under.take_while(|row| row.depth > depth).count()
    }

    fn set_open(&mut self, key: u64, open: bool, children: &Children) {
        let changed = match open {
            true => self.open.insert(key),
            false => self.open.remove(&key),
        };
        let Some(at) = self.position(key).filter(|_| changed) else {
            return;
        };
        if open {
            let depth = self.shown[at].depth.saturating_add(1);
            let rows = self.rows(children(key), depth, children);
            self.shown.splice(at + 1..at + 1, rows);
        } else {
            let end = self.end(at);
            self.shown.drain(at + 1..end);
        }
    }
}

#[derive(Clone)]
struct Tree {
    state: Rc<RefCell<State>>,
    children: Children,
    has_children: HasChildren,
    content: RowContent,
    on_select: Option<OnSelect>,
    style: Rc<Cell<TreeViewStyle>>,
    width: f32,
}

impl Tree {
    fn rest(&self, key: u64) -> Color {
        let style = self.style.get();
        match self.state.borrow().selected == Some(key) {
            true => style.selected,
            false => Color::TRANSPARENT,
        }
    }

    fn row(&self, ui: &mut Ui, index: usize, list: &VirtualHandle) {
        let (row, open) = {
            let state = self.state.borrow();
            let Some(&row) = state.shown.get(index) else {
                return;
            };
            (row, state.open.contains(&row.key))
        };
        let style = self.style.get();
        let mut back = Frame::new(
            Size::Px(self.width),
            Size::Px(style.row_height),
            self.rest(row.key),
        )
        .radius(style.radius);
        back.cursor = Some(Cursor::Click);
        let (tree, own) = (self.clone(), list.clone());
        back.set_on_click(move |ui, _| {
            let _ = own.list.focus(ui);
            tree.pick(ui, &own, row.key);
            // a double click does what the arrow does
            if ui.clicks() == 2 && (tree.has_children)(row.key) {
                tree.toggle(ui, &own, row.key, !open);
            }
        });
        let tree = self.clone();
        back.set_on_hover(move |_, (mut frame, _)| {
            if tree.state.borrow().selected != Some(row.key) {
                frame.color = tree.style.get().hover;
            }
        });
        let tree = self.clone();
        back.set_on_leave(move |_, (mut frame, _)| frame.color = tree.rest(row.key));
        let back = ui.frame(back);
        // the list takes the keys, not its rows
        let _ = back.set_tab_stop(ui, false);
        self.state.borrow_mut().backs.insert(row.key, back);

        let x = f32::from(row.depth) * style.indent;
        let parent = (self.has_children)(row.key);
        back.add(ui, |ui| {
            if parent {
                self.arrow(ui, list, row.key, open, x);
            }
            // what is built in it sits side by side, centered on the row
            let room = (self.width - x - ARROW).max(0.0);
            let content = StackLayout::horizontal(Size::Px(room), Size::Px(style.row_height))
                .at(Vec2::new(x + ARROW, 0.0))
                .align(Align::Center)
                .gap(GAP);
            let content = ui.stack(content, |ui| (self.content.borrow_mut())(ui, row.key));
            center_texts(ui, content, true);
        });
    }

    fn arrow(&self, ui: &mut Ui, list: &VirtualHandle, key: u64, open: bool, x: f32) {
        let style = self.style.get();
        let height = style.row_height;
        let mut hit =
            Frame::new(Size::Px(ARROW), Size::Px(height), Color::TRANSPARENT).at(Vec2::new(x, 0.0));
        // the row under it stays hovered
        hit.block_under = false;
        hit.cursor = Some(Cursor::Click);
        let (tree, own) = (self.clone(), list.clone());
        hit.set_on_click(move |ui, _| {
            let _ = own.list.focus(ui);
            tree.toggle(ui, &own, key, !open);
        });
        let hit = ui.frame(hit);
        let _ = hit.set_tab_stop(ui, false);

        let (direction, w, h) = match open {
            true => (Direction::Down, 9.0, 6.0),
            false => (Direction::Right, 6.0, 9.0),
        };
        hit.add(ui, |ui| {
            let mut arrow = Frame::new(Size::Px(w), Size::Px(h), style.arrow)
                .triangle(direction)
                .at(Vec2::new((ARROW - w) / 2.0, (height - h) / 2.0));
            arrow.block_under = false;
            ui.frame(arrow);
        });
    }

    fn set_open(&self, ui: &mut Ui, list: &VirtualHandle, key: u64, open: bool) {
        let count = {
            let mut state = self.state.borrow_mut();
            state.set_open(key, open, &self.children);
            // every row is built again
            state.backs.clear();
            state.shown.len()
        };
        list.set_count(ui, count);
    }

    /// The user opened or closed a node. A selection that it hides moves to it, so the keys go on
    /// from there.
    fn toggle(&self, ui: &mut Ui, list: &VirtualHandle, key: u64, open: bool) {
        let shows = |state: &State| state.selected.and_then(|key| state.position(key)).is_some();
        let showed = shows(&self.state.borrow());
        self.set_open(ui, list, key, open);
        let lost = showed && !shows(&self.state.borrow());
        if lost {
            self.pick(ui, list, key);
        }
    }

    fn select(&self, ui: &mut Ui, list: &VirtualHandle, key: Option<u64>) {
        let (old, new, at) = {
            let mut state = self.state.borrow_mut();
            if state.selected == key {
                return;
            }
            let old = std::mem::replace(&mut state.selected, key);
            let back = |key: Option<u64>| key.and_then(|key| state.backs.get(&key).copied());
            let at = key.and_then(|key| state.position(key));
            (back(old), back(key), at)
        };
        // one that was scrolled away is gone, which is fine
        if let Some(style) = old.and_then(|back| back.get_style(ui)) {
            style.color = Color::TRANSPARENT;
        }
        if let Some(style) = new.and_then(|back| back.get_style(ui)) {
            style.color = self.style.get().selected;
        }
        if let Some(at) = at {
            list.scroll_to_row(ui, at);
        }
    }

    /// The user chose a node.
    fn pick(&self, ui: &mut Ui, list: &VirtualHandle, key: u64) {
        if self.state.borrow().selected == Some(key) {
            return;
        }
        self.select(ui, list, Some(key));
        if let Some(f) = &self.on_select {
            (f.borrow_mut())(ui, key);
        }
    }

    /// The arrows move as in a file browser: Right opens and then goes in, Left closes and then
    /// goes out.
    fn key(&self, ui: &mut Ui, list: &VirtualHandle, event: &KeyEvent) {
        if event.state != ElementState::Pressed {
            return;
        }
        let (at, count) = {
            let state = self.state.borrow();
            let at = state.selected.and_then(|key| state.position(key));
            (at, state.shown.len())
        };
        let Some(last) = count.checked_sub(1) else {
            return;
        };
        let row = |at: usize| self.state.borrow().shown[at];
        let open = |key: u64| self.state.borrow().open.contains(&key);
        let to = match &event.logical_key {
            Key::Named(NamedKey::ArrowDown) => at.map_or(0, |at| (at + 1).min(last)),
            Key::Named(NamedKey::ArrowUp) => at.map_or(last, |at| at.saturating_sub(1)),
            Key::Named(NamedKey::Home) => 0,
            Key::Named(NamedKey::End) => last,
            Key::Named(NamedKey::ArrowRight) => {
                let Some(at) = at else { return };
                let key = row(at).key;
                if !(self.has_children)(key) {
                    return;
                }
                if !open(key) {
                    self.toggle(ui, list, key, true);
                    return;
                }
                (at + 1).min(last)
            }
            Key::Named(NamedKey::ArrowLeft) => {
                let Some(at) = at else { return };
                let Shown { key, depth } = row(at);
                if open(key) {
                    self.toggle(ui, list, key, false);
                    return;
                }
                let above = self.state.borrow().shown[..at]
                    .iter()
                    .rposition(|row| row.depth < depth);
                let Some(above) = above else { return };
                above
            }
            _ => return,
        };
        let key = row(to).key;
        self.pick(ui, list, key);
    }
}

/// Changes a built `TreeView`.
#[derive(Clone)]
pub struct TreeViewHandle {
    pub root: FrameHandle,
    list: VirtualHandle,
    tree: Tree,
}

handle_methods!(TreeViewHandle);

impl TreeViewHandle {
    pub fn selected(&self) -> Option<u64> {
        self.tree.state.borrow().selected
    }

    /// Selects a node, and scrolls to it if it shows. It does not call `on_select`.
    pub fn select(&self, ui: &mut Ui, key: Option<u64>) {
        self.tree.select(ui, &self.list, key);
    }

    /// Gives it another look, and builds the rows on screen again in it.
    pub fn set_style(&self, ui: &mut Ui, style: TreeViewStyle) {
        self.tree.style.set(style);
        if let Some(mut frame) = self.root.get_mut(ui) {
            frame.style.color = style.background;
        }
        self.tree.state.borrow_mut().backs.clear();
        self.list.refresh(ui);
    }

    pub fn is_open(&self, key: u64) -> bool {
        self.tree.state.borrow().open.contains(&key)
    }

    /// Opens or closes a node. One inside a closed node shows as set once that is opened.
    pub fn set_open(&self, ui: &mut Ui, key: u64, open: bool) {
        self.tree.set_open(ui, &self.list, key, open);
    }

    /// Asks for the nodes again, after your data changed.
    pub fn refresh(&self, ui: &mut Ui) {
        let roots = self.tree.state.borrow().roots.clone();
        self.set_roots(ui, roots);
    }

    /// Replaces the nodes at the top. What was open stays open.
    pub fn set_roots(&self, ui: &mut Ui, roots: impl IntoIterator<Item = u64>) {
        let count = {
            let mut state = self.tree.state.borrow_mut();
            state.roots = roots.into_iter().collect();
            let rows = state.rows(state.roots.clone(), 0, &self.tree.children);
            state.shown = rows;
            state.backs.clear();
            state.shown.len()
        };
        self.list.set_count(ui, count);
    }
}

/// Things in things, such as folders and files. Your data stays with you: a node is a `u64` of
/// your choosing, and the tree asks for the ones under it when it opens. Only the rows on screen
/// are built, so a large tree costs what a small one does.
///
/// A double click on a row opens or closes it. Right and Left do too, and the arrows, Home and End
/// move.
///
/// ```
/// # use yoru::widgets::{Text, TreeView};
/// # fn demo(ui: &mut yoru::Ui) {
/// // 1 holds 10 and 11
/// TreeView::new(240.0, 320.0)
///     .roots([1, 2])
///     .children(|node| if node == 1 { vec![10, 11] } else { Vec::new() })
///     .row(|ui, node| {
///         Text::new(&format!("node {node}")).build(ui);
///     })
///     .on_select(|_, node| println!("{node}"))
///     .build(ui);
/// # }
/// ```
pub struct TreeView {
    width: f32,
    height: f32,
    at: Vec2,
    visible: bool,
    roots: Vec<u64>,
    open: BTreeSet<u64>,
    children: Children,
    has_children: Option<HasChildren>,
    content: RowContent,
    on_select: Option<OnSelect>,
    style: TreeViewStyle,
}

impl TreeView {
    pub fn new(width: f32, height: f32) -> Self {
        Self {
            width,
            height,
            at: Vec2::ZERO,
            visible: true,
            roots: Vec::new(),
            open: BTreeSet::new(),
            children: Rc::new(|_| Vec::new()),
            has_children: None,
            content: Rc::new(RefCell::new(|_: &mut Ui, _| {})),
            on_select: None,
            style: TreeViewStyle::default(),
        }
    }

    /// The nodes at the top.
    pub fn roots(mut self, roots: impl IntoIterator<Item = u64>) -> Self {
        self.roots = roots.into_iter().collect();
        self
    }

    /// The nodes under one, asked for when it is open.
    pub fn children(mut self, f: impl Fn(u64) -> Vec<u64> + 'static) -> Self {
        self.children = Rc::new(f);
        self
    }

    /// Whether a node has any, for its arrow. Without this `children` is asked for each row that
    /// is built, so set it where that is slow.
    pub fn has_children(mut self, f: impl Fn(u64) -> bool + 'static) -> Self {
        self.has_children = Some(Rc::new(f));
        self
    }

    /// Builds what is in the row of a node, right of its arrow. What you build sits side by side,
    /// centered on the row, such as an icon and then a text. Those texts can not be selected, so a
    /// click on one is a click on the row.
    pub fn row(mut self, f: impl FnMut(&mut Ui, u64) + 'static) -> Self {
        self.content = Rc::new(RefCell::new(f));
        self
    }

    /// Nodes that are open from the start.
    pub fn open(mut self, nodes: impl IntoIterator<Item = u64>) -> Self {
        self.open.extend(nodes);
        self
    }

    /// Called when the user selects another node.
    pub fn on_select(mut self, f: impl FnMut(&mut Ui, u64) + 'static) -> Self {
        self.on_select = Some(Rc::new(RefCell::new(f)));
        self
    }

    pub fn style(mut self, style: TreeViewStyle) -> Self {
        self.style = style;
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

    pub fn build(self, ui: &mut Ui) -> TreeViewHandle {
        let children = self.children;
        let has_children = self.has_children.unwrap_or_else(|| {
            let children = children.clone();
            Rc::new(move |key| !children(key).is_empty())
        });
        let mut state = State {
            roots: self.roots,
            shown: Vec::new(),
            open: self.open,
            selected: None,
            backs: BTreeMap::new(),
        };
        state.shown = state.rows(state.roots.clone(), 0, &children);
        let count = state.shown.len();
        let tree = Tree {
            state: Rc::new(RefCell::new(state)),
            children,
            has_children,
            content: self.content,
            on_select: self.on_select,
            style: Rc::new(Cell::new(self.style)),
            width: self.width,
        };
        let (rows, keys) = (tree.clone(), tree.clone());
        let list_style = VirtualListStyle {
            background: self.style.background,
            radius: self.style.radius,
            gap: 0.0,
            ..VirtualListStyle::default()
        };
        let list = VirtualList::new(self.width, self.height)
            .style(list_style)
            .at(self.at)
            .visible(self.visible)
            .count(count)
            .focus_on_click(true)
            .row(move |ui, index, list| rows.row(ui, index, list))
            .build(ui);
        // set once the list is built, as the keys need its handle
        let own = list.clone();
        if let Some(mut handlers) = list.list.set_handlers(ui) {
            handlers.on_key(move |ui, _, event| keys.key(ui, &own, event));
        }
        TreeViewHandle {
            root: list.list,
            list,
            tree,
        }
    }
}
