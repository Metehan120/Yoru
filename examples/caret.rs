use std::{
    cell::{Cell, RefCell},
    rc::Rc,
    sync::Arc,
    time::{Duration, Instant},
};

use yoru::{
    app::App,
    elements::{frame::Frame, on_draw::OnDraw, text::Label},
    input::{Key, NamedKey},
    utils::{Color, Size, Vec2},
};

const IDLE: Color = Color::hex(0x22242C);
const EDGE: Color = Color::hex(0x5B3FE0);
const ACTIVE: Color = Color::hex(0x7C5CFF);
const WHITE: Color = Color::hex(0xFFFFFF);

const FONT: f32 = 15.0;
const PAD: f32 = 14.0;
const BLINK_MS: u128 = 530;

struct Field {
    value: String,
    cursor: usize, // byte index, always on a char boundary
}

fn main() {
    let mut app = App::new();

    // wake the UI a few times a second, so the caret can blink while idle
    let waker = app.waker();
    std::thread::spawn(move || {
        loop {
            std::thread::sleep(Duration::from_millis(100));
            waker.request_redraw();
        }
    });

    app.setup(|ui| {
        let state = Rc::new(RefCell::new(Field {
            value: String::new(),
            cursor: 0,
        }));
        let focused = Rc::new(Cell::new(false));
        let since = Rc::new(Cell::new(Instant::now())); // restarts the blink

        let field = ui.frame(
            Frame::new(Size::Px(360.0), Size::Px(44.0), IDLE)
                .radius(8)
                .border(2.0, EDGE)
                .at(Vec2::new(20.0, 20.0)),
        );

        let (mut shown, mut caret) = (None, None);
        ui.child_of(field, |ui| {
            shown = Some(
                ui.text_label(
                    Label::new(String::new(), Size::Fill, Size::Px(24.0), FONT, WHITE)
                        .at(Vec2::new(PAD, 10.0)),
                ),
            );
            caret = Some(
                ui.frame(
                    Frame::new(Size::Px(2.0), Size::Px(22.0), WHITE)
                        .at(Vec2::new(PAD, 11.0))
                        .visible(false),
                ),
            );
        });
        let (shown, caret) = (shown.unwrap(), caret.unwrap());

        // blinking: visible while focused, on for 530 ms, off for 530 ms
        let (f, s) = (focused.clone(), since.clone());
        ui.add_on_draw(OnDraw::new(move |ui, _| {
            let on = f.get() && (s.get().elapsed().as_millis() / BLINK_MS) % 2 == 0;
            if let Some(c) = ui.frame_mut(caret) {
                c.visible = on;
            }
        }));

        if let Some(frame) = ui.frame_mut(field) {
            let (f, s) = (focused.clone(), since.clone());
            frame.set_on_focus(move |_, (style, _)| {
                style.border_color = ACTIVE;
                f.set(true);
                s.set(Instant::now());
            });
            let f = focused.clone();
            frame.set_on_blur(move |_, (style, _)| {
                style.border_color = EDGE;
                f.set(false);
            });

            let s = since.clone();
            frame.set_on_key(move |ui, _, event| {
                let mut field = state.borrow_mut();

                match &event.logical_key {
                    Key::Named(NamedKey::Backspace) => {
                        if let Some(c) = field.value[..field.cursor].chars().next_back() {
                            field.cursor -= c.len_utf8();
                            let at = field.cursor;
                            field.value.remove(at);
                        }
                    }
                    Key::Named(NamedKey::Delete) => {
                        if field.cursor < field.value.len() {
                            let at = field.cursor;
                            field.value.remove(at);
                        }
                    }
                    Key::Named(NamedKey::ArrowLeft) => {
                        if let Some(c) = field.value[..field.cursor].chars().next_back() {
                            field.cursor -= c.len_utf8();
                        }
                    }
                    Key::Named(NamedKey::ArrowRight) => {
                        if let Some(c) = field.value[field.cursor..].chars().next() {
                            field.cursor += c.len_utf8();
                        }
                    }
                    Key::Named(NamedKey::Home) => field.cursor = 0,
                    Key::Named(NamedKey::End) => field.cursor = field.value.len(),
                    _ => {
                        if let Some(t) = &event.text {
                            for c in t.chars().filter(|c| !c.is_control()) {
                                let at = field.cursor;
                                field.value.insert(at, c);
                                field.cursor += c.len_utf8();
                            }
                        }
                    }
                }

                // the caret sits after the text before the cursor
                let before = field.value[..field.cursor].to_string();
                let x = ui.text_width(&before, FONT).unwrap_or(0.0);

                if let Some(l) = ui.text_mut(shown) {
                    l.text = Arc::new(field.value.clone());
                }
                if let Some(c) = ui.frame_mut(caret) {
                    c.geometry.offset = Vec2::new(PAD + x, 11.0);
                }
                s.set(Instant::now()); // solid right after typing
            });
        }
    });

    app.run().unwrap();
}
