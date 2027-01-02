//! Drag to scroll and autoscroll. Drag a list and let go to make it glide, click a row without
//! moving to pick it, or click a list with the middle button and move away from there.
//!
//! The slider sets how long the first two lists glide. The third has a time of its own.

use std::time::Duration;

use yoru::{
    App, TextHandle, Ui,
    utils::{Color, Size, Vec2},
    widgets::{Panel, ScrollArea, Slider, Text, VirtualList},
};

const BG: Color = Color::hex(0x0F1014);
const CARD: Color = Color::hex(0x181A20);
const ROW: Color = Color::hex(0x252A3A);
const HOVER: Color = Color::hex(0x343B52);
const MUTED: Color = Color::hex(0x9A9DAA);

const WIDTH: f32 = 260.0;
const HEIGHT: f32 = 380.0;
const TOP: f32 = 150.0;

fn left(column: usize) -> f32 {
    40.0 + column as f32 * (WIDTH + 30.0)
}

fn title(ui: &mut Ui, column: usize, name: &str) {
    Text::new(name)
        .color(MUTED)
        .at((left(column), TOP - 28.0))
        .build(ui);
}

/// A row that says in `picked` that it was clicked, which a drag does not do.
fn row(ui: &mut Ui, name: String, size: Vec2, picked: TextHandle) {
    let label = name.clone();
    Panel::new(Size::Px(size.x()), Size::Px(size.y()), ROW)
        .radius(8)
        .hover(HOVER)
        .on_click(move |ui| {
            picked.set_text(ui, format!("Clicked {name}"));
        })
        .build(ui, |ui| {
            Text::new(&label).at((12.0, 10.0)).build(ui);
        });
}

fn setup(ui: &mut Ui) {
    ui.set_autoscroll(true);

    let picked = Text::new("Nothing clicked yet").at((40.0, 30.0)).build(ui);
    let time = Text::new("Glides for 1000 ms")
        .color(MUTED)
        .at((40.0, 70.0))
        .build(ui);
    ui.set_drag_scroll_time(Duration::from_millis(1000));

    title(ui, 0, "A list, the window's time");
    VirtualList::new(WIDTH, HEIGHT)
        .at((left(0), TOP))
        .drag_scroll(true)
        .count(10_000)
        .row(move |ui, i, _| row(ui, format!("row {i}"), Vec2::new(WIDTH, 40.0), picked))
        .build(ui);

    title(ui, 1, "Sideways, the window's time");
    ScrollArea::new(Size::Px(WIDTH), Size::Px(HEIGHT))
        .at((left(1), TOP))
        .color(CARD)
        .horizontal(true)
        .drag_scroll(true)
        .gap(10.0)
        .padding(10.0)
        .build(ui, |ui| {
            for i in 0..40 {
                let size = Vec2::new(140.0, HEIGHT - 20.0);
                row(ui, format!("card {i}"), size, picked);
            }
        });

    title(ui, 2, "Its own time, 3 seconds");
    ScrollArea::new(Size::Px(WIDTH), Size::Px(HEIGHT))
        .at((left(2), TOP))
        .color(CARD)
        .drag_scroll(true)
        .drag_scroll_time(Duration::from_secs(3))
        .gap(10.0)
        .padding(10.0)
        .build(ui, |ui| {
            for i in 0..200 {
                row(
                    ui,
                    format!("item {i}"),
                    Vec2::new(WIDTH - 20.0, 40.0),
                    picked,
                );
            }
        });

    Slider::new(WIDTH)
        .value(1.0 / 3.0)
        .at((left(1), 66.0))
        .on_change(move |ui, value| {
            // all the way to the left is no glide at all
            let millis = (value * 3000.0) as u64;
            ui.set_drag_scroll_time(Duration::from_millis(millis));
            time.set_text(ui, format!("Glides for {millis} ms"));
        })
        .build(ui);
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut app = App::new()
        .set_app_title("drag to scroll".to_string())
        .set_window_size(920.0, 570.0);
    app.setup(|ui| {
        Panel::new(Size::Fill, Size::Fill, BG).build(ui, setup);
    });
    app.run()
}
