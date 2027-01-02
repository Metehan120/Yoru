//! Apple's "Liquid Glass" look out of nothing but Yoru's own elements: frames with a `Backdrop`,
//! and springs. Whatever is under a piece of glass bends, texts and other glass included.
//!
//! Drag the lens in the tab bar and the loose one, pinch the loose one, open the search and the
//! menu, and move the slider. "Slow motion" in the menu shows what the springs do.

mod glass;
mod scene;
mod spring;
#[cfg(test)]
mod test;

use std::{
    cell::RefCell,
    rc::Rc,
    sync::Arc,
    time::{Duration, Instant},
};

use yoru::{
    App, FrameHandle, TextHandle, Ui,
    input::{ElementState, Key, MouseButton, MouseEvent, MouseKind, NamedKey},
    raw_elements::frame::Frame,
    utils::{Backdrop, Color, Ease, Icon, Size, TextAlign, Vec2},
    widgets::{Image, Text, TextInput, TextInputHandle, TextInputStyle},
};

use glass::{Glass, Optics, Shape};
use scene::{COLUMNS, PAGE, PAGES, ROWS};
use spring::Spring;

const AMBER: Color = Color::hex(0xFFB454);
const TABS: [(&str, Icon); PAGES] = [
    ("Dusk", Icon::Moon),
    ("Aurora", Icon::Star),
    ("Ember", Icon::Sun),
    ("Ocean", Icon::Globe),
];
const MENU: [(&str, Icon); 4] = [
    ("Loose lens", Icon::ZoomIn),
    ("Slow motion", Icon::Clock),
    ("Clear glass", Icon::Eye),
    ("Frosted glass", Icon::Snowflake),
];

/// The names of the cards are made of one of each.
const FIRST_WORDS: [&str; 7] = [
    "Quiet", "Paper", "Late", "Salt", "Northern", "Slow", "Velvet",
];
const LAST_WORDS: [&str; 5] = ["harbor", "moon", "summer", "echoes", "rivers"];

const TAB: f32 = 90.0;
const BAR: f32 = 64.0;
const PAD: f32 = 5.0;
const GAP: f32 = 12.0;
/// The tab bar and the search next to it, which share this width however it is split.
const DOCK: f32 = TAB * TABS.len() as f32 + 2.0 * PAD + GAP + BAR;
const MENU_SIZE: Vec2 = Vec2::new(216.0, 4.0 * 44.0 + 20.0);
const SLIDER: Vec2 = Vec2::new(270.0, 52.0);
const LOUPE: f32 = 66.0;

#[derive(Clone, Copy, PartialEq)]
enum Grab {
    /// The lens in the tab bar.
    Tab,
    Knob,
    /// The loose lens, and where on it.
    Loupe(Vec2),
    /// Waits for the release: the search button, the bar while searching, the menu button, a row.
    Search,
    Bar,
    Menu,
    Row(usize),
    /// Somewhere else, which closes the menu.
    Outside,
}

/// The elements.
struct View {
    scene: FrameHandle,
    /// All pages, which move inside of `scene`, and the texts on them with their places.
    pages: FrameHandle,
    titles: Vec<(TextHandle, Vec2, f32)>,
    bar: Glass,
    search: Glass,
    menu: Glass,
    slider: Glass,
    loupe: Glass,
    lens: Glass,
    knob: Glass,
    track: [FrameHandle; 2],
    frost_label: TextHandle,
    tabs: [[TextHandle; 2]; TABS.len()],
    search_icon: TextHandle,
    input: TextInputHandle,
    menu_icon: TextHandle,
    rows: [[TextHandle; 2]; MENU.len()],
    highlight: FrameHandle,
}

struct Glasses {
    view: View,
    window: Vec2,
    pointer: Vec2,
    grab: Option<Grab>,
    tab: usize,
    slow: bool,
    loupe_shown: bool,
    /// Whether frames are being asked for.
    running: bool,
    last: Instant,

