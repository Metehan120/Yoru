use crate::widgets::motion::Motion;
use std::{cell::Cell, rc::Rc};

use crate::widgets::theme::{Widget, WidgetColor};
use crate::{
    FrameHandle, TextHandle, Ui,
    raw_elements::{frame::Frame, text},
    utils::{Color, Cursor, Font, Size, TextAlign, Vec2},
    widgets::common::{Callback, LINE_HEIGHT, Placement, glass, line_height, part},
};

/// Colors and sizes of the headers of `Tabs`.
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
            idle: WidgetColor::Surface.of(Widget::Tabs, Color::hex(0x22242C)),
            hover: WidgetColor::SurfaceHover.of(Widget::Tabs, Color::hex(0x2B2E38)),
            active: Widget::Tabs.accent(),
            text: WidgetColor::Faint.of(Widget::Tabs, Color::hex(0x9A9DAA)),
            active_text: Widget::Tabs.on_accent(),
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
struct Parts {
    heads: Vec<FrameHandle>,
    labels: Vec<TextHandle>,
    pages: Vec<FrameHandle>,
    width: f32,
    height: f32,
}

/// Reads and changes built `Tabs`.
#[derive(Clone)]
pub struct TabsHandle {
    motion: Motion,
    pub root: FrameHandle,
    parts: Rc<Parts>,
    current: Rc<Cell<usize>>,
    style: Rc<Cell<TabsStyle>>,
    on_change: Callback<usize>,
}

handle_methods!(TabsHandle);

impl TabsHandle {
    pub fn selected(&self) -> usize {
        self.current.get()
    }

    /// The node holding a tab's content, to add to it later.
    ///
    /// ```
    /// # use yoru::{widgets::{Tabs, Text}};
    /// # fn demo(ui: &mut yoru::Ui) {
    /// let tabs = Tabs::new(320.0, 36.0).tab("Log", |_| {}).build(ui);
    /// if let Some(page) = tabs.page(0) {
    ///     ui.child_of(page, |ui| {
    ///         Text::new("added later").build(ui);
    ///     });
    /// }
    /// # }
    /// ```
    pub fn page(&self, index: usize) -> Option<FrameHandle> {
        self.parts.pages.get(index).copied()
    }

    /// Does not call `on_change`. An index out of range does nothing.
    pub fn select(&self, ui: &mut Ui, index: usize) {
        if index >= self.parts.pages.len() {
            return;
        }
        let before = self.current.replace(index);
        if before == index {
            return self.apply(ui);
        }
        let heads = [before, index].map(|n| self.parts.heads[n]);
        let from = heads.map(|head| head.get_mut(ui).map(|f| f.style.color));
        self.apply(ui);
        let style = self.style.get();
        for (head, (from, to)) in heads
            .into_iter()
            .zip(from.into_iter().zip([style.idle, style.active]))
        {
            if let Some(from) = from {
                self.motion.fade_from(ui, head, from, to);
            }
        }
        // in from the side the tab is on
        let side = if index > before { 12.0 } else { -12.0 };
        let page = self.parts.pages[index];
        let at = Vec2::new(0.0, style.header_height);
        self.motion.slide(ui, page, at, Vec2::new(side, 0.0));
    }

    pub fn set_label(&self, ui: &mut Ui, index: usize, text: &str) {
        if let Some(&label) = self.parts.labels.get(index) {
            if let Some(mut element) = label.get_mut(ui) {
                element.text = text.to_string().into();
            }
        }
    }

    pub fn set_style(&self, ui: &mut Ui, style: TabsStyle) {
        self.style.set(style);
        self.apply(ui);
    }

    pub fn change_cursor(&self, ui: &mut Ui, cursor: Cursor) {
        for &head in &self.parts.heads {
            let _ = head.set_cursor(ui, cursor);
        }
    }

    /// Replaces the handler:
    ///
    /// ```
    /// # use yoru::{widgets::Tabs};
    /// # fn demo(ui: &mut yoru::Ui) {
    /// let tabs = Tabs::new(320.0, 36.0).tab("A", |_| {}).tab("B", |_| {}).build(ui);
    /// tabs.set_on_change(|_, index| println!("tab {index}"));
    /// # }
    /// ```
    pub fn set_on_change<F: FnMut(&mut Ui, usize) + 'static>(&self, mut f: F) {
        self.on_change.set(move |ui, &value| f(ui, value));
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
        let gaps = style.gap * count.saturating_sub(1) as f32;
        let tab_w = (width - gaps) / count as f32;
        let line = line_height(style.font_size);
        let page_h = (height - style.header_height).max(0.0);

        for n in 0..count {
            let on = n == self.current.get();
            if let Some(mut f) = heads[n].get_mut(ui) {
                f.style.color = if on { style.active } else { style.idle };
                f.style.radius = style.radius.into();
                f.geometry.width = Size::Px(tab_w);
                f.geometry.height = Size::Px(style.header_height);
                f.geometry.offset = Vec2::new(n as f32 * (tab_w + style.gap), 0.0);
            }
            if let Some(mut l) = labels[n].get_mut(ui) {
                l.style.color = if on { style.active_text } else { style.text };
                l.style.font_size = style.font_size;
                l.style.line_height = LINE_HEIGHT;
                l.style.font = style.font;
                l.align = style.align;
                l.geometry.width = Size::Px((tab_w - 2.0 * style.padding).max(0.0));
                l.geometry.height = Size::Px(line);
                l.geometry.offset = Vec2::new(style.padding, (style.header_height - line) / 2.0);
            }
            if let Some(mut f) = pages[n].get_mut(ui) {
                f.visible = on;
                f.geometry.height = Size::Px(page_h);
                f.geometry.offset = Vec2::new(0.0, style.header_height);
            }
        }
    }
}

