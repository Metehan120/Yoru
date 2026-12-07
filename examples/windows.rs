use std::{cell::Cell, rc::Rc};

use yoru::{
    App, Ui, WindowId, WindowOptions,
    utils::{Color, Size, Vec2},
    widgets::{Button, Panel, Text},
};

const BG: Color = Color::hex(0x0F1014);

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut app = App::new()
        .set_app_title("windows")
        .set_window_size(420.0, 220.0);

    app.setup(|ui| {
        let count = Rc::new(Cell::new(0));
        Panel::new(Size::Fill, Size::Fill, BG).build(ui, |ui| {
            let readout = Text::new("No window has reported yet")
                .at(Vec2::new(24.0, 24.0))
                .build(ui);
            Button::new("Open a window", 160.0, 40.0)
                .at(Vec2::new(24.0, 72.0))
                .on_click(move |ui| {
                    count.set(count.get() + 1);
                    open(ui, count.get(), readout);
                })
                .build(ui);
        });
    });

    app.run()
}

fn open(ui: &mut Ui, number: u32, readout: yoru::raw_elements::NodeId) {
    let options = WindowOptions::new(format!("window {number}")).size(320.0, 200.0);
    ui.open_window(options, |ui| {
        Panel::new(Size::Fill, Size::Fill, BG).build(ui, |ui| {
            Button::new("Say hello", 160.0, 40.0)
                .at(Vec2::new(24.0, 24.0))
                .on_click(move |ui| {
                    ui.in_window(WindowId::MAIN, move |ui| {
                        Text::set_text(ui, readout, &format!("Hello from window {number}"));
                    });
                })
                .build(ui);
            Button::new("Close", 160.0, 40.0)
                .at(Vec2::new(24.0, 80.0))
                .on_click(|ui| ui.close())
                .build(ui);
        });
    });
}
