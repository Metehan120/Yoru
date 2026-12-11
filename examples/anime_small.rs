use yoru::{
    App,
    layout::{GridLayout, StackLayout},
    utils::{Color, Size, TextAlign, Vec2},
    widgets::{Button, ButtonStyle, Panel, Rect, Text},
};

const BG: Color = Color::hex(0x0F1014);
const SIDEBAR: Color = Color::hex(0x17181E);
const IDLE: Color = Color::hex(0x22242C);
const CARD: Color = Color::hex(0x181A20);
const CARD_HOVER: Color = Color::hex(0x23262F);
const ACTIVE: Color = Color::hex(0xFFB454);
const ACTIVE_HOVER: Color = Color::hex(0xFFC474);
const ON_ACTIVE: Color = Color::hex(0x15130E);
const MUTED: Color = Color::hex(0x9A9DAA);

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
        Panel::new(Size::Fill, Size::Fill, BG).build(ui, |ui| {
            Panel::new(Size::Px(220.0), Size::Fill, SIDEBAR).build(ui, |ui| {
                Text::new("夜 Yoru")
                    .font_size(24.0)
                    .height(Size::Px(36.0))
                    .at(Vec2::new(20.0, 20.0))
                    .build(ui);

                Panel::new(Size::Px(196.0), Size::Px(130.0), SIDEBAR)
                    .at(Vec2::new(12.0, 76.0))
                    .build(ui, |ui| {
                        ui.stack(
                            StackLayout::vertical(Size::Fill, Size::Fill).gap(8.0),
                            |ui| {
                                for (i, name) in
                                    ["Trending", "Popular", "Favorites"].into_iter().enumerate()
                                {
                                    let active = i == 0;
                                    Button::new(name, 196.0, 40.0)
                                        .style(ButtonStyle {
                                            background: if active { ACTIVE } else { IDLE },
                                            hover: if active { ACTIVE_HOVER } else { CARD_HOVER },
                                            border_color: if active { ACTIVE } else { IDLE },
                                            text: if active {
                                                ON_ACTIVE
                                            } else {
                                                Color::hex(0xFFFFFF)
                                            },
                                            align: TextAlign::Left,
                                            padding: 14.0,
                                            ..ButtonStyle::default()
                                        })
                                        .build(ui);
                                }
                            },
                        );
                    });
            });

            Panel::new(Size::Fill, Size::Fill, BG)
                .at(Vec2::new(240.0, 0.0))
                .scrollable(true)
                .build(ui, |ui| {
                    Text::new("Trending now")
                        .font_size(24.0)
                        .height(Size::Px(34.0))
                        .at(Vec2::new(0.0, 20.0))
                        .build(ui);

                    let picked = Text::new("Click a card")
                        .font_size(16.0)
                        .color(MUTED)
                        .width(Size::Px(500.0))
                        .height(Size::Px(28.0))
                        .at(Vec2::new(0.0, 64.0))
                        .build(ui);

                    Panel::new(Size::Fill, Size::Auto, BG)
                        .at(Vec2::new(0.0, 110.0))
                        .build(ui, |ui| {
                            ui.grid(
                                GridLayout::new(Size::Fill, Size::Auto)
                                    .min_cell(CARD_W)
                                    .gap(GAP),
                                |ui| {
                                    for (title, score, cover) in SHOWS {
                                        Panel::new(Size::Px(CARD_W), Size::Px(CARD_H), CARD)
                                            .radius(10)
                                            .hover(CARD_HOVER)
                                            .on_click(move |ui| {
                                                Text::set_text(
                                                    ui,
                                                    picked,
                                                    &format!("{title}  ·  {score}%"),
                                                );
                                            })
                                            .build(ui, |ui| {
                                                Rect::new(
                                                    Size::Px(CARD_W),
                                                    Size::Px(170.0),
                                                    Color::hex(cover),
                                                )
                                                .radius(10)
                                                .build(ui);
                                                Text::new(title)
                                                    .font_size(14.0)
                                                    .width(Size::Px(CARD_W - 16.0))
                                                    .height(Size::Px(24.0))
                                                    .at(Vec2::new(8.0, 178.0))
                                                    .build(ui);
                                                Text::new(&format!("{score}%"))
                                                    .font_size(12.0)
                                                    .color(MUTED)
                                                    .width(Size::Px(CARD_W - 16.0))
                                                    .height(Size::Px(20.0))
                                                    .at(Vec2::new(8.0, 206.0))
                                                    .build(ui);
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
