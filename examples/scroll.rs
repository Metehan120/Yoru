use std::error::Error;

use yoru::{
    app::App,
    elements::{frame::Frame, layout::VerticalLayout, text::Label},
    utils::{Color, Size, Vec2},
};

const BG: Color = Color::hex(0x0F1014);
const PANEL: Color = Color::hex(0x17181E);
const IDLE: Color = Color::hex(0x22242C);
const ACTIVE: Color = Color::hex(0x7C5CFF);
const WHITE: Color = Color::hex(0xFFFFFF);

const COUNT: usize = 30;
const ITEM_H: f32 = 44.0;
const GAP: f32 = 8.0;

fn main() -> Result<(), Box<dyn Error>> {
    let mut app = App::new();

    app.setup(|ui| {
        let root = ui.frame(Frame::new(Size::Fill, Size::Fill, BG));

        ui.child_of(root, |ui| {
            // 360x400 scroll area with a 20 px margin
            let area = ui.frame(
                Frame::new(Size::Px(360.0), Size::Px(400.0), PANEL)
                    .radius(12)
                    .at(Vec2::new(20.0, 20.0))
                    .scrollable(true),
            );

            ui.child_of(area, |ui| {
                // the content needs a fixed Px height, taller than the area
                let content_h = COUNT as f32 * ITEM_H + (COUNT - 1) as f32 * GAP;
                let column = VerticalLayout::new(Size::Fill, Size::Px(content_h)).gap(GAP);

                ui.vertical(column, |ui| {
                    for i in 0..COUNT {
                        let mut item = Frame::new(Size::Fill, Size::Px(ITEM_H), IDLE).radius(8);

                        let mut on = false;
                        item.set_on_click(move |_, (style, _)| {
                            on = !on;
                            style.color = if on { ACTIVE } else { IDLE };
                        });

                        let item = ui.frame(item);
                        ui.child_of(item, |ui| {
                            ui.text_label(
                                Label::new(
                                    format!("Item {i}"),
                                    Size::Fill,
                                    Size::Px(24.0),
                                    15.0,
                                    WHITE,
                                )
                                .at(Vec2::new(14.0, 11.0)),
                            );
                        });
                    }
                });
            });
        });
    });

    app.run()?;
    Ok(())
}
