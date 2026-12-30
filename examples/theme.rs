//! Yoru's white theme, with a switch back to the dark one.

use yoru::{
    App, Ui,
    layout::StackLayout,
    utils::Size,
    widgets::{
        Button, Checkbox, Dropdown, GlobalWidgetTheme, ProgressBar, Slider, Text, TextInput,
        Toggle, WidgetTheme,
    },
};

/// `None` is the dark one, which everything comes with.
fn set_light(_: &mut Ui, light: bool) {
    GlobalWidgetTheme::set_theme(light.then(WidgetTheme::light));
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    GlobalWidgetTheme::set_theme(WidgetTheme::light());
    let mut app = App::new()
        .set_app_title("theme")
        .set_window_size(420.0, 520.0);

    app.setup(|ui| {
        ui.stack(
            StackLayout::vertical(Size::Fill, Size::Fill)
                .gap(18.0)
                .padding(28.0),
            |ui| {
                Text::new("White theme").build(ui);
                Toggle::new().on(true).on_change(set_light).build(ui);
                TextInput::new(240.0).placeholder("Type here").build(ui);
                Dropdown::new(["One", "Two", "Three"], 240.0).build(ui);
                Checkbox::new("Checked", 240.0).checked(true).build(ui);
                Slider::new(240.0).value(0.5).build(ui);
                ProgressBar::new(240.0).value(0.7).build(ui);
                Button::new("Button", 120.0, 38.0).build(ui);
            },
        );
    });

    app.run()
}