    page: Spring,
    scroll: f32,
    /// The lens: where its middle is in the bar, and how far it is lifted off it.
    lens: Spring,
    lift: Spring,
    /// How far the search and the menu are open.
    search: Spring,
    menu: Spring,
    frost: Spring,
    knob: Spring,
    loupe: [Spring; 2],
    loupe_size: Spring,
    zoom: Spring,
    /// How far the bar, the search and the menu are pushed in.
    pressed: [Spring; 3],
    light: Spring,
}

fn mix(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}

/// `t` as a share of the way from `from` to `to`.
fn part(t: f32, from: f32, to: f32) -> f32 {
    ((t - from) / (to - from)).clamp(0.0, 1.0)
}

fn faded(color: Color, alpha: f32) -> Color {
    let [r, g, b, a] = color.get_color().map(|v| (v * 255.0) as u8);
    Color::rgba(r, g, b, (f32::from(a) * alpha.clamp(0.0, 1.0)) as u8)
}

/// Where a tab's middle is, from the left end of the bar.
fn tab_center(tab: usize) -> f32 {
    PAD + TAB * (tab as f32 + 0.5)
}

impl Glasses {
    fn new(ui: &mut Ui, scene: FrameHandle) -> Self {
        let window = ui.window_size();
        let written = |ui: &mut Ui, text: Text, layer: u16| {
            let id = text.selectable(false).block_under(false).build(ui);
            if let Some(mut text) = ui.text_mut(id) {
                text.geometry.layer = layer;
            }
            id
        };
        let icon = |ui: &mut Ui, icon, layer| written(ui, Text::icon(icon, 22.0), layer);
        let label = |ui: &mut Ui, text: &str, size, layer| {
            written(ui, Text::new(text).font_size(size), layer)
        };
        let line = |ui: &mut Ui, color, layer| {
            let mut rect = Frame::new(Size::Px(0.0), Size::Px(0.0), color).circle();
            rect.geometry.layer = layer;
            ui.frame(rect.block_under(false))
        };

        let picture = Arc::new(scene::picture());
        let (width, height) = (PAGE.x() as u32 * PAGES as u32, PAGE.y() as u32);
        let mut pages = scene;
        let mut titles = Vec::new();
        ui.child_of(scene, |ui| {
            pages = Image::new(picture, width, height)
                .block_under(false)
                .build(ui);
            ui.child_of(pages, |ui| {
                for i in 0..PAGES * ROWS * COLUMNS {
                    let (page, card) = (i / (ROWS * COLUMNS), i % (ROWS * COLUMNS));
                    let left = Vec2::new(page as f32 * PAGE.x(), 0.0);
                    let at = left + scene::title_at(card / COLUMNS, card % COLUMNS);
                    let (first, last) = (FIRST_WORDS[i * 3 % 7], LAST_WORDS[i * 2 % 5]);
                    let name = Text::new(&format!("{first} {last}")).bold();
                    let more = Text::new(&format!("{} songs", 8 + i * 5 % 23))
                        .color(Color::rgba(255, 255, 255, 170));
                    for (text, down, size) in [(name, 0.0, 17.0), (more, 23.0, 14.0)] {
                        let text = text.selectable(false).block_under(false).build(ui);
                        titles.push((text, at + Vec2::new(0.0, down), size));
                    }
                }
            });
        });

        // each piece bends what is in the layers below it, so the loose lens is above everything
        let loupe = Glass::new(ui, 30);
        let (bar, search, slider) = (Glass::new(ui, 6), Glass::new(ui, 6), Glass::new(ui, 6));
        let track = [
            line(ui, Color::rgba(255, 255, 255, 70), 8),
            line(ui, AMBER, 9),
        ];
        let (lens, knob) = (Glass::new(ui, 10), Glass::new(ui, 10));
        let menu = Glass::new(ui, 20);
        let highlight = line(ui, Color::rgba(255, 255, 255, 36), 22);
        if let Some(mut frame) = ui.frame_mut(highlight) {
            frame.geometry.width = Size::Px(MENU_SIZE.x() - 16.0);
            frame.geometry.height = Size::Px(42.0);
        }

        let style = TextInputStyle {
            background: Color::TRANSPARENT,
            border_color: Color::TRANSPARENT,
            border_width: 0.0,
            focus: Color::TRANSPARENT,
            focus_width: 0.0,
            placeholder: Color::rgba(255, 255, 255, 170),
            caret: AMBER,
            height: 40.0,
            padding: 4.0,
            font_size: 16.0,
            ..Default::default()
        };
        let input = TextInput::new(200.0)
            .placeholder("Dusk, Aurora, Ember, Ocean")
            .style(style)
            .visible(false)
            .build(ui);
        if let Some(mut frame) = ui.frame_mut(input.root) {
            frame.geometry.layer = 14;
        }

        let view = View {
            scene,
            pages,
            titles,
            tabs: TABS.map(|(name, i)| [icon(ui, i, 8), label(ui, name, 11.5, 8)]),
            search_icon: icon(ui, Icon::Search, 14),
            menu_icon: icon(ui, Icon::SlidersHorizontal, 24),
            rows: MENU.map(|(name, i)| [icon(ui, i, 24), label(ui, name, 15.0, 24)]),
            frost_label: label(ui, "Frost", 14.5, 14),
            bar,
            search,
            menu,
            slider,
            loupe,
            lens,
            knob,
            track,
            input,
            highlight,
        };
        for [_, name] in view.tabs {
            if let Some(mut text) = ui.text_mut(name) {
                text.align = TextAlign::Center;
            }
        }

        Self {
            view,
            window,
            pointer: Vec2::splat(-1.0),
            grab: None,
            tab: 0,
            slow: false,
            loupe_shown: true,
            running: false,
            last: Instant::now(),
            page: Spring::quick(0.0),
            scroll: 0.0,
            lens: Spring::bouncy(tab_center(0)),
            lift: Spring::bouncy(0.0),
            search: Spring::bouncy(0.0),
            menu: Spring::bouncy(0.0),
            frost: Spring::quick(0.65),
            knob: Spring::bouncy(0.0),
            loupe: [
                Spring::bouncy(window.x() * 0.4),
                Spring::bouncy(window.y() * 0.59),
            ],
            loupe_size: Spring::bouncy(1.0),
            zoom: Spring::bouncy(1.35),
            pressed: [Spring::bouncy(0.0); 3],
            light: Spring::quick(-35.0),
        }
    }

