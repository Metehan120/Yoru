mod mpv;

use std::{
    cell::Cell,
    rc::Rc,
    sync::{Arc, mpsc},
    thread,
    time::Duration,
};

use yoru::{
    App,
    input::{ElementState, FileDrop, Key, NamedKey},
    layout::StackLayout,
    utils::{Color, Fit, Size},
    widgets::{Button, ButtonStyle, Image, Panel, Slider, Text},
};

use mpv::Player;

const BG: Color = Color::hex(0x08090C);
const BAR: Color = Color::hex(0x15161C);
const ACCENT: Color = Color::hex(0x7C5CFF);
const MUTED: Color = Color::hex(0x9A9DAA);

const SEEK_STEP: f64 = 5.0;

fn clock(seconds: f64) -> String {
    let total = seconds.max(0.0) as u64;
    match total / 3600 {
        0 => format!("{:02}:{:02}", total / 60 % 60, total % 60),
        h => format!("{h}:{:02}:{:02}", total / 60 % 60, total % 60),
    }
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut app = App::new()
        .set_app_title("Yoru Media Player")
        .set_app_id("yoru-media-player")
        .set_window_size(1100.0, 700.0);

    let waker = app.waker();
    let on_frame = waker.clone();
    let player = Rc::new(Player::new(move || on_frame.request_redraw())?);

    // audio has no frames, so the clock needs its own tick
    let ticker = waker.clone();
    thread::spawn(move || {
        loop {
            thread::sleep(Duration::from_millis(250));
            ticker.request_redraw();
        }
    });

    let (picked, opened) = mpsc::channel::<String>();
    if let Some(path) = std::env::args().nth(1) {
        picked.send(path).ok();
    }

    app.setup(|ui| {
        let blank = Arc::new(vec![0u8, 0, 0, 255]);
        let mut video = None;
        let mut seek = None;
        let mut play = None;
        let mut hardware = None;
        let mut time = None;

        Panel::new(Size::Fill, Size::Fill, BG).build(ui, |ui| {
            ui.stack(StackLayout::vertical(Size::Fill, Size::Fill), |ui| {
                video = Some(
                    Image::new(blank, 1, 1)
                        .size(Size::Fill, Size::Fill)
                        .fit(Fit::Contain)
                        .build(ui),
                );

                Panel::new(Size::Fill, Size::Px(96.0), BAR).build(ui, |ui| {
                    ui.stack(
                        StackLayout::vertical(Size::Fill, Size::Fill)
                            .gap(10.0)
                            .padding(16.0),
                        |ui| {
                            seek = Some(
                                Slider::new(1000.0)
                                    .on_change({
                                        let player = player.clone();
                                        move |_, value| {
                                            if let Some(length) = player.duration() {
                                                player.seek_to(length * value as f64);
                                            }
                                        }
                                    })
                                    .build(ui),
                            );
                            ui.stack(
                                StackLayout::horizontal(Size::Fill, Size::Px(36.0)).gap(12.0),
                                |ui| {
                                    Button::new("Open", 80.0, 36.0)
                                        .on_click({
                                            let (picked, waker) = (picked.clone(), waker.clone());
                                            move |_| {
                                                let (picked, waker) =
                                                    (picked.clone(), waker.clone());
                                                thread::spawn(move || {
                                                    if let Some(file) =
                                                        rfd::FileDialog::new().pick_file()
                                                    {
                                                        picked
                                                            .send(
                                                                file.to_string_lossy().into_owned(),
                                                            )
                                                            .ok();
                                                        waker.request_redraw();
                                                    }
                                                });
                                            }
                                        })
                                        .build(ui);
                                    play = Some(
                                        Button::new("Play", 80.0, 36.0)
                                            .style(ButtonStyle {
                                                background: ACCENT,
                                                ..ButtonStyle::default()
                                            })
                                            .build(ui),
                                    );
                                    hardware = Some(Button::new("HW: auto", 110.0, 36.0).build(ui));
                                    time = Some(
                                        Text::new("00:00 / 00:00")
                                            .color(MUTED)
                                            .width(Size::Px(150.0))
                                            .build(ui),
                                    );
                                    Text::new("Volume")
                                        .color(MUTED)
                                        .width(Size::Px(60.0))
                                        .build(ui);
                                    Slider::new(120.0)
                                        .value(1.0)
                                        .on_change({
                                            let player = player.clone();
                                            move |_, value| player.set_volume(value as f64 * 100.0)
                                        })
                                        .build(ui);
                                },
                            );
                        },
                    );
                });
            });
        });

        let (video, seek, play, time, hardware) = (
            video.unwrap(),
            seek.unwrap(),
            play.unwrap(),
            time.unwrap(),
            hardware.unwrap(),
        );

        let hardware_on = Rc::new(Cell::new(true));
        hardware.set_on_click(ui, {
            let (player, on) = (player.clone(), hardware_on.clone());
            move |_| {
                on.set(!on.get());
                player.set_hardware(on.get());
            }
        });

        play.set_on_click(ui, {
            let player = player.clone();
            move |_| player.set_paused(!player.paused())
        });

        ui.on_keyboard_event({
            let player = player.clone();
            move |_, event| {
                if event.state != ElementState::Pressed {
                    return;
                }
                let step = |by: f64| {
                    if let Some(at) = player.position() {
                        player.seek_to((at + by).max(0.0));
                    }
                };
                match &event.logical_key {
                    Key::Character(key) if key == " " => player.set_paused(!player.paused()),
                    Key::Named(NamedKey::ArrowRight) => step(SEEK_STEP),
                    Key::Named(NamedKey::ArrowLeft) => step(-SEEK_STEP),
                    _ => {}
                }
            }
        });

        ui.on_file_drop({
            let picked = picked.clone();
            move |_, drop| {
                if let FileDrop::Drop(path) = drop {
                    picked.send(path.to_string_lossy().into_owned()).ok();
                }
            }
        });

        let (mut shown_time, mut shown_label, mut shown_width) = (String::new(), "", 0.0f32);
        let mut shown_hardware = String::new();
        ui.add_on_draw({
            let player = player.clone();
            move |ui| {
                while let Ok(path) = opened.try_recv() {
                    player.load(&path);
                }
                if let Some((device, _)) = ui.gpu()
                    && let Some(frame) = player.frame(&device)
                {
                    Image::set_gpu_texture_in_place(
                        ui,
                        video,
                        frame.texture,
                        frame.width,
                        frame.height,
                    );
                }

                let label = if player.paused() { "Play" } else { "Pause" };
                if label != shown_label {
                    shown_label = label;
                    play.set_text(ui, label);
                }
                let decoder = match (hardware_on.get(), player.hardware()) {
                    (false, _) => "HW: off".to_string(),
                    (true, Some(name)) => format!("HW: {name}"),
                    (true, None) => "HW: auto".to_string(),
                };
                if decoder != shown_hardware {
                    hardware.set_text(ui, &decoder);
                    shown_hardware = decoder;
                }
                if let (Some(at), Some(length)) = (player.position(), player.duration()) {
                    let text = format!("{} / {}", clock(at), clock(length));
                    if text != shown_time {
                        Text::set_text(ui, time, &text);
                        seek.set_value(ui, (at / length.max(0.001)) as f32);
                        shown_time = text;
                    }
                }
                // the track follows the window, less the bar's padding
                let width = (ui.window_size().x() - 32.0 - 20.0).max(100.0);
                if width != shown_width {
                    shown_width = width;
                    seek.set_width(ui, width);
                }
            }
        });
    });

    app.run()
}
