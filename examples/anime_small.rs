use yoru::{
    app::App,
    elements::{
        frame::Frame,
        layout::{GridLayout, VerticalLayout},
        text::Label,
    },
    utils::{Color, Size, Vec2},
};

const BG: Color = Color::hex(0x0F1014);
const SIDEBAR: Color = Color::hex(0x17181E);
const IDLE: Color = Color::hex(0x22242C);
const CARD: Color = Color::hex(0x181A20);
const CARD_HOVER: Color = Color::hex(0x23262F);
const ACTIVE: Color = Color::hex(0x7C5CFF);
const WHITE: Color = Color::hex(0xFFFFFF);
const MUTED: Color = Color::hex(0x9A9DAA);

// title, score, cover color
const SHOWS: [(&str, u32, u32); 12] = [
    ("Cowboy Bebop", 86, 0x3B5BDB),
    ("Frieren", 91, 0x2F9E78),
    ("Monster", 88, 0xC2410C),
    ("Mushishi", 87, 0x5C7C3A),
    ("Steins;Gate", 90, 0xD6336C),
    ("Haikyuu!!", 85, 0xF08C00),
    ("Vinland Saga", 87, 0x7048E8),
    ("Hunter x Hunter", 89, 0x1C7ED6),
    ("Clannad", 86, 0xE64980),
    ("Fate/Zero", 83, 0x862E9C),
    ("Violet Evergarden", 84, 0x12B886),
    ("Gintama", 90, 0xF76707),
];

const CARD_W: f32 = 150.0;
const CARD_H: f32 = 240.0;
const GAP: f32 = 16.0;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut app = App::new();

    app.setup(|ui| {
        let root = ui.frame(Frame::new(Size::Fill, Size::Fill, BG));

        ui.child_of(root, |ui| {
            // sidebar
            let side = ui.frame(Frame::new(Size::Px(220.0), Size::Fill, SIDEBAR));
            ui.child_of(side, |ui| {
                ui.text_label(
                    Label::new(
                        "夜 Yoru".to_string(),
                        Size::Fill,
                        Size::Px(36.0),
                        24.0,
                        WHITE,
                    )
                    .at(Vec2::new(20.0, 20.0)),
                );

                let menu = ui.frame(
                    Frame::new(Size::Px(196.0), Size::Px(130.0), SIDEBAR).at(Vec2::new(12.0, 76.0)),
                );
                ui.child_of(menu, |ui| {
                    ui.vertical(VerticalLayout::new(Size::Fill, Size::Fill).gap(8.0), |ui| {
                        for (i, name) in
                            ["Trending", "Popular", "Favorites"].into_iter().enumerate()
                        {
                            let color = if i == 0 { ACTIVE } else { IDLE };
                            let item =
                                ui.frame(Frame::new(Size::Fill, Size::Px(40.0), color).radius(8));
                            ui.child_of(item, |ui| {
                                ui.text_label(
                                    Label::new(
                                        name.to_string(),
                                        Size::Fill,
                                        Size::Px(24.0),
                                        15.0,
                                        WHITE,
                                    )
                                    .at(Vec2::new(14.0, 10.0)),
                                );
                            });
                        }
                    });
                });
            });

            // content, offset past the sidebar
            let content = ui.frame(
                Frame::new(Size::Fill, Size::Fill, BG)
                    .at(Vec2::new(240.0, 0.0))
                    .scrollable(true),
            );
            ui.child_of(content, |ui| {
                ui.text_label(
                    Label::new(
                        "Trending now".to_string(),
                        Size::Fill,
                        Size::Px(34.0),
                        24.0,
                        WHITE,
                    )
                    .at(Vec2::new(0.0, 20.0)),
                );

                // shows the clicked title
                let picked = ui.text_label(
                    Label::new(
                        "Click a card".to_string(),
                        Size::Px(500.0),
                        Size::Px(28.0),
                        16.0,
                        MUTED,
                    )
                    .at(Vec2::new(0.0, 64.0)),
                );

                // layouts have no offset, so the grid sits in a frame that does
                let holder =
                    ui.frame(Frame::new(Size::Fill, Size::Auto, BG).at(Vec2::new(0.0, 110.0)));
                ui.child_of(holder, |ui| {
                    // as many columns as fit, wraps on resize
                    ui.grid(
                        GridLayout::new(Size::Fill, Size::Auto)
                            .min_cell(CARD_W)
                            .gap(GAP),
                        |ui| {
                            for (title, score, cover) in SHOWS {
                                let mut frame =
                                    Frame::new(Size::Px(CARD_W), Size::Px(CARD_H), CARD).radius(10);
                                frame.set_on_hover(|_, (style, _)| style.color = CARD_HOVER);
                                frame.set_on_leave(|_, (style, _)| style.color = CARD);
                                frame.set_on_click(move |ui, _| {
                                    if let Some(l) = ui.text_mut(picked) {
                                        l.text =
                                            std::sync::Arc::new(format!("{title}  ·  {score}%"));
                                    }
                                });

                                let card = ui.frame(frame);
                                ui.child_of(card, |ui| {
                                    ui.frame(
                                        Frame::new(
                                            Size::Px(CARD_W),
                                            Size::Px(170.0),
                                            Color::hex(cover),
                                        )
                                        .radius(10),
                                    );
                                    ui.text_label(
                                        Label::new(
                                            title.to_string(),
                                            Size::Px(CARD_W - 16.0),
                                            Size::Px(24.0),
                                            14.0,
                                            WHITE,
                                        )
                                        .at(Vec2::new(8.0, 178.0)),
                                    );
                                    ui.text_label(
                                        Label::new(
                                            format!("{score}%"),
                                            Size::Px(CARD_W - 16.0),
                                            Size::Px(20.0),
                                            12.0,
                                            MUTED,
                                        )
                                        .at(Vec2::new(8.0, 206.0)),
                                    );
                                });
                            }
                        },
                    );
                });
            });
        });
    });

    app.run()?;
    Ok(())
}
