use yoru::{
    App,
    elements::{NodeId, frame::Frame, text::Label},
    utils::{Color, Size, Vec2},
    widgets::{
        Button, ButtonStyle, Checkbox, CheckboxStyle, ProgressBar, Slider, TextInput, Toggle,
    },
};

const BG: Color = Color::hex(0x0F1014);
const MUTED: Color = Color::hex(0x9A9DAA);

fn counter(label: &str, style: ButtonStyle, status: NodeId) -> Button {
    let mut clicks = 0;
    Button::new(label, 140.0, 40.0)
        .at(Vec2::new(40.0, 100.0))
        .style(style)
        .on_click(move |ui| {
            clicks += 1;
            if let Some(l) = ui.text_mut(status) {
                l.text = format!("clicked {clicks} times").into();
            }
        })
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut app = App::new().set_app_title("widgets".to_string());
    let waker = app.waker();

    app.setup(|ui| {
        let root = ui.frame(Frame::new(Size::Fill, Size::Fill, BG));

        ui.child_of(root, |ui| {
            let status = ui.text_label(
                Label::new(
                    "nothing yet".to_string(),
                    Size::Px(420.0),
                    Size::Px(24.0),
                    15.0,
                    MUTED,
                )
                .at(Vec2::new(40.0, 320.0)),
            );

            TextInput::new(420.0)
                .at(Vec2::new(40.0, 40.0))
                .placeholder("Name")
                .on_submit(move |ui, text| {
                    if let Some(l) = ui.text_mut(status) {
                        l.text = format!("hello, {text}").into();
                    }
                })
                .build(ui, &waker);

            let counter_button = counter("Click me", ButtonStyle::default(), status).build(ui);

            let mut restyled = false;
            Button::new("Restyle", 140.0, 40.0)
                .at(Vec2::new(360.0, 100.0))
                .on_click(move |ui| {
                    restyled = !restyled;
                    let widget = if restyled {
                        counter(
                            "Restyled",
                            ButtonStyle {
                                background: Color::hex(0x30A46C),
                                hover: Color::hex(0x3DBA7D),
                                radius: 20,
                                ..ButtonStyle::default()
                            },
                            status,
                        )
                    } else {
                        counter("Click me", ButtonStyle::default(), status)
                    };
                    counter_button.rebuild(ui, widget);
                })
                .build(ui);

            Button::new("Outline", 140.0, 40.0)
                .at(Vec2::new(200.0, 100.0))
                .style(ButtonStyle {
                    background: Color::rgba(0, 0, 0, 0),
                    hover: Color::hex(0x22242C),
                    border_width: 2.0,
                    radius: 20,
                    ..ButtonStyle::default()
                })
                .build(ui);

            Checkbox::new("Sharp corners", 200.0)
                .at(Vec2::new(260.0, 160.0))
                .style(CheckboxStyle {
                    radius: 0,
                    mark_radius: 0,
                    box_size: 24.0,
                    ..CheckboxStyle::default()
                })
                .build(ui);

            Checkbox::new("Enable thing", 200.0)
                .at(Vec2::new(40.0, 160.0))
                .checked(true)
                .on_change(move |ui, on| {
                    if let Some(l) = ui.text_mut(status) {
                        l.text = format!("thing is {}", if on { "on" } else { "off" }).into();
                    }
                })
                .build(ui);

            let progress = ProgressBar::new(320.0)
                .at(Vec2::new(50.0, 240.0))
                .value(0.5)
                .build(ui);

            Slider::new(300.0)
                .at(Vec2::new(40.0, 200.0))
                .value(0.5)
                .on_change(move |ui, t| {
                    progress.set(ui, t);
                    if let Some(l) = ui.text_mut(status) {
                        l.text = format!("slider {:.0}%", t * 100.0).into();
                    }
                })
                .build(ui);

            Toggle::new()
                .at(Vec2::new(40.0, 280.0))
                .on_change(move |ui, on| {
                    if let Some(l) = ui.text_mut(status) {
                        l.text = format!("toggle {}", if on { "on" } else { "off" }).into();
                    }
                })
                .build(ui);
        });
    });

    app.run()
}
