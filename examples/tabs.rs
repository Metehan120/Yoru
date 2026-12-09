use yoru::{
    App,
    raw_elements::frame::Frame,
    utils::{Color, Size, Vec2},
    widgets::{Checkbox, ProgressBar, Slider, Tabs, Text, Toggle},
};

const BG: Color = Color::hex(0x0F1014);
const MUTED: Color = Color::hex(0x9A9DAA);

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut app = App::new().set_app_title("tabs".to_string());

    app.setup(|ui| {
        let root = ui.frame(Frame::new(Size::Fill, Size::Fill, BG));

        ui.child_of(root, |ui| {
            let status = Text::new("tab: Overview")
                .color(MUTED)
                .width(Size::Px(400.0))
                .at(Vec2::new(40.0, 330.0))
                .build(ui);

            Tabs::new(480.0, 260.0)
                .at(Vec2::new(40.0, 40.0))
                .tab("Overview", |ui| {
                    Text::new("A tab set built from frames.")
                        .at(Vec2::new(0.0, 20.0))
                        .build(ui);
                    Text::new("Only one page is visible at a time.")
                        .color(MUTED)
                        .at(Vec2::new(0.0, 50.0))
                        .build(ui);
                })
                .tab("Controls", |ui| {
                    Toggle::new().at(Vec2::new(0.0, 20.0)).on(true).build(ui);
                    Checkbox::new("A checkbox", 200.0)
                        .at(Vec2::new(0.0, 60.0))
                        .build(ui);
                    Slider::new(240.0)
                        .at(Vec2::new(0.0, 100.0))
                        .value(0.4)
                        .build(ui);
                })
                .tab("Progress", |ui| {
                    ProgressBar::new(300.0)
                        .at(Vec2::new(0.0, 24.0))
                        .value(0.72)
                        .build(ui);
                    ProgressBar::new(300.0)
                        .at(Vec2::new(0.0, 56.0))
                        .value(0.3)
                        .build(ui);
                })
                .on_change(move |ui, i| {
                    if let Some(mut l) = ui.text_mut(status) {
                        l.text = format!("tab: {}", ["Overview", "Controls", "Progress"][i]).into();
                    }
                })
                .build(ui);
        });
    });

    app.run()
}
