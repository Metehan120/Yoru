use std::{cell::RefCell, rc::Rc, sync::Arc};

use yoru::{
    app::App,
    elements::{frame::Frame, text::Label},
    input::{Key, NamedKey},
    utils::{Color, Size, Vec2},
};

const BG: Color = Color::hex(0x0F1014);
const IDLE: Color = Color::hex(0x22242C);
const EDGE: Color = Color::hex(0x5B3FE0);
const ACTIVE: Color = Color::hex(0x7C5CFF);
const HOVER: Color = Color::hex(0x9479FF);
const WHITE: Color = Color::hex(0xFFFFFF);
const MUTED: Color = Color::hex(0x9A9DAA);

fn label(s: &str, size: f32, color: Color, x: f32, y: f32) -> Label {
    Label::new(s.to_string(), Size::Fill, Size::Px(size * 1.5), size, color).at(Vec2::new(x, y))
}

fn main() {
    let mut app = App::new();

    app.setup(|ui| {
        // shared between the field and the Clear button
        let value = Rc::new(RefCell::new(String::new()));

        let root = ui.frame(Frame::new(Size::Fill, Size::Fill, BG));
        ui.child_of(root, |ui| {
            ui.text_label(label(
                "Click the field, then type. Enter submits.",
                14.0,
                MUTED,
                20.0,
                16.0,
            ));

            // the field: a frame with a label inside
            let field = ui.frame(
                Frame::new(Size::Px(360.0), Size::Px(44.0), IDLE)
                    .radius(8)
                    .border(2.0, EDGE)
                    .at(Vec2::new(20.0, 52.0)),
            );
            let mut typed = None;
            ui.child_of(field, |ui| {
                typed = Some(ui.text_label(label("", 15.0, WHITE, 14.0, 10.0)));
            });
            let typed = typed.unwrap();

            let echo = ui.text_label(label("You typed: ", 14.0, MUTED, 20.0, 112.0));
            let submitted =
                ui.text_label(label("Submitted: nothing yet", 14.0, MUTED, 20.0, 144.0));

            let v = value.clone();
            if let Some(f) = ui.frame_mut(field) {
                f.set_on_key(move |ui, _, event| {
                    match &event.logical_key {
                        Key::Named(NamedKey::Backspace) => {
                            v.borrow_mut().pop();
                        }
                        Key::Named(NamedKey::Enter) => {
                            let text = std::mem::take(&mut *v.borrow_mut());
                            if let Some(l) = ui.text_mut(submitted) {
                                l.text = Arc::new(format!("Submitted: {text}"));
                            }
                        }
                        _ => {
                            if let Some(t) = &event.text {
                                v.borrow_mut().extend(t.chars().filter(|c| !c.is_control()));
                            }
                        }
                    }

                    let now = v.borrow().clone();
                    if let Some(l) = ui.text_mut(typed) {
                        l.text = Arc::new(now.clone());
                    }
                    if let Some(l) = ui.text_mut(echo) {
                        l.text = Arc::new(format!("You typed: {now}"));
                    }
                });
            }

            // the Clear button
            let mut clear = Frame::new(Size::Px(100.0), Size::Px(36.0), ACTIVE)
                .radius(8)
                .at(Vec2::new(20.0, 184.0));
            clear.set_on_hover(|_, (style, _)| style.color = HOVER);
            clear.set_on_leave(|_, (style, _)| style.color = ACTIVE);

            let v = value.clone();
            clear.set_on_click(move |ui, _| {
                v.borrow_mut().clear();
                for id in [typed, echo] {
                    if let Some(l) = ui.text_mut(id) {
                        l.text = Arc::new(if id == echo {
                            "You typed: ".into()
                        } else {
                            String::new()
                        });
                    }
                }
            });
            let clear = ui.frame(clear);
            ui.child_of(clear, |ui| {
                ui.text_label(label("Clear", 14.0, WHITE, 28.0, 8.0));
            });
        });
    });

    app.run().unwrap();
}