    // Where things are.

    /// Pixels of the picture for one of the window: the whole width of a page is shown, or less if
    /// the window is too tall for that.
    fn picture_scale(&self) -> f32 {
        (PAGE / self.window.max(Vec2::splat(1.0))).min_element()
    }

    fn longest_scroll(&self) -> f32 {
        (PAGE.y() / self.picture_scale() - self.window.y()).max(0.0)
    }

    /// Where the pages start in the window.
    fn pages_at(&self) -> Vec2 {
        // the spring swings past the first and the last one
        let page = self.page.at.clamp(0.0, PAGES as f32 - 1.0);
        let width = PAGE.x() / self.picture_scale();
        Vec2::new((self.window.x() - width) / 2.0 - page * width, -self.scroll)
    }

    fn dock_left(&self) -> f32 {
        (self.window.x() - DOCK) / 2.0
    }

    fn dock_y(&self) -> f32 {
        self.window.y() - 56.0
    }

    fn bar_shape(&self) -> Shape {
        let width = mix(DOCK - GAP - BAR, BAR, self.search.at).max(BAR * 0.8);
        let grown = Vec2::splat(self.pressed[0].at * 3.0);
        Shape::pill(
            Vec2::new(self.dock_left() + width / 2.0, self.dock_y()),
            Vec2::new(width, BAR) / 2.0 + grown,
        )
    }

    fn search_shape(&self) -> Shape {
        let width = mix(BAR, DOCK - GAP - BAR, self.search.at).max(BAR * 0.8);
        let grown = Vec2::splat(self.pressed[1].at * 4.0);
        Shape::pill(
            Vec2::new(self.dock_left() + DOCK - width / 2.0, self.dock_y()),
            Vec2::new(width, BAR) / 2.0 + grown,
        )
    }

