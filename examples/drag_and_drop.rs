//! Dragging inside the window, out to other apps and in from them.
//!
//! - Drag the cards between the two boxes.
//! - Drag "Drag this text" or "Drag this file" into another app. Not on X11, where winit can't.
//! - Drag files from a file manager into the window.
//!
//! `cargo run --example drag_and_drop`

use std::{cell::RefCell, path::PathBuf, rc::Rc};
use yoru::{
    App, FrameHandle, TextHandle, Ui,
    input::{DragOut, DragPhase, DropPhase, FileDrop},
    raw_elements::frame::Frame,
    utils::{Color, Cursor, Size, Vec2},
    widgets::Text,
};

const BOX: Color = Color::hex(0x1E2028);
const OVER: Color = Color::hex(0x2B2E3A);
const CARD: Color = Color::hex(0x3A3F52);
const ACCENT: Color = Color::hex(0x8A5A22);

const BOXES: [(&str, f32); 2] = [("To do", 24.0), ("Done", 264.0)];
const CARDS: [&str; 3] = ["Write it", "Test it", "Ship it"];

/// A label that leaves the pointer to what it is on.
fn label(ui: &mut Ui, text: &str, at: (f32, f32)) -> TextHandle {
    Text::new(text)
        .selectable(false)
        .block_under(false)
        .at(at)
        .build(ui)
}

fn chip(width: f32, height: f32, color: Color, at: Vec2) -> Frame {
    let mut frame = Frame::new(Size::Px(width), Size::Px(height), color)
        .radius(10)
        .at(at);
    frame.cursor = Some(Cursor::Grab);
    frame
}

/// Puts every card under the ones before it in its box.
fn arrange(ui: &mut Ui, cards: &[(FrameHandle, usize)]) {
    let mut count = [0.0; BOXES.len()];
    for &(card, in_box) in cards {
        let at = Vec2::new(BOXES[in_box].1 + 10.0, 64.0 + 48.0 * count[in_box]);
        count[in_box] += 1.0;
        if let Some(mut frame) = card.get_mut(ui) {
            frame.geometry.offset = at;
        }
    }
}

/// The cards and the box each is in.
fn inside(ui: &mut Ui, status: TextHandle) {
    let cards: Rc<RefCell<Vec<(FrameHandle, usize)>>> = Rc::default();

    for (index, &(name, x)) in BOXES.iter().enumerate() {
        let area = ui.frame(
            Frame::new(Size::Px(216.0), Size::Px(220.0), BOX)
                .radius(14)
                .at(Vec2::new(x, 24.0)),
        );
        label(ui, name, (x + 14.0, 34.0));

        let cards = cards.clone();
        let _ = area.on_drop(ui, move |ui, area, event| {
            let color = match event.phase {
                DropPhase::Enter | DropPhase::Over => OVER,
                DropPhase::Leave | DropPhase::Drop => BOX,
            };
            if let Some(style) = area.get_style(ui) {
                style.color = color;
            }
            if event.phase == DropPhase::Drop
                && let Some(&card) = event.data::<usize>()
            {
                cards.borrow_mut()[card].1 = index;
                status.set_text(ui, &format!("{} is in {name}", CARDS[card]));
            }
        });
    }

    for (number, name) in CARDS.into_iter().enumerate() {
        let mut card = chip(196.0, 40.0, CARD, Vec2::ZERO);
        // over the boxes and the other cards, and not in the way of the box under the pointer
        card.geometry.layer = 1;
        card.block_under = false;
        let all = cards.clone();
        card.set_on_drag(move |ui, (_, mut geometry), drag| match drag.phase {
            DragPhase::Start => {
                let _ = ui.set_drag_data(number);
            }
            DragPhase::Move => geometry.offset += drag.delta,
            // into its new box, or back where it was
            DragPhase::End => arrange(ui, &all.borrow()),
        });
        let card = ui.frame(card);
        card.add(ui, |ui| {
            label(ui, name, (14.0, 10.0));
        });
        cards.borrow_mut().push((card, 0));
    }
    arrange(ui, &cards.borrow());
}

/// A chip that hands what `what` makes to the desktop.
fn out(
    ui: &mut Ui,
    status: TextHandle,
    name: &str,
    at: (f32, f32),
    what: impl Fn() -> DragOut + 'static,
) {
    let mut handle = chip(216.0, 44.0, ACCENT, Vec2::new(at.0, at.1));
    handle.set_on_drag(move |ui, _, drag| {
        // a few pixels first, so that a click is not taken for a drag
        if drag.phase != DragPhase::Move || drag.total.abs().max_element() <= 4.0 {
            return;
        }
        let drag = what().on_end(move |ui, dropped| {
            let said = match dropped {
                true => "Dropped in another app",
                false => "Not dropped",
            };
            status.set_text(ui, said);
        });
        let _ = ui.start_drag(drag);
    });
    let handle = ui.frame(handle);
    handle.add(ui, |ui| {
        label(ui, name, (14.0, 12.0));
    });
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    // something real to drag out
    let file: PathBuf = std::env::temp_dir().join("yoru-drag-example.txt");
    std::fs::write(&file, "Dragged out of a Yoru window.\n")?;

    let mut app = App::new()
        .set_app_title("Drag and drop")
        .set_window_size(504.0, 420.0);

    app.setup(move |ui| {
        let status = Text::new("Drag something").at((24.0, 340.0)).build(ui);
        inside(ui, status);

        out(ui, status, "Drag this text", (24.0, 268.0), || {
            DragOut::text("Hello from Yoru")
        });
        out(ui, status, "Drag this file", (264.0, 268.0), move || {
            DragOut::files([file.clone()])
        });

        let dropped = Text::new("Drop files anywhere in the window")
            .at((24.0, 376.0))
            .build(ui);
        ui.on_file_drop(move |ui, event| {
            let said = match event {
                FileDrop::Hover(path) => format!("Let go to drop {}", path.display()),
                FileDrop::Drop(path) => format!("Got {}", path.display()),
                FileDrop::Cancel => "Drop files anywhere in the window".to_string(),
            };
            dropped.set_text(ui, &said);
        });
    });
    app.run()
}
