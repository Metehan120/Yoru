use std::{
    cell::{Cell, RefCell},
    rc::Rc,
};

use crate::{
    Ui,
    elements::{NodeId, frame::Frame, text},
    utils::{Color, Cursor, Font, Size, TextAlign, Vec2},
};

#[derive(Clone, Copy)]
pub struct TabsStyle {
    pub idle: Color,
    pub hover: Color,
    pub active: Color,
    pub text: Color,
    pub active_text: Color,
    pub header_height: f32,
    pub gap: f32,
    pub radius: u32,
    pub font_size: f32,
    pub font: Font,
    pub align: TextAlign,
    pub padding: f32,
}

impl Default for TabsStyle {
    fn default() -> Self {
        Self {
            idle: Color::hex(0x22242C),
            hover: Color::hex(0x2B2E38),
            active: Color::hex(0x7C5CFF),
            text: Color::hex(0x9A9DAA),
            active_text: Color::hex(0xFFFFFF),
            header_height: 36.0,
            gap: 4.0,
            radius: 8,
            font_size: 15.0,
            font: Font::Default,
            align: TextAlign::Center,
            padding: 0.0,
        }
    }
}

type Content<'a> = Box<dyn FnOnce(&mut Ui) + 'a>;
type Change = Rc<RefCell<Option<Box<dyn FnMut(&mut Ui, usize)>>>>;

struct Parts {
    heads: Vec<NodeId>,
    labels: Vec<NodeId>,
    pages: Vec<NodeId>,
    width: f32,
    height: f32,
}

#[derive(Clone)]
pub struct TabsHandle {
    pub root: NodeId,
    parts: Rc<Parts>,
    current: Rc<Cell<usize>>,
    style: Rc<Cell<TabsStyle>>,
    on_change: Change,
}

impl From<TabsHandle> for NodeId {
    fn from(handle: TabsHandle) -> NodeId {
        handle.root
    }
}

impl TabsHandle {
    pub fn selected(&self) -> usize {
        self.current.get()
    }

    pub fn page(&self, index: usize) -> Option<NodeId> {
        self.parts.pages.get(index).copied()
    }

    pub fn select(&self, ui: &mut Ui, index: usize) {
        if index < self.parts.pages.len() {
            self.current.set(index);
            self.apply(ui);
        }
    }

    pub fn set_label(&self, ui: &mut Ui, index: usize, text: &str) {
        if let Some(&label) = self.parts.labels.get(index) {
            if let Some(l) = ui.text_mut(label) {
                l.text = text.to_string().into();
            }
        }
    }

    pub fn set_style(&self, ui: &mut Ui, style: TabsStyle) {
        self.style.set(style);
        self.apply(ui);
    }

    pub fn set_at(&self, ui: &mut Ui, offset: Vec2) {
        if let Some(f) = ui.frame_mut(self.root) {
            f.geometry.offset = offset;
        }
    }

    pub fn change_cursor(&self, ui: &mut Ui, cursor: Cursor) {
        for &head in &self.parts.heads {
            ui.change_cursor(head, cursor);
        }
    }

    pub fn set_visible(&self, ui: &mut Ui, visible: bool) {
        if let Some(f) = ui.frame_mut(self.root) {
            f.visible = visible;
        }
    }

    pub fn set_on_change<F: FnMut(&mut Ui, usize) + 'static>(&self, f: F) {
        *self.on_change.borrow_mut() = Some(Box::new(f));
    }

    fn apply(&self, ui: &mut Ui) {
        let style = self.style.get();
        let Parts {
            heads,
            labels,
            pages,
            width,
            height,
        } = &*self.parts;
        let count = heads.len();
        let gaps = style.gap * (count - 1) as f32;
        let tab_w = (width - gaps) / count as f32;
        let line = style.font_size * 1.6;
        let page_h = (height - style.header_height).max(0.0);

        for n in 0..count {
            let on = n == self.current.get();
            if let Some(f) = ui.frame_mut(heads[n]) {
                f.style.color = if on { style.active } else { style.idle };
                f.style.radius = (style.radius as f32).into();
                f.geometry.width = Size::Px(tab_w);
                f.geometry.height = Size::Px(style.header_height);
                f.geometry.offset = Vec2::new(n as f32 * (tab_w + style.gap), 0.0);
            }
            if let Some(l) = ui.text_mut(labels[n]) {
                l.style.color = if on { style.active_text } else { style.text };
                l.style.font_size = style.font_size;
                l.style.font = style.font;
                l.align = style.align;
                l.geometry.width = Size::Px((tab_w - 2.0 * style.padding).max(0.0));
                l.geometry.height = Size::Px(line);
                l.geometry.offset = Vec2::new(style.padding, (style.header_height - line) / 2.0);
            }
            if let Some(f) = ui.frame_mut(pages[n]) {
                f.visible = on;
                f.geometry.height = Size::Px(page_h);
                f.geometry.offset = Vec2::new(0.0, style.header_height);
            }
        }
    }
}

