use std::sync::Arc;

use yoru::{
    App,
    raw_elements::frame::Direction,
    utils::{Color, Size, Vec2},
    widgets::{Circle, Image, Panel, Rect, Text, Triangle},
};

const BG: Color = Color::hex(0x0F1014);
const CARD: Color = Color::hex(0x181A20);
const ACCENT: Color = Color::hex(0x7C5CFF);
const MUTED: Color = Color::hex(0x9A9DAA);

fn gradient_image(size: u32) -> Arc<Vec<u8>> {
    let mut rgba = Vec::with_capacity((size * size * 4) as usize);
    for y in 0..size {
        for x in 0..size {
            rgba.extend([(x * 255 / size) as u8, (y * 255 / size) as u8, 200, 255]);
        }
    }
    Arc::new(rgba)
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut app = App::new().set_app_title("shapes".to_string());

    app.setup(|ui| {
        Panel::new(Size::Fill, Size::Fill, BG).build(ui, |ui| {
            Text::new("Shapes")
                .font_size(24.0)
                .at(Vec2::new(40.0, 24.0))
                .build(ui);

            Panel::new(Size::Px(440.0), Size::Px(220.0), CARD)
                .radius(14)
                .border(1.0, Color::hex(0x2A2D38))
                .at(Vec2::new(40.0, 76.0))
                .build(ui, |ui| {
                    Rect::new(Size::Px(90.0), Size::Px(60.0), ACCENT)
                        .radius(12)
                        .gradient(Color::hex(0x3FA9FF), 135.0)
                        .at(Vec2::new(20.0, 20.0))
                        .build(ui);

                    Circle::new(60.0, Color::hex(0xE5484D))
                        .at(Vec2::new(130.0, 20.0))
                        .build(ui);

                    Triangle::new(
                        Size::Px(60.0),
                        Size::Px(60.0),
                        Direction::Up,
                        Color::hex(0x30A46C),
                    )
                    .at(Vec2::new(210.0, 20.0))
                    .build(ui);

                    Triangle::new(
                        Size::Px(60.0),
                        Size::Px(60.0),
                        Direction::Right,
                        Color::hex(0xF5A524),
                    )
                    .border(2.0, Color::hex(0xFFFFFF))
                    .at(Vec2::new(290.0, 20.0))
                    .build(ui);

                    Image::new(gradient_image(64), 64, 64)
                        .radius(10)
                        .at(Vec2::new(20.0, 110.0))
                        .build(ui);

                    Image::new(gradient_image(64), 64, 64)
                        .circle()
                        .at(Vec2::new(100.0, 110.0))
                        .build(ui);

                    Text::new("rect, circle, triangle, image")
                        .color(MUTED)
                        .width(Size::Px(260.0))
                        .at(Vec2::new(180.0, 130.0))
                        .build(ui);
                });
        });
    });

    app.run()
}
