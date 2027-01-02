use crate::common::time;
use crate::common::{Callback, Place};
use std::{cell::Cell, f32::consts::PI, rc::Rc, time::Duration};
use yoru::__private::Motion;
use yoru::widgets::Widget;
use yoru_core::TextHandle;

use yoru_core::{
    FrameHandle, TaskId, Ui,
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
    motion: Motion,
    /// The frame of the whole widget.
    pub root: FrameHandle,
    lens: FrameHandle,
    pub(crate) tabs: Rc<[FrameHandle]>,
    labels: Rc<[TextHandle]>,
    tab_width: f32,
    selected: Rc<Cell<usize>>,
    task: Rc<Cell<Option<TaskId>>>,
    on_change: Callback<usize>,
}

impl GlassTabBarHandle {
    /// The index of the chosen tab.
    pub fn selected(&self) -> usize {
        self.selected.get()
    }

    /// The look of the bar, which stays a pill, of the highlight and of the titles.
    pub fn set_style(&self, ui: &mut Ui, style: GlassStyle) {
        let radius = (HEIGHT / 2.0) as u32;
        GlassStyle { radius, ..style }.restyle(ui, self.root);
        if let Some(mut lens) = self.lens.get_mut(ui) {
            lens.style.color = style.highlight_or(Widget::Tabs, 50);
        }
        for label in self.labels.iter() {
            if let Some(mut label) = label.get_mut(ui) {
                label.style.color = style.text_or(Widget::Tabs);
            }
        }
    }

    /// Replaces what `on_change` runs.
    pub fn set_on_change(&self, f: impl FnMut(&mut Ui, usize) + 'static) {
        self.on_change.set(f);
    }

    /// Renames a tab. One that is not there is ignored.
    pub fn set_label(&self, ui: &mut Ui, index: usize, label: &str) {
        if let Some(text) = self.labels.get(index) {
            if let Some(mut element) = text.get_mut(ui) {
                element.text = label.to_string().into();
            }
        }
    }