    /// The menu grows out of its button, to the left and down.
    fn menu_shape(&self) -> Shape {
        let open = self.menu.at;
        let size = Vec2::new(
            mix(52.0, MENU_SIZE.x(), open),
            // the height is a bit behind, like something that is poured
            mix(52.0, MENU_SIZE.y(), open - 0.12 * (1.0 - open) * open),
        )
        .max(Vec2::splat(40.0));
        let corner = Vec2::new(self.window.x() - 24.0, 24.0);
        let half = size / 2.0 + Vec2::splat(self.pressed[2].at * 4.0);
        Shape {
            center: corner + Vec2::new(-size.x() / 2.0, size.y() / 2.0),
            half,
            radius: half
                .min_element()
                .min(mix(30.0, 26.0, part(open, 0.0, 1.0))),
        }
    }

    fn slider_shape(&self) -> Shape {
        Shape::pill(Vec2::new(24.0, 24.0) + SLIDER / 2.0, SLIDER / 2.0)
    }

    /// The left and right end of the slider's track, and its height in the window.
    fn track(&self) -> (f32, f32, f32) {
        (
            24.0 + 80.0,
            24.0 + SLIDER.x() - 34.0,
            24.0 + SLIDER.y() / 2.0,
        )
    }

    fn knob_shape(&self) -> Shape {
        let (from, to, y) = self.track();
        let lift = self.knob.at;
        let pulled = (self.frost.speed.abs() * 2.0).min(6.0) * lift.max(0.0);
        let half = Vec2::new(17.0 + 8.0 * lift + pulled, 11.5 + 8.0 * lift - pulled * 0.4);
        Shape::pill(Vec2::new(mix(from, to, self.frost.at), y), half)
    }

    fn lens_shape(&self) -> Shape {
        let lift = self.lift.at;
        // it gets longer and thinner the faster it goes
        let pulled = (self.lens.speed.abs() / 70.0).min(16.0) * lift.max(0.0);
        let half = Vec2::new(
            TAB / 2.0 + 9.0 * lift + pulled,
            BAR / 2.0 - PAD + 11.0 * lift - pulled * 0.35,
        );
        let open = part(self.search.at, 0.0, 1.0);
        let small = Vec2::splat(BAR / 2.0 - PAD);
        let bar = self.bar_shape();
        let x = self.dock_left() + mix(self.lens.at, BAR / 2.0, open);
        Shape::pill(Vec2::new(x, bar.center.y()), half.lerp(small, open))
    }

    fn loupe_shape(&self) -> Shape {
        let speed = Vec2::new(self.loupe[0].speed, self.loupe[1].speed) / 45.0;
        let pull = speed.abs().min(Vec2::splat(18.0));
        let size = Vec2::splat(LOUPE);
        let half = size + Vec2::new(pull.x() - pull.y() * 0.5, pull.y() - pull.x() * 0.5);
        Shape::pill(
            Vec2::new(self.loupe[0].at, self.loupe[1].at),
            half * self.loupe_size.at.max(0.0),
        )
    }

    fn row_center(&self, row: usize) -> Vec2 {
        let top = 24.0 + 10.0 + 44.0 * (row as f32 + 0.5);
        Vec2::new(self.window.x() - 24.0 - MENU_SIZE.x() / 2.0, top)
    }

    fn row_at(&self, point: Vec2) -> Option<usize> {
        (0..MENU.len()).find(|&row| {
            let far = (point - self.row_center(row)).abs();
            far.x() < MENU_SIZE.x() / 2.0 && far.y() < 22.0
        })
    }

    // Input.

    fn mouse(&mut self, event: &MouseEvent) -> Option<bool> {
        self.pointer = event.local;
        match event.kind {
            MouseKind::Press(MouseButton::Left) => self.press(event.local),
            MouseKind::Move => self.drag(event.local),
            MouseKind::Release(MouseButton::Left) => return self.release(event.local),
            _ => {}
        }
        None
    }