pub struct Tabs<'a> {
    cursor: Cursor,
    width: f32,
    height: f32,
    selected: usize,
    at: Vec2,
    visible: bool,
    style: TabsStyle,
    tabs: Vec<(String, Content<'a>)>,
    on_change: Option<Box<dyn FnMut(&mut Ui, usize)>>,
}

impl<'a> Tabs<'a> {
    pub fn new(width: f32, height: f32) -> Self {
        Self {
            width,
            height,
            selected: 0,
            at: Vec2::ZERO,
            cursor: Cursor::Click,
            visible: true,
            style: TabsStyle::default(),
            tabs: Vec::new(),
            on_change: None,
        }
    }

    pub fn tab<F: FnOnce(&mut Ui) + 'a>(mut self, label: &str, content: F) -> Self {
        self.tabs.push((label.to_string(), Box::new(content)));
        self
    }

    pub fn selected(mut self, index: usize) -> Self {
        self.selected = index;
        self
    }

    pub fn at(mut self, offset: Vec2) -> Self {
        self.at = offset;
        self
    }

    pub fn change_cursor(mut self, cursor: Cursor) -> Self {
        self.cursor = cursor;
        self
    }

    pub fn visible(mut self, visible: bool) -> Self {
        self.visible = visible;
        self
    }

    pub fn style(mut self, style: TabsStyle) -> Self {
        self.style = style;
        self
    }

    pub fn on_change<F: FnMut(&mut Ui, usize) + 'static>(mut self, f: F) -> Self {
        self.on_change = Some(Box::new(f));
        self
    }

    fn frame(&self) -> Frame {
        Frame::new(
            Size::Px(self.width),
            Size::Px(self.height),
            Color::rgba(0, 0, 0, 0),
        )
        .visible(self.visible)
        .at(self.at)
    }

    pub fn build(self, ui: &mut Ui) -> TabsHandle {
        let root = ui.frame(self.frame());
        let Tabs {
            width,
            height,
            selected,
            style,
            tabs,
            on_change,
            cursor,
            ..
        } = self;

        let count = tabs.len();
        let mut heads = Vec::with_capacity(count);
        let mut labels = Vec::with_capacity(count);
        let mut pages = Vec::with_capacity(count);
        ui.child_of(root, |ui| {
            for (label, content) in tabs {
                let head = ui.frame(Frame::new(Size::Px(0.0), Size::Px(0.0), style.idle));
                ui.child_of(head, |ui| {
                    labels.push(ui.text(text::Text::new(
                        label,
                        Size::Px(0.0),
                        Size::Px(0.0),
                        style.font_size,
                        style.text,
                    )));
                });
                ui.change_cursor(head, cursor);
                heads.push(head);

                let page = ui.frame(Frame::new(
                    Size::Px(width),
                    Size::Px(0.0),
                    Color::rgba(0, 0, 0, 0),
                ));
                ui.child_of(page, content);
                pages.push(page);
            }
        });

        let handle = TabsHandle {
            root,
            parts: Rc::new(Parts {
                heads: heads.clone(),
                labels,
                pages,
                width,
                height,
            }),
            current: Rc::new(Cell::new(selected.min(count.saturating_sub(1)))),
            style: Rc::new(Cell::new(style)),
            on_change: Rc::new(RefCell::new(on_change)),
        };
        if count == 0 {
            return handle;
        }
        handle.apply(ui);

        for (i, head) in heads.into_iter().enumerate() {
            let (hover, leave, click) = (handle.clone(), handle.clone(), handle.clone());
            if let Some(f) = ui.frame_mut(head) {
                f.set_on_hover(move |_, (s, _)| {
                    if hover.current.get() != i {
                        s.color = hover.style.get().hover;
                    }
                });
                f.set_on_leave(move |_, (s, _)| {
                    if leave.current.get() != i {
                        s.color = leave.style.get().idle;
                    }
                });
                f.set_on_click(move |ui, _| {
                    if click.current.get() == i {
                        return;
                    }
                    click.select(ui, i);
                    let callback = click.on_change.borrow_mut().take();
                    if let Some(mut f) = callback {
                        f(ui, i);
                        click.on_change.borrow_mut().get_or_insert(f);
                    }
                });
            }
        }
        handle
    }
}
