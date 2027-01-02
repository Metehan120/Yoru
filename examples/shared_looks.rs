//! Shared looks: one switch changes frames, texts, widgets and a layout gap.

use yoru::{
    App, Shared, Ui, UiError,
    layout::StackLayout,
    raw_elements::{frame::Frame, text::RawText},
    utils::{Backdrop, Color, Size, Vec2},
    widgets::{Button, ButtonStyle, Circle, Text, Toggle},
};

const CARD: Vec2 = Vec2::new(220.0, 100.0);

/// What each switches together.
#[derive(Clone, Copy)]
struct Looks {
    cards: Shared,
    headings: Shared,
    buttons: Shared,
    spacing: Shared,
}

fn apply(ui: &mut Ui, looks: Looks, round: bool) -> Result<(), UiError> {
    let (radius, border, blur, size, gap) = if round {
        (28, 2.0, 24.0, 22.0, 24.0)
    } else {
        (4, 1.0, 4.0, 16.0, 10.0)
    };

    // a style is what a frame or a text of your own would have
    let card = Frame::new(Size::Px(0.0), Size::Px(0.0), Color::rgba(40, 44, 56, 150))
        .radius(radius)
        .border(border, Color::rgba(255, 255, 255, 60));
    looks.cards.set_style_frame(ui, card.style)?;
    looks.cards.set_backdrop(ui, Backdrop::blur(blur))?;

    let heading = RawText::new(String::new(), Size::Auto, Size::Auto, size, Color::WHITE);
    looks.headings.set_style_text(ui, heading.style)?;

    looks.buttons.set_value(
        ui,
        ButtonStyle {
            radius,
            ..ButtonStyle::default()
        },
    )?;
    looks.spacing.set_value(ui, gap)
}

fn card(ui: &mut Ui, looks: Looks, title: &str) -> Result<(), UiError> {
    let mut frame = Frame::new(Size::Px(CARD.x()), Size::Px(CARD.y()), Color::TRANSPARENT);
    // above the circles, so that its backdrop sees them
    frame.geometry.layer = 1;
    let frame = ui.frame(frame);
    looks.cards.attach(ui, frame)?;

    let mut parts = None;
    frame.add(ui, |ui| {
        let heading = Text::new(title).at(Vec2::new(16.0, 14.0)).build(ui);
        let button = Button::new("Open", 100.0, 32.0)
            .at(Vec2::new(16.0, 54.0))
            .build(ui);
        parts = Some((heading, button));
    });
    let (heading, button) = parts.expect("add runs its closure");
    looks.headings.attach(ui, heading)?;
    looks.buttons.attach_widget(ui, &button)
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut app = App::new()
        .set_app_title("shared looks")
        .set_window_size(560.0, 420.0);

    app.setup(|ui| {
        for (x, y, color) in [
            (40.0, 40.0, 0x4C8DFF),
            (260.0, 120.0, 0xE5489A),
            (100.0, 200.0, 0x40C878),
        ] {
            Circle::new(180.0, Color::hex(color))
                .at(Vec2::new(x, y))
                .build(ui);
        }

        let looks = Looks {
            cards: ui.create_shared(),
            headings: ui.create_shared(),
            buttons: ui.create_shared(),
            spacing: ui.create_shared(),
        };

        let column = StackLayout::vertical(Size::Fill, Size::Fill).padding(28.0);
        let column = ui.stack(column, |ui| {
            Toggle::new()
                .on(true)
                .on_change(move |ui, round| {
                    let _ = apply(ui, looks, round);
                })
                .build(ui);
            for title in ["Inbox", "Drafts"] {
                let _ = card(ui, looks, title);
            }
        });

        // anything else is applied by a closure
        let _ = looks
            .spacing
            .attach_with(ui, column, move |ui, &gap: &f32| {
                if let Some(mut stack) = ui.stack_mut(column) {
                    stack.gap = gap;
                }
            });
        let _ = apply(ui, looks, true);
    });

    app.run()?;
    Ok(())
}
