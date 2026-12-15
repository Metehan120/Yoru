//! Bad Apple, drawn with nothing but frames: a grid of 80 by 60 of them by default, each one a pixel. ffmpeg
//! decodes the video to gray bytes on a thread, and a timer sets the color of the cells that
//! changed.
//!
//! `cargo run --release --example bad_apple -- path/to/bad_apple.mp4 [columns]`
//!
//! The columns are 80 unless given, and the rows are three quarters of them. The picture is 640
//! pixels wide, so 80, 160 or 320 columns (4,800, 19,200 or 76,800 nodes) have whole-pixel cells.
//!
//! The sound is played by ffplay on the side, since yoru has none.

use std::{
    cell::RefCell,
    io::Read,
    process::{Child, Command, Stdio},
    rc::Rc,
    sync::mpsc,
    thread,
    time::{Duration, Instant},
};

use yoru::{
    App,
    raw_elements::frame::Frame,
    utils::{Color, Size, Vec2},
};

const WIDTH: f32 = 640.0;
const FPS: f64 = 30.0;
const BG: Color = Color::hex(0x0F1014);

fn quiet(program: &str, args: &[&str]) -> Command {
    let mut command = Command::new(program);
    command
        .args(args)
        .stdin(Stdio::null())
        .stderr(Stdio::null());
    command
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let Some(path) = std::env::args().nth(1) else {
        eprintln!("usage: bad_apple <video file> [columns]");
        return Ok(());
    };
    let columns: usize = std::env::args()
        .nth(2)
        .and_then(|columns| columns.parse().ok())
        .filter(|&columns| columns >= 4)
        .unwrap_or(80);
    let rows = columns * 3 / 4;
    let cell_size = WIDTH / columns as f32;

    let mut app = App::new().set_app_title("bad apple".to_string());
    let waker = app.waker();

    // a few frames ahead at most, so decoding keeps pace with playing
    let (send, frames) = mpsc::sync_channel::<Vec<u8>>(8);
    let size = format!("scale={columns}:{rows}:flags=area,fps={FPS}");
    let mut decoder = quiet(
        "ffmpeg",
        &[
            "-loglevel",
            "quiet",
            "-i",
            &path,
            "-vf",
            &size,
            "-f",
            "rawvideo",
            "-pix_fmt",
            "gray",
            "-",
        ],
    )
    .stdout(Stdio::piped())
    .spawn()?;
    let mut pipe = decoder.stdout.take().ok_or("no pipe from ffmpeg")?;
    thread::spawn(move || {
        loop {
            let mut frame = vec![0; columns * rows];
            if pipe.read_exact(&mut frame).is_err() || send.send(frame).is_err() {
                break;
            }
        }
        // wakes the loop once more, which a finished video would otherwise leave asleep
        waker.request_redraw();
    });

    // the sound is the clock, so it starts when the first frame does
    let audio: Rc<RefCell<Option<Child>>> = Rc::default();
    let sound = audio.clone();
    let mut started: Option<Instant> = None;
    let mut played = 0u64;
    let mut cells = Vec::with_capacity(columns * rows);
    let mut shown = vec![u8::MAX - 1; columns * rows];

    app.setup(move |ui| {
        let root = ui.frame(Frame::new(Size::Fill, Size::Fill, BG));
        let origin =
            (Vec2::new(800.0, 600.0) - Vec2::new(columns as f32, rows as f32) * cell_size) / 2.0;

        ui.child_of(root, |ui| {
            for row in 0..rows {
                for column in 0..columns {
                    let at = origin + Vec2::new(column as f32, row as f32) * cell_size;
                    let cell = Frame::new(
                        Size::Px(cell_size),
                        Size::Px(cell_size),
                        Color::rgb(0, 0, 0),
                    )
                    .at(at);
                    cells.push(ui.frame(cell));
                }
            }
        });

        ui.every(root, Duration::from_millis(8), move |ui, _| {
            let start = *started.get_or_insert_with(Instant::now);
            if sound.borrow().is_none() {
                *sound.borrow_mut() = quiet(
                    "ffplay",
                    &["-nodisp", "-autoexit", "-loglevel", "quiet", &path],
                )
                .spawn()
                .ok();
            }
            // the frame the clock is at, skipping the ones it passed
            let due = (start.elapsed().as_secs_f64() * FPS) as u64;
            let mut latest = None;
            while played < due {
                match frames.try_recv() {
                    Ok(frame) => latest = Some(frame),
                    Err(_) => break,
                }
                played += 1;
            }
            let Some(frame) = latest else { return };

            // only what changed is written, an untouched node keeps its drawing
            for ((&id, shown), &gray) in cells.iter().zip(&mut shown).zip(&frame) {
                if *shown == gray {
                    continue;
                }
                *shown = gray;
                if let Some(mut cell) = ui.frame_mut(id) {
                    cell.borrow_mut_style().color = Color::rgb(gray, gray, gray);
                }
            }
        });
    });

    let result = app.run();
    decoder.kill().ok();
    if let Some(mut audio) = audio.borrow_mut().take() {
        audio.kill().ok();
    }
    result
}
