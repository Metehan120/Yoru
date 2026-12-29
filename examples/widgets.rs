use std::time::Duration;

use yoru::{
    App, NodeId,
    raw_elements::{frame::Frame, text},
    utils::{Color, Direction, Size},
    widgets::{
        Button, ButtonStyle, Checkbox, CheckboxStyle, Collapsible, ColorPicker, ComboBox,
        DatePicker, Dropdown, NumberInput, Popover, ProgressBar, Slider, Spinner, Text, TextInput,
        TextInputStyle, Toast, Toggle, Tooltip,
    },
};

const BG: Color = Color::hex(0x0F1014);
const MUTED: Color = Color::hex(0x9A9DAA);

fn counter(status: NodeId) -> Button {
    let mut clicks = 0;
    Button::new("Click me", 140.0, 40.0)
        .at((40.0, 100.0))
        .on_click(move |ui| {
            clicks += 1;
            if let Some(mut l) = ui.text_mut(status) {
                l.text = format!("clicked {clicks} times").into();
            }
        })
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut app = App::new()
        .set_app_title("widgets")
        .set_window_size(780.0, 620.0);

    app.setup(|ui| {
        let root = ui.frame(
            Frame::new(Size::Fill, Size::Fill, BG)
                .scrollable(true)
                .scrollable_x(true),
        );

        ui.child_of(root, |ui| {
            let status = ui.text(
                text::RawText::new(
                    "nothing yet".to_string(),
                    Size::Px(420.0),
                    Size::Px(24.0),
                    15.0,
                    MUTED,
                )
                .at((40.0, 320.0)),
            );

            TextInput::new(420.0)
                .at((40.0, 40.0))
                .placeholder("Name")
                .on_submit(move |ui, text| {
                    if let Some(mut l) = ui.text_mut(status) {
                        l.text = format!("hello, {text}").into();
                    }
                })
                .build(ui);

            let counter_button = counter(status).build(ui);
            Tooltip::new("Counts your clicks").side(Direction::Down).attach(ui, counter_button.root);

            let mut restyled = false;
            Button::new("Restyle", 140.0, 40.0)
                .at((360.0, 100.0))
                .on_click(move |ui| {
                    restyled = !restyled;
                    if restyled {
                        counter_button.set_text(ui, "Restyled");
                        counter_button.set_style(
                            ui,
                            ButtonStyle {
                                background: Color::hex(0x30A46C),
                                hover: Color::hex(0x3DBA7D),
                                radius: 20,
                                ..ButtonStyle::default()
                            },
                        );
                    } else {
                        counter_button.set_text(ui, "Click me");
                        counter_button.set_style(ui, ButtonStyle::default());
                    }
                })
                .build(ui);

            Button::new("Outline", 140.0, 40.0)
                .at((200.0, 100.0))
                .style(ButtonStyle {
                    background: Color::TRANSPARENT,
                    hover: Color::hex(0x22242C),
                    text: Color::WHITE,
                    border_width: 2.0,
                    radius: 20,
                    ..ButtonStyle::default()
                })
                .build(ui);

            Checkbox::new("Sharp corners", 200.0)
                .at((260.0, 160.0))
                .style(CheckboxStyle {
                    radius: 0,
                    mark_radius: 0,
                    box_size: 24.0,
                    ..CheckboxStyle::default()
                })
                .build(ui);

            Checkbox::new("Enable thing", 200.0)
                .at((40.0, 160.0))
                .checked(true)
                .on_change(move |ui, on| {
                    if let Some(mut l) = ui.text_mut(status) {
                        l.text = format!("thing is {}", if on { "on" } else { "off" }).into();
                    }
                })
                .build(ui);

            let progress = ProgressBar::new(320.0)
                .at((50.0, 240.0))
                .value(0.5)
                .build(ui);

            Slider::new(300.0)
                .at((40.0, 200.0))
                .value(0.5)
                .focus_on_click(true)
                .on_change(move |ui, t| {
                    progress.set(ui, t);
                    if let Some(mut l) = ui.text_mut(status) {
                        l.text = format!("slider {:.0}%", t * 100.0).into();
                    }
                })
                .build(ui);

            TextInput::new(420.0)
                .at((40.0, 360.0))
                .placeholder("Notes, Enter for a new line, Ctrl+Enter submits")
                .multiline(true)
                .style(TextInputStyle {
                    height: 120.0,
                    ..TextInputStyle::default()
                })
                .on_submit(move |ui, text| {
                    if let Some(mut l) = ui.text_mut(status) {
                        l.text = format!("{} lines saved", text.lines().count()).into();
                    }
                })
                .build(ui);

            Text::new("Select across lines: this text wraps to the box width, so a drag can cover several lines at once.")
                .at((480.0, 360.0))
                .width(Size::Px(260.0))
                .height(Size::Px(120.0))
                .build(ui);

            let fruits = ["Apple", "Banana", "Cherry", "Date", "Elderberry", "Fig"];
            let more = ["Grape", "Honeydew", "Kiwi", "Lemon", "Mango"];
            Dropdown::new(fruits.into_iter().chain(more), 200.0)
                .at((480.0, 40.0))
                .placeholder("Pick a fruit")
                .focus_on_click(true)
                .on_change(move |ui, index| {
                    Text::set_text(ui, status, &format!("picked option {}", index + 1));
                })
                .build(ui);

            let picker = Popover::new(Size::Px(272.0), Size::Px(270.0)).build(ui, |ui| {
                ColorPicker::new(240.0)
                    .at((16.0, 16.0))
                    .value(Color::hex(0xFFB454))
                    .on_change(move |ui, color| {
                        if let Some(mut l) = ui.text_mut(status) {
                            l.style.color = color;
                        }
                    })
                    .build(ui);
            });
            let color_button = Button::new("Status color", 140.0, 36.0)
                .at((110.0, 274.0))
                .build(ui);
            color_button.set_on_click(ui, move |ui| picker.open_below(ui, color_button.root));

            let toast = Toast::new().build(ui);
            let mut shown = 0;
            Button::new("Show a toast", 140.0, 40.0)
                .at((540.0, 100.0))
                .on_click(move |ui| {
                    shown += 1;
                    toast.show(ui, format!("Message {shown}"));
                })
                .build(ui);

            Collapsible::new("More", Size::Px(240.0))
                .at((480.0, 160.0))
                .build(ui, |ui| {
                    Text::new("Working on it").build(ui);
                    Spinner::new(28.0).build(ui);
                });

            NumberInput::new(120.0)
                .at((40.0, 500.0))
                .range(0.0, 10.0)
                .step(0.25)
                .on_change(move |ui, value| {
                    Text::set_text(ui, status, &format!("number {value}"));
                })
                .build(ui);

            ComboBox::new((1..=5_000).map(|i| format!("Option {i}")), 220.0)
                .at((180.0, 500.0))
                .placeholder("5,000 options")
                .on_change(move |ui, index| {
                    Text::set_text(ui, status, &format!("option {}", index + 1));
                })
                .build(ui);

            DatePicker::new(200.0)
                .at((420.0, 500.0))
                .on_change(move |ui, date| {
                    let date = date.map_or("cleared".to_string(), |date| date.to_string());
                    Text::set_text(ui, status, &format!("date {date}"));
                })
                .build(ui);

            Toggle::new()
                .at((40.0, 280.0))
                .on_change(move |ui, on| {
                    if let Some(mut l) = ui.text_mut(status) {
                        l.text = format!("toggle {}", if on { "on" } else { "off" }).into();
                    }
                }).animated(Duration::from_millis(200))
                .build(ui);
        });
    });

    app.run()
}