    /// Slides to a tab. It does not call `on_change`, and a tab that is not there is ignored.
    pub fn select(&self, ui: &mut Ui, index: usize) {
        if index >= self.tabs.len() || self.selected.replace(index) == index {
            return;
        }
        if let Some(task) = self.task.take() {
            let _ = ui.cancel(task);
        }
        let Some(from) = self.lens.get_mut(ui).map(|lens| {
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
        let highlight = self.lens;
        let task = self.lens.animate(
            ui,
            time(self.motion, SLIDE),
            Ease::InOut,
            move |ui, _, t| {
                if let Some(mut frame) = highlight.get_mut(ui) {
                    let (left, width) = lens(from, to, tab, bar, t);
                    frame.geometry.offset = Vec2::new(left, PAD);
                    frame.geometry.width = Size::Px(width);
                }
            },
        );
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
    motion: Motion,
    titles: Vec<String>,
    tab_width: f32,
    selected: usize,
    place: Place,
    style: GlassStyle,
    on_change: Option<Box<dyn FnMut(&mut Ui, usize)>>,
}

impl GlassTabBar {
    animated_builder!();

    /// A bar with a tab per title, each `tab_width` wide. The first starts chosen.
    pub fn new<T: Into<String>>(titles: impl IntoIterator<Item = T>, tab_width: f32) -> Self {
        Self {
            motion: Motion::default(),
            titles: titles.into_iter().map(Into::into).collect(),
            tab_width,
            selected: 0,
            place: Place::default(),
            style: GlassStyle::of(Widget::Tabs),
            on_change: None,
        }
    }

    /// The tab that starts chosen, by index.
    pub fn selected(mut self, index: usize) -> Self {
        self.selected = index;
        self
    }

    placement_builders!();

    /// What this one looks like, instead of the glass of the theme.
    pub fn style(mut self, style: GlassStyle) -> Self {
        self.style = style;
        self
    }

    /// Runs with the index when the user chooses another tab.
    pub fn on_change(mut self, f: impl FnMut(&mut Ui, usize) + 'static) -> Self {
        self.on_change = Some(Box::new(f));
        self
    }

    /// Adds the tab bar to `ui`.
    pub fn build(self, ui: &mut Ui) -> GlassTabBarHandle {
        let tab = self.tab_width;
        let count = self.titles.len();
        let selected = self.selected.min(count.saturating_sub(1));
        let style = GlassStyle {
            radius: (HEIGHT / 2.0) as u32,
            ..self.style
        };
        let bar = Size::Px(tab * count as f32 + 2.0 * PAD);
        let root = ui.frame(style.frame(bar, Size::Px(HEIGHT)));
        crate::colors::ringed(ui, root.into());
        self.place.apply(ui, root);

        let inner = HEIGHT - 2.0 * PAD;
        let shown = if count == 0 { 0.0 } else { tab };
        let highlight = Frame::new(
            Size::Px(shown),
            Size::Px(inner),
            style.highlight_or(Widget::Tabs, 50),
        )
        .radius((inner / 2.0) as u32)
        .at(Vec2::new(PAD + selected as f32 * tab, PAD));

        let line = FONT_SIZE * LINE_HEIGHT;
        let mut lens_id = root;
        let mut tabs: Vec<FrameHandle> = Vec::with_capacity(count);
        let mut labels: Vec<TextHandle> = Vec::with_capacity(count);
        root.add(ui, |ui| {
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
                    style.text_or(Widget::Tabs),
                )
                .at(Vec2::new(0.0, (inner - line) / 2.0));
                label.style.line_height = LINE_HEIGHT;
                label.align = TextAlign::Center;
                id.add(ui, |ui| {
                    labels.push(ui.text(label));
                });
                tabs.push(id);
            }
        });

        let handle = GlassTabBarHandle {
            motion: self.motion,
            root: root,
            lens: lens_id,
            tabs: tabs.into(),
            labels: labels.into(),
            tab_width: tab,
            selected: Rc::new(Cell::new(selected)),
            task: Rc::default(),
            on_change: Callback::new(self.on_change),
        };
        for (index, &id) in handle.tabs.iter().enumerate() {
            let handle = handle.clone();
            if let Some(mut element) = id.get_mut(ui) {
                element.set_on_click(move |ui, _| {
                    if handle.selected() == index {
                        return;
                    }
                    handle.select(ui, index);
                    handle.on_change.call(ui, index);
                });
            }
        }
        handle
    }
}

handle_methods!(GlassTabBarHandle);

/// Between the bar and the page under it.
const PAGE_GAP: f32 = 8.0;

/// Reads and changes a built `GlassTabs`.
#[derive(Clone)]
pub struct GlassTabsHandle {
    /// The frame of the whole widget. It holds the bar and the pages.
    pub root: FrameHandle,
    pub(crate) bar: GlassTabBarHandle,
    pages: Rc<[FrameHandle]>,
    on_change: Callback<usize>,
}

impl GlassTabsHandle {
    /// The index of the page shown.
    pub fn selected(&self) -> usize {
        self.bar.selected()
    }

    /// The frame that holds the content of a tab.
    pub fn page(&self, index: usize) -> Option<FrameHandle> {
        self.pages.get(index).copied()
    }

    /// Does not call `on_change`, and a tab that is not there is ignored.
    pub fn select(&self, ui: &mut Ui, index: usize) {
        self.bar.select(ui, index);
        self.show(ui);
    }

    /// Renames a tab. One that is not there is ignored.
    pub fn set_label(&self, ui: &mut Ui, index: usize, label: &str) {
        self.bar.set_label(ui, index, label);
    }

    /// The look of the bar.
    pub fn set_style(&self, ui: &mut Ui, style: GlassStyle) {
        self.bar.set_style(ui, style);
    }

    /// Replaces what `on_change` runs.
    pub fn set_on_change(&self, f: impl FnMut(&mut Ui, usize) + 'static) {
        self.on_change.set(f);
    }