/// Headers in a row, showing the content of the selected one.
///
/// ```
/// # use yoru::{widgets::{Tabs, Text}};
/// # fn demo(ui: &mut yoru::Ui) {
/// let tabs = Tabs::new(320.0, 36.0)
///     .tab("General", |ui| {
///         Text::new("General settings").build(ui);
///     })
///     .tab("About", |ui| {
///         Text::new("Yoru").build(ui);
///     })
///     .on_change(|_, index| println!("tab {index}"))
///     .build(ui);
///
/// tabs.select(ui, 1);
/// # }
/// ```
pub struct Tabs<'a> {
    motion: Motion,
    width: f32,
    height: f32,
    selected: usize,
    style: TabsStyle,
    tabs: Vec<(String, Content<'a>)>,
    on_change: Option<Box<dyn FnMut(&mut Ui, usize)>>,
    placement: Placement,
}

impl<'a> Tabs<'a> {
    /// `height` includes the headers.
    pub fn new(width: f32, height: f32) -> Self {
        Self {
            width,
            height,
            selected: 0,
            motion: Motion::default(),
            placement: Placement::new(Some(Cursor::Click)),
            style: TabsStyle::default(),
            tabs: Vec::new(),
            on_change: None,
        }
    }

    /// Adds a tab. `content` builds its page, once, in `build`.
    pub fn tab<F: FnOnce(&mut Ui) + 'a>(mut self, label: &str, content: F) -> Self {
        self.tabs.push((label.to_string(), Box::new(content)));
        self
    }

    pub fn selected(mut self, index: usize) -> Self {
        self.selected = index;
        self
    }

    placement_builders!();

    animated_builder!(motion);

    backdrop_builder!("the headers", placement.backdrop);

    pub fn style(mut self, style: TabsStyle) -> Self {
        self.style = style;
        self
    }

    /// ```
    /// # use yoru::{widgets::Tabs};
    /// # fn demo(ui: &mut yoru::Ui) {
    /// Tabs::new(320.0, 36.0)
    ///     .tab("All", |_| {})
    ///     .tab("Done", |_| {})
    ///     .on_change(|_, index| println!("filter {index}"))
    ///     .build(ui);
    /// # }
    /// ```
    pub fn on_change<F: FnMut(&mut Ui, usize) + 'static>(mut self, f: F) -> Self {
        self.on_change = Some(Box::new(f));
        self
    }

    fn frame(&self) -> Frame {
        Placement {
            cursor: None,
            backdrop: None,
            ..self.placement.clone()
        }
        .frame(
            Size::Px(self.width),
            Size::Px(self.height),
            Color::TRANSPARENT,
        )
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
            placement,
            motion,
            ..
        } = self;

        let count = tabs.len();
        let mut heads: Vec<FrameHandle> = Vec::with_capacity(count);
        let mut labels: Vec<TextHandle> = Vec::with_capacity(count);
        let mut pages: Vec<FrameHandle> = Vec::with_capacity(count);
        root.add(ui, |ui| {
            for (label, content) in tabs {
                let head = ui.frame(glass(part(style.idle), placement.backdrop));
                head.add(ui, |ui| {
                    labels.push(ui.text(text::RawText::new(
                        label,
                        Size::Px(0.0),
                        Size::Px(0.0),
                        style.font_size,
                        style.text,
                    )));
                });
                if let Some(cursor) = placement.cursor {
                    let _ = head.set_cursor(ui, cursor);
                }
                heads.push(head);

                let page = ui.frame(Frame::new(
                    Size::Px(width),
                    Size::Px(0.0),
                    Color::TRANSPARENT,
                ));
                page.add(ui, content);
                pages.push(page);
            }
        });

        let handle = TabsHandle {
            root: root,
            parts: Rc::new(Parts {
                heads: heads.clone(),
                labels,
                pages,
                width,
                height,
            }),
            motion,
            current: Rc::new(Cell::new(selected.min(count.saturating_sub(1)))),
            style: Rc::new(Cell::new(style)),
            on_change: Callback::default(),
        };
        if let Some(mut f) = on_change {
            handle.on_change.set(move |ui, &value| f(ui, value));
        }
        if count == 0 {
            return handle;
        }
        handle.apply(ui);

        for (i, head) in heads.into_iter().enumerate() {
            let (hover, leave, click) = (handle.clone(), handle.clone(), handle.clone());
            if let Some(mut f) = head.get_mut(ui) {
                f.set_on_hover(move |ui, _| {
                    if hover.current.get() != i {
                        motion.fade(ui, head, hover.style.get().hover);
                    }
                });
                f.set_on_leave(move |ui, _| {
                    if leave.current.get() != i {
                        motion.fade(ui, head, leave.style.get().idle);
                    }
                });
                f.set_on_click(move |ui, _| {
                    if click.current.get() == i {
                        return;
                    }
                    click.select(ui, i);
                    click.on_change.call(ui, &i);
                });
            }
        }
        handle
    }
}