    fn press(&mut self, at: Vec2) {
        let (open, searching) = (self.menu.to > 0.5, self.search.to > 0.5);
        let grab = if self.loupe_shown && self.loupe_shape().contains(at) {
            Grab::Loupe(at - self.loupe_shape().center)
        } else if self.menu_shape().contains(at) {
            match self.row_at(at).filter(|_| open) {
                Some(row) => Grab::Row(row),
                None => Grab::Menu,
            }
        } else if open {
            Grab::Outside
        } else if self.search_shape().contains(at) {
            Grab::Search
        } else if self.bar_shape().contains(at) {
            if searching { Grab::Bar } else { Grab::Tab }
        } else if self.slider_shape().contains(at) {
            Grab::Knob
        } else {
            return;
        };
        match grab {
            Grab::Tab => self.lift.to = 1.0,
            Grab::Bar => self.pressed[0].to = 1.0,
            Grab::Search => self.pressed[1].to = 1.0,
            Grab::Menu if !open => self.pressed[2].to = 1.0,
            Grab::Knob => self.knob.to = 1.0,
            Grab::Loupe(_) => self.loupe_size.to = 1.12,
            Grab::Outside => self.menu.to = 0.0,
            _ => {}
        }
        self.grab = Some(grab);
        self.drag(at);
    }

    fn drag(&mut self, at: Vec2) {
        let middle = at - self.window / 2.0;
        if middle.x().hypot(middle.y()) > 40.0 {
            // the light comes from where the pointer is, the short way around
            let angle = middle.x().atan2(-middle.y()).to_degrees() * 0.35 - 35.0;
            self.light.to = angle;
        }
        match self.grab {
            Some(Grab::Tab) => {
                let last = tab_center(TABS.len() - 1);
                self.lens.to = (at.x() - self.dock_left()).clamp(tab_center(0), last);
            }
            Some(Grab::Knob) => {
                let (from, to, _) = self.track();
                self.frost.to = part(at.x(), from, to);
            }
            Some(Grab::Loupe(hold)) => {
                let edge = Vec2::splat(LOUPE + 20.0);
                let to = (at - hold).min(self.window - edge).max(edge);
                (self.loupe[0].to, self.loupe[1].to) = (to.x(), to.y());
            }
            _ => {}
        }
    }

    /// Returns whether the search was opened or closed.
    fn release(&mut self, at: Vec2) -> Option<bool> {
        let grab = self.grab.take()?;
        self.lift.to = 0.0;
        self.knob.to = 0.0;
        self.loupe_size.to = if self.loupe_shown { 1.0 } else { 0.0 };
        self.pressed.iter_mut().for_each(|p| p.to = 0.0);
        match grab {
            Grab::Tab => {
                let tab = (self.lens.to - PAD) / TAB;
                self.go_to((tab as usize).min(TABS.len() - 1));
            }
            Grab::Search if self.search_shape().contains(at) && self.search.to < 0.5 => {
                self.search.to = 1.0;
                return Some(true);
            }
            Grab::Bar => {
                self.search.to = 0.0;
                return Some(false);
            }
            Grab::Menu => self.menu.to = 1.0 - self.menu.to,
            Grab::Row(row) if self.row_at(at) == Some(row) => {
                match row {
                    0 => {
                        self.loupe_shown = !self.loupe_shown;
                        self.loupe_size.to = if self.loupe_shown { 1.0 } else { 0.0 };
                    }
                    1 => self.slow = !self.slow,
                    2 => self.frost.to = 0.0,
                    _ => self.frost.to = 1.0,
                }
                self.menu.to = 0.0;
            }
            _ => {}
        }
        None
    }

    fn go_to(&mut self, tab: usize) {
        self.tab = tab;
        self.lens.to = tab_center(tab);
        self.page.to = tab as f32;
    }

    /// Returns false at the end, so that a glide knows it is over.
    fn scroll_by(&mut self, dy: f32) -> bool {
        let to = (self.scroll + dy).clamp(0.0, self.longest_scroll());
        let moved = to != self.scroll;
        self.scroll = to;
        moved
    }

    // Motion.

