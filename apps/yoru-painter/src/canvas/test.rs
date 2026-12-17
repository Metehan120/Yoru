use yoru::utils::Vec2;

use super::*;

fn pixel(canvas: &Canvas, x: u32, y: u32) -> [u8; 3] {
    let at = ((y * WIDTH + x) * 4) as usize;
    [
        canvas.pixels[at],
        canvas.pixels[at + 1],
        canvas.pixels[at + 2],
    ]
}

#[test]
fn a_line_paints_between_its_ends_and_nowhere_else() {
    let mut canvas = Canvas::new();
    canvas.line(Vec2::new(10.0, 10.0), Vec2::new(50.0, 10.0), 3.0, [0, 0, 0]);
    assert_eq!(pixel(&canvas, 30, 10), [0, 0, 0]);
    assert_eq!(pixel(&canvas, 30, 20), PAPER);
}

#[test]
fn a_line_outside_the_picture_changes_nothing() {
    let mut canvas = Canvas::new();
    let out = Vec2::new(-100.0, -100.0);
    assert_eq!(canvas.line(out, out, 5.0, [0, 0, 0]), None);
}

#[test]
fn undo_and_redo_go_back_and_forth() {
    let mut canvas = Canvas::new();
    let at = Vec2::new(5.0, 5.0);
    canvas.checkpoint();
    canvas.line(at, at, 2.0, [255, 0, 0]);
    assert!(canvas.undo());
    assert_eq!(pixel(&canvas, 5, 5), PAPER);
    assert!(canvas.redo());
    assert_eq!(pixel(&canvas, 5, 5), [255, 0, 0]);
    assert!(!canvas.redo());
}
