use std::{
    cell::{Cell, RefCell},
    rc::Rc,
};

use crate::{
    Ui,
    elements::{NodeId, frame::Frame, text::Label},
    utils::{Color, Size, Vec2},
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
        }
    }
}

type Content<'a> = Box<dyn FnOnce(&mut Ui) + 'a>;
type Change = Box<dyn FnMut(&mut Ui, usize)>;

#[derive(Clone, Copy)]
pub struct TabsHandle {
    pub root: NodeId,
}

impl From<TabsHandle> for NodeId {
    fn from(handle: TabsHandle) -> NodeId {
        handle.root
    }
}

impl TabsHandle {
    pub fn rebuild(&self, ui: &mut Ui, widget: Tabs) {
        ui.replace_frame(self.root, widget.frame());
        ui.clear_children(self.root);
        widget.populate(ui, self.root);
    }
}

pub struct Tabs<'a> {
    width: f32,
    height: f32,
    selected: usize,
    at: Vec2,
    visible: bool,
    style: TabsStyle,
    tabs: Vec<(String, Content<'a>)>,
    on_change: Option<Change>,
}

impl<'a> Tabs<'a> {
    pub fn new(width: f32, height: f32) -> Self {
        Self {
            width,
            height,
            selected: 0,
            at: Vec2::ZERO,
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
        self.populate(ui, root);
        TabsHandle { root }
    }

    fn populate(self, ui: &mut Ui, root: NodeId) {
        let Tabs {
            width,
            height,
            selected,
            style,
            tabs,
            on_change,
            ..
        } = self;

        let count = tabs.len();
        if count == 0 {
            return;
        }
        let selected = selected.min(count - 1);

        let gaps = style.gap * (count - 1) as f32;
        let tab_w = (width - gaps) / count as f32;
        let line = style.font_size * 1.6;
        let page_h = (height - style.header_height).max(0.0);

        let mut heads = Vec::with_capacity(count);
        let mut labels = Vec::with_capacity(count);
        let mut pages = Vec::with_capacity(count);
        ui.child_of(root, |ui| {
            for (i, (label, content)) in tabs.into_iter().enumerate() {
                let on = i == selected;
                let head = ui.frame(
                    Frame::new(
                        Size::Px(tab_w),
                        Size::Px(style.header_height),
                        if on { style.active } else { style.idle },
                    )
                    .radius(style.radius)
                    .at(Vec2::new(i as f32 * (tab_w + style.gap), 0.0)),
                );
                ui.child_of(head, |ui| {
                    labels.push(
                        ui.text_label(
                            Label::new(
                                label,
                                Size::Fill,
                                Size::Px(line),
                                style.font_size,
                                if on { style.active_text } else { style.text },
                            )
                            .centered(true)
                            .at(Vec2::new(0.0, (style.header_height - line) / 2.0)),
                        ),
                    );
                });
                heads.push(head);

                let page = ui.frame(
                    Frame::new(Size::Px(width), Size::Px(page_h), Color::rgba(0, 0, 0, 0))
                        .visible(on)
                        .at(Vec2::new(0.0, style.header_height)),
                );
                ui.child_of(page, content);
                pages.push(page);
            }
        });

        let current = Rc::new(Cell::new(selected));
        let on_change = Rc::new(RefCell::new(on_change));
        let (heads, labels, pages) = (Rc::new(heads), Rc::new(labels), Rc::new(pages));

        for i in 0..count {
            let (hover_now, leave_now, click_now) =
                (current.clone(), current.clone(), current.clone());
            let (heads, labels, pages) = (heads.clone(), labels.clone(), pages.clone());
            let on_change = on_change.clone();
            let head = heads[i];

            if let Some(f) = ui.frame_mut(head) {
                f.set_on_hover(move |_, (s, _)| {
                    if hover_now.get() != i {
                        s.color = style.hover;
                    }
                });
                f.set_on_leave(move |_, (s, _)| {
                    if leave_now.get() != i {
                        s.color = style.idle;
                    }
                });
                f.set_on_click(move |ui, (own, _)| {
                    if click_now.get() == i {
                        return;
                    }
                    click_now.set(i);
                    for n in 0..count {
                        let on = n == i;
                        let color = if on { style.active } else { style.idle };
                        if on {
                            own.color = color;
                        } else if let Some(f) = ui.frame_mut(heads[n]) {
                            f.style.color = color;
                        }
                        if let Some(l) = ui.text_mut(labels[n]) {
                            l.style.color = if on { style.active_text } else { style.text };
                        }
                        if let Some(f) = ui.frame_mut(pages[n]) {
                            f.visible = on;
                        }
                    }
                    if let Some(f) = on_change.borrow_mut().as_mut() {
                        f(ui, i);
                    }
                });
            }
        }
    }
}