    /// Returns whether anything still moves.
    fn step(&mut self, now: Instant) -> bool {
        // after a stall it goes on from where it was
        let passed = (now - self.last).as_secs_f32().min(0.05);
        self.last = now;
        let time = if self.slow { passed * 0.15 } else { passed };
        let mut moves = false;
        for spring in [
            &mut self.page,
            &mut self.lens,
            &mut self.lift,
            &mut self.search,
            &mut self.menu,
            &mut self.frost,
            &mut self.knob,
            &mut self.loupe_size,
            &mut self.zoom,
            &mut self.light,
        ]
        .into_iter()
        .chain(&mut self.loupe)
        .chain(&mut self.pressed)
        {
            moves |= spring.step(time);
        }
        moves
    }

    /// Fits the pages to the window.
    fn resize(&self, ui: &mut Ui) {
        let scale = 1.0 / self.picture_scale();
        if let Some(mut pages) = ui.frame_mut(self.view.pages) {
            pages.geometry.width = Size::Px(PAGE.x() * PAGES as f32 * scale);
            pages.geometry.height = Size::Px(PAGE.y() * scale);
        }
        for &(id, at, size) in &self.view.titles {
            if let Some(mut text) = ui.text_mut(id) {
                text.geometry.offset = at * scale;
                text.geometry.width = Size::Px(260.0 * scale);
                text.geometry.height = Size::Px(size * 1.4 * scale);
                text.style.font_size = size * scale;
            }
        }
    }

    /// Puts every element where the springs are.
    fn place(&self, ui: &mut Ui) {
        let view = &self.view;
        if let Some(mut pages) = ui.frame_mut(view.pages) {
            pages.geometry.offset = self.pages_at();
        }

        let frost = self.frost.at.clamp(0.0, 1.0);
        let body = Optics {
            backdrop: Some(Backdrop::blur(22.0 * frost).bend(1.0)),
            shade: 0.22 + 0.22 * frost,
            white: 0.01 + 0.03 * frost,
            shine: 1.0,
            light: self.light.at,
        };
        view.bar.place(ui, self.bar_shape(), body);
        view.search.place(ui, self.search_shape(), body);
        view.slider.place(ui, self.slider_shape(), body);
        // the menu has more to read on it
        let open = part(self.menu.at, 0.0, 1.0);
        let blur = 22.0 * frost.max(0.7 * open);
        let menu = Optics {
            backdrop: Some(Backdrop::blur(blur).bend(1.0)),
            shade: body.shade + 0.12 * open,
            ..body
        };
        view.menu.place(ui, self.menu_shape(), menu);
        if self.loupe_size.at > 0.03 {
            let zoom = self.zoom.at.clamp(1.0, 4.0);
            let loupe = Optics {
                backdrop: Some(Backdrop::CLEAR.bend(0.6).zoom(zoom)),
                shade: 0.0,
                white: 0.0,
                ..body
            };
            view.loupe.place(ui, self.loupe_shape(), loupe);
        } else {
            view.loupe.hide(ui);
        }

        // flat patches that turn into drops of clear glass when they are lifted
        let drop = |lift: f32, resting: f32| {
            let lift = lift.clamp(0.0, 1.0);
            let glass = Backdrop::CLEAR.bend(0.4 * lift).zoom(1.0 + 0.18 * lift);
            Optics {
                backdrop: (lift > 0.0).then_some(glass),
                shade: 0.0,
                white: mix(resting, 0.03, lift),
                shine: lift,
                light: self.light.at,
            }
        };
        let (lens, knob) = (drop(self.lift.at, 0.16), drop(self.knob.at, 1.0));
        view.lens.place(ui, self.lens_shape(), lens);
        view.knob.place(ui, self.knob_shape(), knob);

        self.place_labels(ui);
    }

