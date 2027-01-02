//! A tree for a screen reader, built by hand:
//! `cargo run --example screen_reader --features accessibility`

use yoru::{
    App, TextHandle, Ui,
    access::{Access, Role},
    utils::Vec2,
    widgets::{Button, Text},
};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut app = App::new()
        .set_app_title("screen reader")
        .set_window_size(320.0, 160.0);
    app.setup(|ui| {
        let title = Text::new("Counter").at((20.0, 20.0)).build(ui);
        let count = Text::new("0").at((20.0, 60.0)).build(ui);
        let add = Button::new("Add", 100.0, 36.0)
            .at(Vec2::new(20.0, 100.0))
            .build(ui);

        let mut n = 0;
        add.set_on_click(ui, move |ui| {
            n += 1;
            if let Some(mut text) = ui.text_mut(count) {
                text.text = n.to_string().into();
            }
            say_count(ui, count, n);
        });

        ui.access(title, Access::new(Role::Heading).label("Counter"));
        say_count(ui, count, 0);
        ui.access(add.root, Access::new(Role::Button).label("Add"));
        ui.access_root([title.id, count.id, add.root.id]);
    });
    app.run()
}

/// What is told of a node does not follow it by itself.
fn say_count(ui: &mut Ui, count: TextHandle, n: i32) {
    ui.access(count, Access::new(Role::Status).label(format!("Count {n}")));
}
