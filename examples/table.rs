//! A table of 100,000 made up files: click a header to sort, drag its edge to resize the column,
//! and select a row with the mouse or the arrow keys.

use std::{cell::RefCell, rc::Rc};

use yoru::{
    App, Ui,
    layout::StackLayout,
    utils::{Color, Size},
    widgets::{Button, Panel, ProgressBar, Table, Text},
};

const BG: Color = Color::hex(0x0F1014);
const MUTED: Color = Color::hex(0x9A9DAA);
const COUNT: usize = 100_000;
const KINDS: [&str; 5] = ["Image", "Music", "Video", "Document", "Archive"];

struct File {
    number: usize,
    kind: &'static str,
    kilobytes: usize,
    /// From 0 to 1.
    synced: f32,
}

fn files() -> Vec<File> {
    // scattered, but the same every time
    let scatter = |i: usize, by: usize| i.wrapping_mul(by) >> 7;
    (0..COUNT)
        .map(|number| File {
            number,
            kind: KINDS[scatter(number, 7_919) % KINDS.len()],
            kilobytes: scatter(number, 104_729) % 90_000 + 1,
            synced: (scatter(number, 15_485_863) % 101) as f32 / 100.0,
        })
        .collect()
}

fn cell(ui: &mut Ui, file: &File, column: usize) {
    let text = match column {
        0 => format!("file {:06}", file.number),
        1 => file.kind.to_string(),
        2 => format!("{} kB", file.kilobytes),
        // any widget can be in a cell
        _ => {
            ProgressBar::new(110.0).value(file.synced).build(ui);
            return;
        }
    };
    let color = if column == 0 { Color::WHITE } else { MUTED };
    Text::new(&text).font_size(14.0).color(color).build(ui);
}

fn build(ui: &mut Ui) {
    let files = Rc::new(RefCell::new(files()));
    let page = StackLayout::vertical(Size::Fill, Size::Fill)
        .padding(24.0)
        .gap(16.0);
    ui.stack(page, |ui| {
        let status = Text::new("Nothing selected").color(MUTED).build(ui);

        let mut buttons = None;
        ui.stack(
            StackLayout::horizontal(Size::Fill, Size::Px(34.0)).gap(8.0),
            |ui| {
                buttons = ["First", "Middle", "Last"]
                    .map(|name| Button::new(name, 90.0, 34.0).build(ui))
                    .into();
            },
        );

        let (cells, sorted) = (files.clone(), files.clone());
        let table = Table::new(Size::Fill, Size::Fill)
            .column("Name", 260.0)
            .column("Kind", 140.0)
            .column("Size", 140.0)
            .column("Synced", 150.0)
            .count(COUNT)
            .cell(move |ui, row, column| cell(ui, &cells.borrow()[row], column))
            .on_sort(move |_, sort| {
                let mut files = sorted.borrow_mut();
                match sort.column {
                    0 => files.sort_by_key(|file| file.number),
                    1 => files.sort_by_key(|file| file.kind),
                    2 => files.sort_by_key(|file| file.kilobytes),
                    _ => files.sort_by(|a, b| a.synced.total_cmp(&b.synced)),
                }
                if !sort.ascending {
                    files.reverse();
                }
            })
            .on_select(move |ui, row| {
                let file = &files.borrow()[row];
                let text = format!("file {:06}, row {row}", file.number);
                Text::set_text(ui, status, &text);
            })
            .build(ui);

        for (button, row) in buttons.into_iter().flatten().zip([0, COUNT / 2, COUNT - 1]) {
            let table = table.clone();
            button.set_on_click(ui, move |ui| {
                table.select(ui, Some(row));
                table.scroll_to_row(ui, row);
            });
        }
    });
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut app = App::new()
        .set_app_title("table".to_string())
        .set_window_size(760.0, 640.0);
    app.setup(|ui| {
        Panel::new(Size::Fill, Size::Fill, BG).build(ui, build);
    });
    app.run()
}