    fn place_labels(&self, ui: &mut Ui) {
        let view = &self.view;
        let icon = |ui: &mut Ui, id: TextHandle, center: Vec2, size: f32, color: Color| {
            if let Some(mut text) = ui.text_mut(id) {
                text.geometry.offset = center - Vec2::splat(size / 2.0);
                text.geometry.width = Size::Px(size);
                text.geometry.height = Size::Px(size);
                text.style.font_size = size / Icon::SCALE;
                text.style.color = color;
            }
        };
        // `at` is the middle of its left side
        let label = |ui: &mut Ui, id: TextHandle, at: Vec2, width: f32, color: Color| {
            if let Some(mut text) = ui.text_mut(id) {
                let height = text.style.font_size * 1.4;
                text.geometry.offset = at - Vec2::new(0.0, height / 2.0);
                text.geometry.width = Size::Px(width);
                text.geometry.height = Size::Px(height);
                text.style.color = color;
            }
        };

        let (bar, lens) = (self.bar_shape(), self.lens_shape());
        let open = part(self.search.at, 0.0, 1.0);
        for (tab, [mark, name]) in view.tabs.into_iter().enumerate() {
            let own = tab == self.tab;
            let x = self.dock_left() + tab_center(tab);
            // the lens colors what it is over
            let near = 1.0 - part((x - lens.center.x()).abs(), 10.0, TAB * 0.8);
            let near = if own { near.max(open) } else { near };
            let shown = if own { 1.0 } else { 1.0 - part(open, 0.0, 0.4) };
            let color = Color::WHITE.lerp(AMBER, near);
            let resting = Vec2::new(x, bar.center.y() - 8.0);
            let at = if own {
                resting.lerp(bar.center, open)
            } else {
                resting
            };
            icon(ui, mark, at, 22.0, faded(color, shown));
            label(
                ui,
                name,
                Vec2::new(x - TAB / 2.0, bar.center.y() + 14.0),
                TAB,
                faded(color, 1.0 - part(open, 0.0, 0.3)),
            );
        }

        let search = self.search_shape();
        let left = search.center.x() - search.half.x();
        let at = Vec2::new(mix(search.center.x(), left + 32.0, open), search.center.y());
        icon(ui, view.search_icon, at, 22.0, Color::WHITE);
        if let Some(mut frame) = ui.frame_mut(view.input.root) {
            frame.visible = self.search.at > 0.75;
            frame.geometry.offset = Vec2::new(left + 52.0, search.center.y() - 20.0);
        }
        let room = (search.half.x() * 2.0 - 76.0).max(1.0);
        view.input.set_width(ui, room);

        let menu = self.menu.at;
        let button = Vec2::new(self.window.x() - 50.0, 50.0);
        let closed = 1.0 - part(menu, 0.0, 0.35);
        icon(
            ui,
            view.menu_icon,
            button,
            22.0,
            faded(Color::WHITE, closed),
        );
        let hovered = self
            .row_at(self.pointer)
            .filter(|_| self.menu.to > 0.5 && self.pointer.x() >= 0.0);
        for (row, [mark, name]) in view.rows.into_iter().enumerate() {
            // one after the other, sliding down into place
            let late = 0.35 + 0.1 * row as f32;
            let shown = part(menu, late, late + 0.3);
            let on = matches!(
                (row, self.loupe_shown, self.slow),
                (0, true, _) | (1, _, true)
            );
            let color = faded(if on { AMBER } else { Color::WHITE }, shown);
            let at = self.row_center(row) - Vec2::new(0.0, 14.0 * (1.0 - shown));
            let left = at.x() - MENU_SIZE.x() / 2.0;
            icon(ui, mark, Vec2::new(left + 34.0, at.y()), 20.0, color);
            label(ui, name, Vec2::new(left + 58.0, at.y()), 140.0, color);
        }
        if let Some(mut frame) = ui.frame_mut(view.highlight) {
            frame.visible = hovered.is_some();
            if let Some(row) = hovered {
                let size = Vec2::new(MENU_SIZE.x() - 16.0, 42.0);
                frame.geometry.offset = self.row_center(row) - size / 2.0;
            }
        }

        let (from, to, y) = self.track();
        label(ui, view.frost_label, Vec2::new(44.0, y), 50.0, Color::WHITE);
        let knob = self.knob_shape().center.x();
        for (id, end) in view.track.into_iter().zip([to, knob]) {
            if let Some(mut frame) = ui.frame_mut(id) {
                frame.geometry.offset = Vec2::new(from, y - 2.5);
                frame.geometry.width = Size::Px((end - from).max(0.0));
                frame.geometry.height = Size::Px(5.0);
            }
        }
    }
}

type Shared = Rc<RefCell<Glasses>>;

