//! Renders the frames of the demo on the website: the program shown there, clicked twice.
//!
//! `cargo run --example website_demo`

use std::{error::Error, time::Duration};

use yoru::{
    Headless,
    input::MouseButton,
    utils::Vec2,
    widgets::{Button, GlobalWidgetTheme, Text, WidgetTheme},
};

fn main() -> Result<(), Box<dyn Error>> {
    std::fs::create_dir_all("website/img/demo")?;

    for name in ["dark", "light"] {
        GlobalWidgetTheme::set_theme((name == "light").then(WidgetTheme::light));

        let mut app = Headless::new(260.0, 128.0, 2.0)?;
        app.setup(|ui| {
            let status = Text::new("idle").at(Vec2::new(20.0, 20.0)).build(ui);

            let mut clicks = 0;
            Button::new("Click me", 200.0, 48.0)
                .at(Vec2::new(20.0, 60.0))
                .on_click(move |ui| {
                    clicks += 1;
                    status.set_text(ui, &format!("clicked {clicks} times"));
                })
                .build(ui);
        });

        let mut frame = 0;
        let mut save = |app: &mut Headless| -> Result<(), Box<dyn Error>> {
            app.advance(Duration::from_millis(400));
            app.screenshot()?
                .save_png(format!("website/img/demo/{name}-{frame}.png"))?;
            frame += 1;
            Ok(())
        };

        save(&mut app)?;
        app.move_to(150.0, 88.0);
        save(&mut app)?;
        for _ in 0..2 {
            app.mouse_down(MouseButton::Left);
            save(&mut app)?;
            app.mouse_up(MouseButton::Left);
            save(&mut app)?;
        }
    }

    Ok(())
}
