use crate::colors;
use std::{cell::Cell, f32::consts::PI, rc::Rc, time::Duration};
use yoru::widgets::Widget;

use yoru_core::{
    NodeId, TaskId, Ui,
    raw_elements::{frame::Frame, text::RawText},
    utils::{Color, Cursor, Ease, Size, TextAlign, Vec2},
};

use crate::GlassStyle;

const HEIGHT: f32 = 48.0;
const PAD: f32 = 5.0;
const FONT_SIZE: f32 = 14.0;
const LINE_HEIGHT: f32 = 1.6;
const SLIDE: Duration = Duration::from_millis(320);
/// How much of the way it travels the lens stretches by.
const STRETCH: f32 = 0.35;

/// The left edge and width of the lens, `t` of the way from where it was to its new tab. It is
/// stretched on the way, and kept inside the bar.
pub(crate) fn lens(from: (f32, f32), to: f32, tab: f32, bar: f32, t: f32) -> (f32, f32) {
    let (center, width) = from;
    let stretch = (to - center).abs() * STRETCH * (PI * t).sin();
    let center = center + (to - center) * t;
    let width = width + (tab - width) * t + stretch;
    let left = (center - width / 2.0).max(PAD);
    let right = (center + width / 2.0).min(bar - PAD);
    (left, right - left)
}

/// Reads and changes a built `GlassTabBar`.
#[derive(Clone)]
pub struct GlassTabBarHandle {
    pub root: NodeId,
    lens: NodeId,
    pub(crate) tabs: Rc<[NodeId]>,
    tab_width: f32,
    selected: Rc<Cell<usize>>,
    task: Rc<Cell<Option<TaskId>>>,
}

impl GlassTabBarHandle {
    pub fn selected(&self) -> usize {
        self.selected.get()
    }

    /// Slides to a tab. It does not call `on_change`, and a tab that is not there is ignored.
    pub fn select(&self, ui: &mut Ui, index: usize) {
        if index >= self.tabs.len() || self.selected.replace(index) == index {
            return;
        }
        if let Some(task) = self.task.take() {
            ui.cancel(task);
        }
        let Some(from) = ui.frame_mut(self.lens).map(|lens| {
            let Size::Px(width) = lens.geometry.width else {
                return (0.0, self.tab_width);
            };
            (lens.geometry.offset.x() + width / 2.0, width)
        }) else {
            return;
        };
        let tab = self.tab_width;
        let to = PAD + (index as f32 + 0.5) * tab;
        let bar = tab * self.tabs.len() as f32 + 2.0 * PAD;
        let task = ui.animate(self.lens, SLIDE, Ease::InOut, move |ui, id, t| {
            if let Some(mut frame) = ui.frame_mut(id) {
                let (left, width) = lens(from, to, tab, bar, t);
                frame.geometry.offset = Vec2::new(left, PAD);
                frame.geometry.width = Size::Px(width);
            }
        });
        self.task.set(Some(task));
    }
}

/// A glass bar of tabs, with a highlight that stretches as it slides to the chosen one.
///
/// ```
/// # use yoru_glass::GlassTabBar;
/// # fn demo(ui: &mut yoru_core::Ui) {
/// GlassTabBar::new(["Home", "Search", "Library"], 96.0)
///     .on_change(|_, index| println!("{index}"))
///     .build(ui);
/// # }
/// ```
pub struct GlassTabBar {
    titles: Vec<String>,
    tab_width: f32,
    selected: usize,
    at: Vec2,
    style: GlassStyle,
    on_change: Option<Box<dyn FnMut(&mut Ui, usize)>>,
}

impl GlassTabBar {
    pub fn new<T: Into<String>>(titles: impl IntoIterator<Item = T>, tab_width: f32) -> Self {
        Self {
            titles: titles.into_iter().map(Into::into).collect(),
            tab_width,
            selected: 0,
            at: Vec2::ZERO,
            style: GlassStyle::of(Widget::Tabs),
            on_change: None,
        }
    }

    pub fn selected(mut self, index: usize) -> Self {
        self.selected = index;
        self
    }

    pub fn at(mut self, offset: impl Into<Vec2>) -> Self {
        self.at = offset.into();
        self
    }

    pub fn style(mut self, style: GlassStyle) -> Self {
        self.style = style;
        self
    }

    pub fn on_change(mut self, f: impl FnMut(&mut Ui, usize) + 'static) -> Self {
        self.on_change = Some(Box::new(f));
        self
    }

    pub fn build(self, ui: &mut Ui) -> GlassTabBarHandle {
        let tab = self.tab_width;
        let count = self.titles.len();
        let selected = self.selected.min(count.saturating_sub(1));
        let style = GlassStyle {
            radius: (HEIGHT / 2.0) as u32,
            ..self.style
        };
        let bar = Size::Px(tab * count as f32 + 2.0 * PAD);
        let root = ui.frame(style.frame(bar, Size::Px(HEIGHT)).at(self.at));
        crate::colors::ringed(ui, root);

        let inner = HEIGHT - 2.0 * PAD;
        let shown = if count == 0 { 0.0 } else { tab };
        let highlight = Frame::new(
            Size::Px(shown),
            Size::Px(inner),
            colors::highlight(Widget::Tabs, 50),
        )
        .radius((inner / 2.0) as u32)
        .at(Vec2::new(PAD + selected as f32 * tab, PAD));

        let line = FONT_SIZE * LINE_HEIGHT;
        let mut lens_id = root;
        let mut tabs = Vec::with_capacity(count);
        ui.child_of(root, |ui| {
            // added first, so it is under the tabs
            lens_id = ui.frame(highlight);
            for (index, title) in self.titles.into_iter().enumerate() {
                let mut frame = Frame::new(Size::Px(tab), Size::Px(inner), Color::TRANSPARENT)
                    .at(Vec2::new(PAD + index as f32 * tab, PAD));
                frame.cursor = Some(Cursor::Click);
                let id = ui.frame(frame);
                let mut label = RawText::new(
                    title,
                    Size::Px(tab),
                    Size::Px(line),
                    FONT_SIZE,
                    colors::text(Widget::Tabs),
                )
                .at(Vec2::new(0.0, (inner - line) / 2.0));
                label.style.line_height = LINE_HEIGHT;
                label.align = TextAlign::Center;
                ui.child_of(id, |ui| {
                    ui.text(label);
                });
                tabs.push(id);
            }
        });

        let handle = GlassTabBarHandle {
            root,
            lens: lens_id,
            tabs: tabs.into(),
            tab_width: tab,
            selected: Rc::new(Cell::new(selected)),
            task: Rc::default(),
        };
        let on_change = Rc::new(Cell::new(self.on_change));
        for (index, &id) in handle.tabs.iter().enumerate() {
            let (handle, on_change) = (handle.clone(), on_change.clone());
            if let Some(mut frame) = ui.frame_mut(id) {
                frame.set_on_click(move |ui, _| {
                    if handle.selected() == index {
                        return;
                    }
                    handle.select(ui, index);
                    if let Some(mut f) = on_change.take() {
                        f(ui, index);
                        on_change.set(Some(f));
                    }
                });
            }
        }
        handle
    }
}