/// Runs the springs until they rest. Nothing is drawn after that, so standing still costs nothing.
fn wake(ui: &mut Ui, glasses: &Shared) {
    let mut own = glasses.borrow_mut();
    if own.running {
        return;
    }
    own.running = true;
    own.last = Instant::now();
    let scene = own.view.scene;
    drop(own);

    let glasses = glasses.clone();
    let task = Rc::new(RefCell::new(None));
    let running = task.clone();
    let id = ui.animate(scene, Duration::MAX, Ease::Linear, move |ui, _, _| {
        let mut own = glasses.borrow_mut();
        let moves = own.step(Instant::now());
        own.place(ui);
        if !moves {
            own.running = false;
            if let Some(task) = *running.borrow() {
                let _ = ui.cancel(task);
            }
        }
    });
    *task.borrow_mut() = Some(id);
}

fn close_search(ui: &mut Ui, glasses: &Shared) {
    let input = {
        let mut own = glasses.borrow_mut();
        own.search.to = 0.0;
        own.view.input.clone()
    };
    if ui.focused() == Some(input.root.id) {
        ui.blur();
    }
    input.set_text(ui, "");
    wake(ui, glasses);
}

fn build(ui: &mut Ui) -> Shared {
    // nothing is known about the glass yet, so the handlers are given it afterwards
    let scene = ui.frame(Frame::new(Size::Fill, Size::Fill, Color::BLACK));
    let glasses = Rc::new(RefCell::new(Glasses::new(ui, scene)));

    if let Some(mut frame) = ui.frame_mut(scene) {
        let own = glasses.clone();
        frame.set_on_mouse(move |ui, _, event| {
            let search = own.borrow_mut().mouse(event);
            match search {
                Some(true) => {
                    let input = own.borrow().view.input.clone();
                    // it can only have the focus once it is shown
                    if let Some(mut frame) = ui.frame_mut(input.root) {
                        frame.visible = true;
                    }
                    let _ = input.focus(ui);
                }
                Some(false) => close_search(ui, &own),
                None => {}
            }
            wake(ui, &own);
        });
        let own = glasses.clone();
        frame.set_on_wheel(move |ui, dy| {
            let mut glasses = own.borrow_mut();
            let moved = glasses.scroll_by(dy);
            if moved {
                glasses.place(ui);
            }
            moved
        });
        let own = glasses.clone();
        frame.set_on_pinch(move |ui, _, pinch| {
            {
                let mut own = own.borrow_mut();
                own.zoom.to = (own.zoom.to * pinch.scale).clamp(1.0, 4.0);
            }
            wake(ui, &own);
            true
        });
    }

    let input = glasses.borrow().view.input.clone();
    let own = glasses.clone();
    input.set_on_change(move |ui, text| {
        let text = text.trim().to_lowercase();
        let found = TABS
            .iter()
            .position(|(name, _)| !text.is_empty() && name.to_lowercase().starts_with(&text));
        if let Some(tab) = found {
            own.borrow_mut().go_to(tab);
            wake(ui, &own);
        }
    });
    let own = glasses.clone();
    input.set_on_submit(move |ui, _| close_search(ui, &own));
    let own = glasses.clone();
    ui.on_keyboard_event(move |ui, event| {
        if event.state == ElementState::Pressed && event.logical_key == Key::Named(NamedKey::Escape)
        {
            own.borrow_mut().menu.to = 0.0;
            close_search(ui, &own);
        }
    });

    let own = glasses.clone();
    ui.on_resize(move |ui, window| {
        let mut glasses = own.borrow_mut();
        // the loose lens stays at the same part of the window
        let moved = window / glasses.window;
        for (spring, by) in glasses.loupe.iter_mut().zip(moved.get()) {
            spring.to *= by;
            spring.at = spring.to;
        }
        glasses.window = window;
        glasses.scroll_by(0.0);
        glasses.resize(ui);
        glasses.place(ui);
    });
    glasses
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut app = App::new()
        .set_app_title("Liquid glass")
        .set_window_size(1000.0, 720.0)
        .set_min_window_size(560.0, 420.0);

    app.setup(|ui| {
        build(ui);
    });
    app.run()
}
