//! An app that runs in the background: closing the window hides it, and the icon in the system
//! tray brings it back or quits.
//!
//! `cargo run --example tray`

use std::time::Duration;
use yoru::{
    App, TextHandle, Tray, Ui,
    widgets::{Button, Text},
};

/// An orange disc, 32 pixels across.
fn icon() -> Vec<u8> {
    let mut rgba = Vec::with_capacity(32 * 32 * 4);
    for y in 0..32 {
        for x in 0..32 {
            let (dx, dy) = (x as f32 - 15.5, y as f32 - 15.5);
            let alpha = ((15.0 - dx.hypot(dy)).clamp(0.0, 1.0) * 255.0) as u8;
            rgba.extend([255, 180, 84, alpha]);
        }
    }
    rgba
}

/// Counts on, hidden or not.
fn tick(ui: &mut Ui, label: TextHandle, seconds: u32) {
    label.set_text(ui, &format!("Running for {seconds} s"));
    ui.timeout(Duration::from_secs(1), move |ui| {
        tick(ui, label, seconds + 1)
    });
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut app = App::new()
        .set_app_title("Tray")
        .set_window_size(360.0, 200.0);

    app.setup(|ui| {
        let label = Text::new("").at((24.0, 24.0)).build(ui);
        tick(ui, label, 0);
        Button::new("Hide to tray", 160.0, 36.0)
            .at((24.0, 72.0))
            .on_click(|ui| ui.set_window_visible(false))
            .build(ui);

        let tray = Tray::new(icon(), 32, 32)
            .tooltip("Yoru tray example")
            .item("Show")
            .item("Hide")
            .separator()
            .item("Quit")
            .on_click(|ui| ui.set_window_visible(true))
            .on_select(|ui, item| match item {
                0 => ui.set_window_visible(true),
                1 => ui.set_window_visible(false),
                _ => ui.close(),
            });
        if let Err(error) = ui.set_tray(tray) {
            eprintln!("{error}");
            return;
        }
        ui.set_run_in_background(true);
    });
    app.run()
}