    /// Only the page of the selected tab is seen.
    fn show(&self, ui: &mut Ui) {
        show_page(ui, &self.pages, self.selected());
    }
}

fn show_page(ui: &mut Ui, pages: &[FrameHandle], selected: usize) {
    for (index, &page) in pages.iter().enumerate() {
        if let Some(mut element) = page.get_mut(ui) {
            element.visible = index == selected;
        }
    }
}

type Content<'a> = Box<dyn FnOnce(&mut Ui) + 'a>;

/// A `GlassTabBar` with a page under it for each tab. A page keeps its state while it is not seen.
///
/// ```
/// # use yoru_glass::GlassTabs;
/// # fn demo(ui: &mut yoru_core::Ui) {
/// GlassTabs::new(320.0, 240.0)
///     .tab("Home", |_| {})
///     .tab("Library", |_| {})
///     .build(ui);
/// # }
/// ```
pub struct GlassTabs<'a> {
    motion: Motion,
    width: f32,
    height: f32,
    tabs: Vec<(String, Content<'a>)>,
    selected: usize,
    place: Place,
    style: Option<GlassStyle>,
    on_change: Option<Box<dyn FnMut(&mut Ui, usize)>>,
}

impl<'a> GlassTabs<'a> {
    animated_builder!();

    /// The size of the bar and the pages together.
    pub fn new(width: f32, height: f32) -> Self {
        Self {
            motion: Motion::default(),
            width,
            height,
            tabs: Vec::new(),
            selected: 0,
            place: Place::default(),
            style: None,
            on_change: None,
        }
    }

    style_builder!(
        /// The look of the bar.
    );

    /// `content` adds what goes on the page.
    pub fn tab(mut self, title: impl Into<String>, content: impl FnOnce(&mut Ui) + 'a) -> Self {
        self.tabs.push((title.into(), Box::new(content)));
        self
    }

    /// The page shown at first, by index.
    pub fn selected(mut self, index: usize) -> Self {
        self.selected = index;
        self
    }

    placement_builders!();

    /// Called when the user picks another tab.
    pub fn on_change(mut self, f: impl FnMut(&mut Ui, usize) + 'static) -> Self {
        self.on_change = Some(Box::new(f));
        self
    }

    /// Adds the tabs and their pages to `ui`.
    pub fn build(self, ui: &mut Ui) -> GlassTabsHandle {
        let (titles, contents): (Vec<_>, Vec<_>) = self.tabs.into_iter().unzip();
        let tab_width = (self.width - 2.0 * PAD) / titles.len().max(1) as f32;
        let root = ui.frame(Frame::new(
            Size::Px(self.width),
            Size::Px(self.height),
            Color::TRANSPARENT,
        ));
        self.place.apply(ui, root);

        let page_height = (self.height - HEIGHT - PAGE_GAP).max(0.0);
        let (mut bar, mut pages) = (None, Vec::<FrameHandle>::with_capacity(contents.len()));
        root.add(ui, |ui| {
            let mut built = GlassTabBar::new(titles, tab_width).selected(self.selected);
            built.motion = self.motion;
            if let Some(style) = self.style {
                built = built.style(style);
            }
            bar = Some(built.build(ui));
            for content in contents {
                let page = ui.frame(
                    Frame::new(
                        Size::Px(self.width),
                        Size::Px(page_height),
                        Color::TRANSPARENT,
                    )
                    .at(Vec2::new(0.0, HEIGHT + PAGE_GAP)),
                );
                page.add(ui, content);
                pages.push(page);
            }
        });

        let handle = GlassTabsHandle {
            root: root,
            bar: bar.expect("the bar is built with its parent"),
            pages: pages.into(),
            on_change: Callback::new(self.on_change),
        };
        handle.show(ui);
        // not the whole handle, which holds the bar that holds this
        let (pages, on_change) = (handle.pages.clone(), handle.on_change.clone());
        handle.bar.set_on_change(move |ui, index| {
            show_page(ui, &pages, index);
            on_change.call(ui, index);
        });
        handle
    }
}

handle_methods!(GlassTabsHandle);
