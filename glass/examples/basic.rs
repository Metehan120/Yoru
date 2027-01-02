//! The glass widgets over some color.

use yoru::WgpuConfig;
use yoru_core::{
    App,
    layout::{Align, StackLayout},
    raw_elements::frame::Frame,
    utils::{Color, Size, Vec2},
};
use yoru_glass::{
    GlassButton, GlassDropdown, GlassLoupe, GlassMenu, GlassPanel, GlassSlider, GlassTabBar,
    GlassToggle,
};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut app = App::new()
        .set_app_title("yoru-glass")
        .set_window_size(760.0, 520.0)
        .with_wgpu_config(WgpuConfig::NO_BLOCKING);

    app.setup(|ui| {
        for (x, y, size, color) in [
            (40.0, 30.0, 220.0, 0xFFB454),
            (330.0, 90.0, 260.0, 0xE5484D),
            (180.0, 210.0, 190.0, 0x4C8DFF),
        ] {
            ui.frame(
                Frame::new(Size::Px(size), Size::Px(size), Color::hex(color))
                    .circle()
                    .at(Vec2::new(x, y)),
            );
        }

        GlassPanel::new(Size::Px(360.0), Size::Px(240.0))
            .at(Vec2::new(140.0, 120.0))
            .build(ui, |ui| {
                let column = StackLayout::vertical(Size::Fill, Size::Fill)
                    .gap(18.0)
                    .padding(24.0)
                    .align(Align::Center);
                ui.stack(column, |ui| {
                    let mut count = 0;
                    let button = GlassButton::new("Click me", 180.0, 44.0).build(ui);
                    let label = button.clone();
                    button.set_on_click(ui, move |ui| {
                        count += 1;
                        label.set_text(ui, &format!("Clicked {count} times"));
                    });
                    GlassToggle::new().build(ui);
                    GlassSlider::new(260.0).value(0.4).build(ui);
                });
            });

        GlassTabBar::new(["Home", "Search", "Library"], 110.0)
            .at(Vec2::new(150.0, 400.0))
            .build(ui);

        GlassDropdown::new(["Low", "Medium", "High"], 180.0)
            .selected(1)
            .at(Vec2::new(540.0, 40.0))
            .build(ui);

        let menu = GlassMenu::new(180.0)
            .item("Copy")
            .item("Paste")
            .item("Delete")
            .build();
        let button = GlassButton::new("Menu", 100.0, 40.0)
            .at(Vec2::new(20.0, 460.0))
            .build(ui);
        button.set_on_click(ui, move |ui| menu.open_below(ui, button.root.id));

        GlassLoupe::new(120.0).at(Vec2::new(560.0, 300.0)).build(ui);
    });

    app.run()
}
