//! The other glass widgets.

use yoru_core::{
    App,
    raw_elements::frame::Frame,
    utils::{Color, Size, Vec2},
};
use yoru_glass::{
    GlassButton, GlassCheckbox, GlassModal, GlassProgressBar, GlassRadioGroup, GlassToasts,
    GlassTooltip,
};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut app = App::new()
        .set_app_title("yoru-glass")
        .set_window_size(640.0, 460.0);

    app.setup(|ui| {
        for (x, y, size, color) in [
            (40.0, 30.0, 220.0, 0xFFB454),
            (330.0, 120.0, 260.0, 0xE5484D),
            (120.0, 230.0, 190.0, 0x4C8DFF),
        ] {
            ui.frame(
                Frame::new(Size::Px(size), Size::Px(size), Color::hex(color))
                    .circle()
                    .at(Vec2::new(x, y)),
            );
        }

        GlassCheckbox::new("Sound", 160.0)
            .checked(true)
            .at(Vec2::new(40.0, 30.0))
            .build(ui);
        GlassRadioGroup::new(["Small", "Medium", "Large"], 160.0)
            .at(Vec2::new(40.0, 80.0))
            .build(ui);

        let bar = GlassProgressBar::new(260.0)
            .value(0.3)
            .at(Vec2::new(40.0, 200.0))
            .build(ui);
        let toasts = GlassToasts::new();
        let button = GlassButton::new("Step", 100.0, 40.0)
            .at(Vec2::new(40.0, 240.0))
            .build(ui);
        GlassTooltip::new("Moves the bar on").attach(ui, button.root);
        button.set_on_click(ui, move |ui| {
            let next = if bar.value() >= 1.0 {
                0.0
            } else {
                bar.value() + 0.2
            };
            bar.set(ui, next);
            toasts.show(ui, format!("{:.0}%", bar.value() * 100.0));
        });

        let modal = GlassModal::new(320.0, 160.0).build(ui, |ui| {
            GlassCheckbox::new("Do not ask again", 260.0)
                .at(Vec2::new(30.0, 60.0))
                .build(ui);
        });
        GlassButton::new("Open modal", 140.0, 40.0)
            .at(Vec2::new(160.0, 240.0))
            .on_click(move |ui| modal.open(ui))
            .build(ui);

        yoru_glass::GlassTextInput::new(260.0)
            .placeholder("Search")
            .at(Vec2::new(340.0, 30.0))
            .build(ui);
    });

    app.run()
}
