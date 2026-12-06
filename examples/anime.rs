use std::{cell::RefCell, error::Error, rc::Rc};

use yoru::{
    app::App,
    elements::{
        NodeId,
        frame::Frame,
        layout::{HorizontalLayout, VerticalLayout},
        on_draw::OnDraw,
        text::Label,
    },
    ui::Ui,
    utils::{Color, Size, Vec2},
};

const BG: Color = Color::hex(0x0F1014);
const SIDEBAR: Color = Color::hex(0x17181E);
const IDLE: Color = Color::hex(0x22242C);
const ACTIVE: Color = Color::hex(0x7C5CFF);
const WHITE: Color = Color::hex(0xFFFFFF);
const MUTED: Color = Color::hex(0x9A9DAA);

const PAGES: [&str; 5] = ["Home", "Browse", "My List", "History", "Settings"];

type Ids = Rc<RefCell<Vec<NodeId>>>;
type Show = (&'static str, &'static str, u32);

const WATCHING: &[Show] = &[
    ("Moonlit Cafe", "Episode 4", 0x3E5C76),
    ("Iron Petals", "Episode 11", 0x7A3B4E),
    ("Sky Archive", "Episode 2", 0x2F6B5A),
    ("Paper Ronin", "Episode 7", 0x8A6A32),
    ("Neon Shrine", "Episode 1", 0x54408A),
    ("Tidal Club", "Episode 5", 0x2D5F8A),
];

const POPULAR: &[Show] = &[
    ("Glass Orchard", "12 episodes", 0x6B4C7A),
    ("Rust Valley", "24 episodes", 0x8A4B32),
    ("Quiet Comet", "13 episodes", 0x32608A),
    ("Lantern Road", "12 episodes", 0x7A6B2F),
    ("Hollow Tide", "11 episodes", 0x2F7A74),
];

fn text(ui: &mut Ui, s: &str, size: f32, color: Color, x: f32, y: f32) -> NodeId {
    ui.text_label(
        Label::new(s.to_string(), Size::Fill, Size::Px(size * 1.5), size, color)
            .at(Vec2::new(x, y)),
    )
}

fn title(ui: &mut Ui, s: &str) {
    ui.text_label(Label::new(
        s.to_string(),
        Size::Fill,
        Size::Px(26.0),
        18.0,
        WHITE,
    ));
}

const CARD_W: f32 = 120.0;
const CARD_H: f32 = 214.0;
const GAP: f32 = 14.0;

fn row(ui: &mut Ui, name: &str, shows: &[Show]) {
    title(ui, name);

    // plain frame, not a HorizontalLayout, so cards can be placed by offset
    let grid = ui.frame(Frame::new(Size::Fill, Size::Px(CARD_H), BG));
    let mut cards = Vec::new();

    ui.child_of(grid, |ui| {
        for (i, &(name, info, cover)) in shows.iter().enumerate() {
            let card = ui.frame(
                Frame::new(Size::Px(CARD_W), Size::Px(CARD_H), BG)
                    .at(Vec2::new(i as f32 * (CARD_W + GAP), 0.0)),
            );
            cards.push(card);

            ui.child_of(card, |ui| {
                ui.frame(
                    Frame::new(Size::Px(CARD_W), Size::Px(170.0), Color::hex(cover)).radius(10),
                );
                text(ui, name, 13.0, WHITE, 0.0, 176.0);
                text(ui, info, 11.0, MUTED, 0.0, 196.0);
            });
        }
    });

    ui.add_on_draw(OnDraw::new(move |ui, _| {
        let Some(frame) = ui.frame_mut(grid) else {
            return;
        };
        let width = frame.geometry.size.x();
        if width <= 0.0 {
            return; // not laid out yet
        }

        let columns = (((width + GAP) / (CARD_W + GAP)) as usize).max(1);
        let rows = cards.len().div_ceil(columns);
        frame.geometry.height = Size::Px(rows as f32 * (CARD_H + GAP) - GAP);

        for (i, &card) in cards.iter().enumerate() {
            if let Some(f) = ui.frame_mut(card) {
                f.geometry.offset = Vec2::new(
                    (i % columns) as f32 * (CARD_W + GAP),
                    (i / columns) as f32 * (CARD_H + GAP),
                );
            }
        }
    }));
}

// All pages sit on top of each other, only one is visible.
fn page(ui: &mut Ui, pages: &Ids, content: impl FnOnce(&mut Ui)) {
    let first = pages.borrow().is_empty();
    let id = ui.frame(Frame::new(Size::Fill, Size::Fill, BG).visible(first));
    pages.borrow_mut().push(id);

    ui.child_of(id, |ui| {
        ui.vertical(
            VerticalLayout::new(Size::Fill, Size::Fill).gap(12.0),
            |ui| {
                ui.frame(Frame::new(Size::Fill, Size::Px(8.0), BG));
                content(ui);
            },
        );
    });
}

