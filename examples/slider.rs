use std::{cell::Cell, rc::Rc};

use yoru::{
    App,
    elements::{frame::Frame, text::Label},
    utils::{Color, Size, Vec2},
    widgets::{Slider, SliderStyle},
};

const BG: Color = Color::hex(0x0F1014);
const WHITE: Color = Color::hex(0xFFFFFF);
const MUTED: Color = Color::hex(0x9A9DAA);

fn rgb(c: [f32; 3]) -> Color {
    Color::rgb(
        (c[0] * 255.0) as u8,
        (c[1] * 255.0) as u8,
        (c[2] * 255.0) as u8,
    )
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut app = App::new().set_app_title("slider".to_string());

    app.setup(|ui| {
        let root = ui.frame(Frame::new(Size::Fill, Size::Fill, BG));

        ui.child_of(root, |ui| {
            let channels = Rc::new(Cell::new([0.49, 0.36, 1.0]));

            let swatch = ui.frame(
                Frame::new(Size::Px(380.0), Size::Px(100.0), rgb(channels.get()))
                    .radius(14)
                    .at(Vec2::new(40.0, 40.0)),
            );

            let tints = [
                ("R", Color::hex(0xE5484D)),
                ("G", Color::hex(0x30A46C)),
                ("B", Color::hex(0x3E63DD)),
            ];
            for (i, (name, tint)) in tints.into_iter().enumerate() {
                let y = 170.0 + i as f32 * 44.0;
                ui.text_label(
                    Label::new(
                        name.to_string(),
                        Size::Px(24.0),
                        Size::Px(24.0),
                        16.0,
                        MUTED,
                    )
                    .at(Vec2::new(40.0, y)),
                );
                let value = ui.text_label(
                    Label::new(
                        ((channels.get()[i] * 255.0) as u8).to_string(),
                        Size::Px(40.0),
                        Size::Px(24.0),
                        16.0,
                        WHITE,
                    )
                    .at(Vec2::new(390.0, y)),
                );

                let channels = channels.clone();
                Slider::new(280.0)
                    .at(Vec2::new(70.0, y))
                    .value(channels.get()[i])
                    .style(SliderStyle {
                        fill: tint,
                        ..SliderStyle::default()
                    })
                    .on_change(move |ui, t| {
                        let mut c = channels.get();
                        c[i] = t;
                        channels.set(c);
                        if let Some(f) = ui.frame_mut(swatch) {
                            f.style.color = rgb(c);
                        }
                        if let Some(l) = ui.text_mut(value) {
                            l.text = ((t * 255.0) as u8).to_string().into();
                        }
                    })
                    .build(ui);
            }
        });
    });

    app.run()
}
