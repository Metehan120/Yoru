use yoru::{
    app::App,
    elements::{frame::Frame, text::Label},
    utils::{Color, Size, Vec2},
};

const IDLE: Color = Color::hex(0x22242C);
const HOVER: Color = Color::hex(0x2E3140);

fn main() {
    let mut app = App::new();
    app.setup(|ui| {
        let mut button = Frame::new(Size::Px(200.0), Size::Px(48.0), IDLE)
            .radius(10)
            .at(Vec2::new(20.0, 20.0))
            .border(1.0, Color::rgb(255, 255, 255));
        button.set_on_hover(|_, (style, _)| style.color = HOVER);
        button.set_on_leave(|_, (style, _)| style.color = IDLE);
        let b = ui.frame(button);
        ui.child_of(b, |ui| {
            ui.text_label(
                Label::new(
                    "Hover me".to_string(),
                    Size::Fill,
                    Size::Px(24.0),
                    15.0,
                    Color::rgb(255, 255, 255),
                )
                .at(Vec2::new(14.0, 12.0)),
            );
        });
    });
    app.run().unwrap();
}
