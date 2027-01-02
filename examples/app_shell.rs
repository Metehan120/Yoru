//! The parts around an app: a menu bar with shortcuts, a tree and an SVG icon.
//!
//! `cargo run --example app_shell --features svg`

use yoru::{
    App,
    input::Shortcut,
    utils::{Color, Vec2},
    widgets::{Menu, MenuBar, Svg, Text, TreeView},
};

const FOLDER: &str = r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 16 16"><path d="M1 3h5l2 2h7v8H1z"/></svg>"#;

/// A folder holds ten times its number and up, two levels down.
fn children(node: u64) -> Vec<u64> {
    match node {
        1..100 => (node * 10..node * 10 + 4).collect(),
        _ => Vec::new(),
    }
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut app = App::new()
        .set_app_title("App shell")
        .set_window_size(640.0, 420.0);

    app.setup(|ui| {
        let status = Text::new("Nothing picked")
            .at(Vec2::new(280.0, 60.0))
            .build(ui);
        let file = Menu::new(220.0)
            .item("New")
            .shortcut(Shortcut::cmd('n'))
            .item("Save")
            .shortcut(Shortcut::cmd('s'))
            .separator()
            .item("Quit")
            .shortcut(Shortcut::cmd('q'))
            .on_select(move |ui, index| match index {
                0 => status.set_text(ui, "New"),
                1 => status.set_text(ui, "Saved"),
                _ => ui.close(),
            });
        let view = Menu::new(220.0)
            .item("Zoom in")
            .shortcut(Shortcut::cmd('+'))
            .item("Zoom out")
            .shortcut(Shortcut::cmd('-'))
            .on_select(|ui, index| {
                let step = if index == 0 { 0.1 } else { -0.1 };
                let scale = (ui.scale_factor() + step).clamp(0.5, 3.0);
                ui.set_scale_factor(scale);
            });
        MenuBar::new()
            .menu("File", file)
            .menu("View", view)
            .build(ui);

        TreeView::new(260.0, 388.0)
            .at(Vec2::new(0.0, 32.0))
            .roots([1, 2, 3])
            .open([1])
            .children(children)
            .row(|ui, node| {
                if node < 100 {
                    Svg::new(FOLDER)
                        .size(16.0, 16.0)
                        .tint(Color::hex(0xFFB454))
                        .build(ui);
                }
                Text::new(&format!("Item {node}")).build(ui);
            })
            .on_select(move |ui, node| status.set_text(ui, &format!("Item {node}")))
            .build(ui);
    });
    app.run()
}
