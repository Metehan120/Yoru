use yoru::{
    App,
    raw_elements::{frame::Frame, text},
    utils::{Color, Size, Vec2},
    widgets::{Button, TextInput},
};

const BG: Color = Color::hex(0x0F1014);
const WHITE: Color = Color::hex(0xFFFFFF);
const MUTED: Color = Color::hex(0x9A9DAA);

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut app = App::new().set_app_title("text input".to_string());

    app.setup(|ui| {
        let root = ui.frame(Frame::new(Size::Fill, Size::Fill, BG));

        ui.child_of(root, |ui| {
            let typed = ui.text(
                text::RawText::new(
                    "typed: ".to_string(),
                    Size::Px(420.0),
                    Size::Px(24.0),
                    15.0,
                    MUTED,
                )
                .at(Vec2::new(40.0, 100.0)),
            );
            let submitted = ui.text(
                text::RawText::new(
                    "submitted: ".to_string(),
                    Size::Px(420.0),
                    Size::Px(24.0),
                    15.0,
                    WHITE,
                )
                .at(Vec2::new(40.0, 130.0)),
            );

            TextInput::new(420.0)
                .at(Vec2::new(40.0, 40.0))
                .placeholder("Type something and press Enter")
                .on_change(move |ui, text| {
                    if let Some(mut l) = ui.text_mut(typed) {
                        l.text = format!("typed: {text}").into();
                    }
                })
                .on_submit(move |ui, text| {
                    if let Some(mut l) = ui.text_mut(submitted) {
                        l.text = format!("submitted: {text}").into();
                    }
                })
                .build(ui);

            let password = TextInput::new(300.0)
                .at(Vec2::new(40.0, 170.0))
                .placeholder("Password")
                .secret(true)
                .build(ui);

            Button::new("Show / hide", 108.0, 40.0)
                .at(Vec2::new(352.0, 170.0))
                .on_click(move |ui| password.set_secret(ui, !password.is_secret()))
                .build(ui);
        });
    });

    app.run()
}
