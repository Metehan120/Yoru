//! Many changes to the element arena, one after another, all by handle.
//!
//! A handle is `Copy`, so it can be kept anywhere. Each `*_mut` call borrows the arena only while its
//! result lives, so one callback can add, change and remove as much as it likes in order.

use yoru::{
    App, FrameHandle, StackHandle, TextHandle, Ui,
    layout::StackLayout,
    utils::{Color, Size, Vec2},
    widgets::{ACCENT, Button, Panel, Text},
};

const BG: Color = Color::hex(0x111111);
const ROW: Color = Color::hex(0x242424);

/// The ids of one row: its box and the text inside.
#[derive(Clone, Copy)]
struct Row {
    frame: FrameHandle,
    label: TextHandle,
}

#[derive(Default)]
struct List {
    rows: Vec<Row>,
    /// The last row removed, kept to show that its id is dead.
    removed: Option<Row>,
    added: u32,
}

fn add(ui: &mut Ui, parent: StackHandle, list: &mut List) {
    list.added += 1;
    let name = format!("row {}", list.added);
    ui.child_of(parent, |ui| {
        let mut label = None;
        let frame = Panel::new(Size::Fill, Size::Px(32.0), ROW).build(ui, |ui| {
            label = Some(Text::new(&name).at(Vec2::new(10.0, 6.0)).build(ui));
        });
        if let Some(label) = label {
            list.rows.push(Row { frame, label });
        }
    });
}

fn remove_first(ui: &mut Ui, list: &mut List) {
    if !list.rows.is_empty() {
        let row = list.rows.remove(0);
        // takes the children with it
        let _ = ui.remove_element(row.frame);
        list.removed = Some(row);
    }
}

/// Renames every row, and highlights the last one.
fn renumber(ui: &mut Ui, list: &List) {
    for (i, row) in list.rows.iter().enumerate() {
        let last = i + 1 == list.rows.len();
        row.label.set_text(ui, &format!("position {i}"));
        if let Some(mut frame) = ui.frame_mut(row.frame) {
            frame.style.color = if last { ACCENT } else { ROW };
        }
        if let Some(mut text) = ui.text_mut(row.label) {
            text.style.color = Color::hex(if last { 0x15130E } else { 0xFFFFFF });
        }
    }
}

fn report(ui: &mut Ui, status: TextHandle, list: &List) {
    let stale = match list.removed {
        // a slot may be used again, but an old id never reaches the new element
        Some(row) if ui.text_mut(row.label).is_none() => "removed id answers None",
        Some(_) => "removed id is still alive",
        None => "nothing removed yet",
    };
    status.set_text(ui, &format!("{} rows, {stale}", list.rows.len()));
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut app = App::new()
        .set_app_title("mutations")
        .set_window_size(420.0, 520.0);

    app.setup_with(List::default(), |ui, state| {
        Panel::new(Size::Fill, Size::Fill, BG).build(ui, |ui| {
            let status = Text::new("press the button")
                .at(Vec2::new(20.0, 20.0))
                .build(ui);

            let button_at = Vec2::new(20.0, 52.0);
            let mut rows = None;
            Panel::new(Size::Px(380.0), Size::Px(400.0), BG)
                .at(Vec2::new(20.0, 104.0))
                .build(ui, |ui| {
                    let layout = StackLayout::vertical(Size::Fill, Size::Fill).gap(6.0);
                    rows = Some(ui.stack(layout, |_| {}));
                });
            let Some(rows) = rows else { return };

            Button::new("Add 3, drop 1", 180.0, 40.0)
                .at(button_at)
                .on_click(move |ui| {
                    let list = &mut state.borrow_mut();
                    // each step sees what the one before it did
                    for _ in 0..3 {
                        add(ui, rows, list);
                    }
                    remove_first(ui, list);
                    renumber(ui, list);
                    report(ui, status, list);
                })
                .build(ui);
        });
    });

    app.run()
}