fn home(ui: &mut Ui) {
    let banner = ui.frame(Frame::new(Size::Fill, Size::Px(180.0), Color::hex(0x2B2350)).radius(14));
    ui.child_of(banner, |ui| {
        text(ui, "TRENDING NOW", 12.0, MUTED, 24.0, 28.0);
        text(ui, "Starlit Courier", 30.0, WHITE, 24.0, 50.0);
        let status = text(ui, "Episode 9 airs tonight", 14.0, MUTED, 24.0, 96.0);

        let mut play = Frame::new(Size::Px(120.0), Size::Px(36.0), ACTIVE)
            .radius(18)
            .at(Vec2::new(24.0, 128.0));
        play.set_on_click(move |ui, _| {
            if let Some(label) = ui.text_mut(status) {
                let rand_num = rand::random::<u8>();
                label.text = std::sync::Arc::new(format!("Now playing episode {}", rand_num));
            }
        });
        let play = ui.frame(play);
        ui.child_of(play, |ui| {
            text(ui, "▶  Watch", 14.0, WHITE, 28.0, 8.0);
        });
    });

    row(ui, "Continue Watching", WATCHING);
}

fn settings(ui: &mut Ui) {
    title(ui, "Settings");
    for name in [
        "Autoplay next episode",
        "Show adult content",
        "Notifications",
    ] {
        let mut on = false;
        let mut toggle = Frame::new(Size::Fill, Size::Px(44.0), IDLE).radius(8);
        toggle.set_on_click(move |_, (style, _)| {
            on = !on;
            style.color = if on { ACTIVE } else { IDLE };
        });
        let toggle = ui.frame(toggle);
        ui.child_of(toggle, |ui| {
            text(ui, name, 14.0, WHITE, 14.0, 12.0);
        });
    }
}

fn sidebar(ui: &mut Ui, pages: &Ids) {
    let nav: Ids = Default::default();
    let sidebar = ui.frame(Frame::new(Size::Px(220.0), Size::Fill, SIDEBAR));

    ui.child_of(sidebar, |ui| {
        text(ui, "夜 Yoru", 24.0, WHITE, 20.0, 20.0);

        let inner = ui
            .frame(Frame::new(Size::Px(196.0), Size::Px(260.0), SIDEBAR).at(Vec2::new(12.0, 76.0)));
        ui.child_of(inner, |ui| {
            ui.vertical(VerticalLayout::new(Size::Fill, Size::Fill).gap(8.0), |ui| {
                for (i, name) in PAGES.into_iter().enumerate() {
                    let color = if i == 0 { ACTIVE } else { IDLE };
                    let mut item = Frame::new(Size::Fill, Size::Px(40.0), color).radius(8);

                    let (buttons, pages) = (nav.clone(), pages.clone());
                    item.set_on_click(move |ui, (style, _)| {
                        for &id in buttons.borrow().iter() {
                            if let Some(f) = ui.frame_mut(id) {
                                f.style.color = IDLE;
                            }
                        }
                        style.color = ACTIVE;

                        for (n, &id) in pages.borrow().iter().enumerate() {
                            if let Some(f) = ui.frame_mut(id) {
                                f.visible = n == i;
                            }
                        }
                    });

                    let item = ui.frame(item);
                    nav.borrow_mut().push(item);
                    ui.child_of(item, |ui| {
                        text(ui, name, 15.0, WHITE, 14.0, 10.0);
                    });
                }
            });
        });
    });
}

fn main() -> Result<(), Box<dyn Error>> {
    let mut app = App::new();
    let waker = app.waker();

    app.setup(|ui| {
        let pages: Ids = Default::default();
        let root = ui.frame(Frame::new(Size::Fill, Size::Fill, BG));

        ui.child_of(root, |ui| {
            ui.horizontal(HorizontalLayout::new(Size::Fill, Size::Fill), |ui| {
                sidebar(ui, &pages);
                ui.frame(Frame::new(Size::Px(24.0), Size::Fill, BG)); // left margin

                let content = ui.frame(Frame::new(Size::Fill, Size::Fill, BG));
                ui.child_of(content, |ui| {
                    // same order as PAGES
                    page(ui, &pages, home);
                    page(ui, &pages, |ui| {
                        row(ui, "Popular", POPULAR);
                        row(ui, "Recently Added", WATCHING);
                    });
                    page(ui, &pages, |ui| row(ui, "My List", &WATCHING[..3]));
                    page(ui, &pages, |ui| row(ui, "History", &WATCHING[2..]));
                    page(ui, &pages, settings);
                });

                waker.request_redraw();

                ui.frame(Frame::new(Size::Px(24.0), Size::Fill, BG)); // right margin
            });
        });
    });

    app.run()?;
    Ok(())
}
