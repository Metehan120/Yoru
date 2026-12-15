//! A `Splitter` with a `RadioGroup` on one side and, on the other, an area with a right-click
//! `Menu` and a button that opens a `Modal`.

use yoru::{
    App,
    input::{MouseButton, MouseKind},
    raw_elements::frame::Frame,
    utils::{Color, Size, Vec2},
};
use yoru::widgets::{Button, Menu, Modal, Panel, RadioGroup, Rect, Splitter, Text};

const BG: Color = Color::hex(0x0F1014);
const PANEL: Color = Color::hex(0x181A20);
const MUTED: Color = Color::hex(0x9A9DAA);

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut app = App::new().set_app_title("panes".to_string());

    app.setup(|ui| {
        let root = ui.frame(Frame::new(Size::Fill, Size::Fill, BG));

        ui.child_of(root, |ui| {
            let status = Text::new("right click the area, or press Delete")
                .color(MUTED)
                .width(Size::Px(420.0))
                .at(Vec2::new(24.0, 24.0))
                .build(ui);

            let confirm = Modal::new(Size::Px(320.0), Size::Px(150.0))
                .on_close(move |ui| Text::set_text(ui, status, "dismissed"))
                .build(ui, |ui| {
                    Text::new("Delete everything?")
                        .at(Vec2::new(24.0, 24.0))
                        .build(ui);
                    Text::new("Escape or a click outside cancels.")
                        .color(MUTED)
                        .width(Size::Px(272.0))
                        .at(Vec2::new(24.0, 56.0))
                        .build(ui);
                });
            let (yes, no) = (confirm.clone(), confirm.clone());
            ui.child_of(confirm.card, |ui| {
                Button::new("Delete", 120.0, 36.0)
                    .at(Vec2::new(24.0, 96.0))
                    .on_click(move |ui| {
                        Text::set_text(ui, status, "deleted");
                        yes.close(ui);
                    })
                    .build(ui);
                Button::new("Cancel", 120.0, 36.0)
                    .at(Vec2::new(176.0, 96.0))
                    .on_click(move |ui| no.close(ui))
                    .build(ui);
            });

            let menu = Menu::new(170.0)
                .item("Rename")
                .item("Duplicate")
                .separator()
                .disabled_item("Paste")
                .item("Delete")
                .on_select(move |ui, index| {
                    let name = ["Rename", "Duplicate", "Paste", "Delete"][index];
                    Text::set_text(ui, status, &format!("picked {name}"));
                })
                .build();

            Splitter::horizontal(Size::Fill, Size::Fill)
                .first_size(220.0)
                .min_sizes(140.0, 240.0)
                .at(Vec2::new(0.0, 64.0))
                .build(
                    ui,
                    |ui| {
                        Panel::new(Size::Fill, Size::Fill, PANEL).build(ui, |ui| {
                            RadioGroup::new(["Small", "Medium", "Large"], 180.0)
                                .selected(1)
                                .at(Vec2::new(20.0, 20.0))
                                .on_change(move |ui, index| {
                                    let size = ["small", "medium", "large"][index];
                                    Text::set_text(ui, status, &format!("size: {size}"));
                                })
                                .build(ui);
                        });
                    },
                    |ui| {
                        Rect::new(Size::Fill, Size::Fill, BG)
                            .on_mouse(move |ui, _, event| {
                                if event.kind == MouseKind::Press(MouseButton::Right) {
                                    menu.open_at(ui, event.cursor);
                                }
                            })
                            .build(ui);
                        Button::new("Delete…", 120.0, 36.0)
                            .at(Vec2::new(24.0, 24.0))
                            .on_click(move |ui| confirm.open(ui))
                            .build(ui);
                    },
                );
        });
    });

    app.run()
}
