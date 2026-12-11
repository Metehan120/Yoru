use yoru::{
    App,
    raw_elements::frame::Frame,
    utils::{Color, Size, Vec2},
    widgets::{HoverArea, HoverAreaStyle, Rect, Text},
};

const BG: Color = Color::hex(0x0F1014);
const MUTED: Color = Color::hex(0x9A9DAA);

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut app = App::new().set_app_title("hover".to_string());

    app.setup(|ui| {
        let root = ui.frame(Frame::new(Size::Fill, Size::Fill, BG));

        ui.child_of(root, |ui| {
            let readout = Text::new("move the cursor over the area")
                .color(MUTED)
                .width(Size::Px(420.0))
                .at(Vec2::new(40.0, 300.0))
                .build(ui);
            let readout_leave = readout;

            HoverArea::new(Size::Px(420.0), Size::Px(240.0))
                .at(Vec2::new(40.0, 40.0))
                .style(HoverAreaStyle {
                    border_width: 1.0,
                    border_color: Color::hex(0x2A2D38),
                    radius: 14,
                    ..HoverAreaStyle::default()
                })
                .on_move(move |ui, pointer| {
                    let n = pointer.normalized();
                    if let Some(mut l) = ui.text_mut(readout) {
                        l.text = format!(
                            "x {:.0}  y {:.0}   ({:.0}%, {:.0}%)",
                            pointer.local.x(),
                            pointer.local.y(),
                            n.x() * 100.0,
                            n.y() * 100.0
                        )
                        .into();
                    }
                })
                .on_leave(move |ui| {
                    if let Some(mut l) = ui.text_mut(readout_leave) {
                        l.text = "left the area".to_string().into();
                    }
                })
                .build(ui, |ui| {
                    Rect::new(Size::Px(420.0), Size::Px(240.0), Color::hex(0xFFB454))
                        .gradient(Color::hex(0x3FA9FF), 135.0)
                        .radius(14)
                        .build(ui);
                });
        });
    });

    app.run()
}
