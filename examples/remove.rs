use std::{cell::RefCell, error::Error, rc::Rc};

use yoru::{
    app::App,
    elements::{NodeId, frame::Frame, layout::VerticalLayout, text::Label},
    utils::{Color, Size, Vec2},
};

const BG: Color = Color::hex(0x0F1014);
const IDLE: Color = Color::hex(0x22242C);
const ACTIVE: Color = Color::hex(0x7C5CFF);
const WHITE: Color = Color::hex(0xFFFFFF);

fn main() -> Result<(), Box<dyn Error>> {
    let mut app = App::new();

    app.setup(|ui| {
        let items: Rc<RefCell<Vec<NodeId>>> = Default::default();
        let root = ui.frame(Frame::new(Size::Fill, Size::Fill, BG));

        ui.child_of(root, |ui| {
            // the list
            let list =
                ui.frame(Frame::new(Size::Px(300.0), Size::Fill, BG).at(Vec2::new(20.0, 80.0)));
            ui.child_of(list, |ui| {
                ui.vertical(VerticalLayout::new(Size::Fill, Size::Auto).gap(8.0), |ui| {
                    for i in 0..8 {
                        let item = ui.frame(Frame::new(Size::Fill, Size::Px(40.0), IDLE).radius(8));
                        items.borrow_mut().push(item);

                        ui.child_of(item, |ui| {
                            ui.text_label(
                                Label::new(
                                    format!("Item {i}"),
                                    Size::Fill,
                                    Size::Px(24.0),
                                    15.0,
                                    WHITE,
                                )
                                .at(Vec2::new(14.0, 10.0)),
                            );
                        });
                    }
                });
            });

            // the button: removes the last item (its label goes with it)
            let mut button = Frame::new(Size::Px(160.0), Size::Px(40.0), ACTIVE)
                .radius(8)
                .at(Vec2::new(20.0, 20.0));

            let items = items.clone();
            button.set_on_click(move |ui, _| {
                if let Some(id) = items.borrow_mut().pop() {
                    ui.remove_element(id);
                }
            });

            let button = ui.frame(button);
            ui.child_of(button, |ui| {
                ui.text_label(
                    Label::new(
                        "Remove last".to_string(),
                        Size::Fill,
                        Size::Px(24.0),
                        15.0,
                        WHITE,
                    )
                    .at(Vec2::new(14.0, 10.0)),
                );
            });
        });
    });

    app.run()?;
    Ok(())
}
