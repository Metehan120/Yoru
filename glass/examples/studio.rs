//! Every glass widget on one screen. The line at the bottom says what the last one did.

use std::time::Duration;
use yoru_core::input::{MouseButton, MouseKind};

use yoru::widgets::{
    ColorPicker, GlobalWidgetTheme, PasswordInput, Table, Text, Widget, WidgetColor, WidgetTheme,
};
use yoru_core::{
    App, NodeId, Ui,
    raw_elements::{frame::Frame, text::RawText},
    utils::{Color, Size, Vec2},
};
use yoru_glass::{
    GlassButton, GlassCheckbox, GlassCollapsible, GlassComboBox, GlassDatePicker, GlassDropdown,
    GlassLoupe, GlassMenu, GlassModal, GlassNumberInput, GlassPanel, GlassPopover,
    GlassProgressBar, GlassRadioGroup, GlassSlider, GlassTabBar, GlassTextInput, GlassTheme,
    GlassToasts, GlassToggle, GlobalGlassTheme, glass_color_picker, glass_password_input,
    glass_table, glass_tooltip,
};

const QUALITY: [&str; 3] = ["Low", "Medium", "High"];
const SIZES: [&str; 3] = ["Small", "Medium", "Large"];
const ACTIONS: [&str; 3] = ["Copy", "Paste", "Delete"];
const PAGES: [&str; 3] = ["Home", "Search", "Library"];
/// White on the dark theme, and the text color of the white one.
const TEXT: Color = WidgetColor::Text.of(Widget::Text, Color::WHITE);

fn text(ui: &mut Ui, content: &str, size: f32, at: (f32, f32)) -> NodeId {
    let line = size * 1.6;
    let mut text = RawText::new(content.into(), Size::Px(480.0), Size::Px(line), size, TEXT)
        .at(Vec2::new(at.0, at.1));
    text.style.line_height = 1.6;
    ui.text(text)
}

fn say(ui: &mut Ui, status: NodeId, what: String) {
    if let Some(mut line) = ui.text_mut(status) {
        line.text = what.into();
    }
}

fn background(ui: &mut Ui) {
    for (x, y, size, color) in [
        (-60.0, -40.0, 300.0, 0xFFB454),
        (250.0, 230.0, 260.0, 0x4C8DFF),
        (520.0, -70.0, 280.0, 0xE5484D),
        (860.0, 250.0, 300.0, 0x40C878),
        (90.0, 420.0, 180.0, 0xB07CFF),
    ] {
        ui.frame(
            Frame::new(Size::Px(size), Size::Px(size), Color::hex(color))
                .circle()
                .at(Vec2::new(x, y)),
        );
    }
}

fn panel(ui: &mut Ui, title: &str, x: f32, children: impl FnOnce(&mut Ui)) {
    GlassPanel::new(Size::Px(330.0), Size::Px(370.0))
        .at(Vec2::new(x, 20.0))
        .build(ui, |ui| {
            text(ui, title, 17.0, (24.0, 14.0));
            children(ui);
        });
}

fn controls(ui: &mut Ui, status: NodeId, toasts: GlassToasts) {
    let hover = GlassButton::new("Hover me", 135.0, 40.0)
        .at(Vec2::new(24.0, 54.0))
        .on_click(move |ui| say(ui, status, "Button clicked".into()))
        .build(ui);
    glass_tooltip(ui, hover.root, "A glass tooltip");

    GlassButton::new("Toast", 135.0, 40.0)
        .at(Vec2::new(171.0, 54.0))
        .on_click(move |ui| toasts.show(ui, "Saved"))
        .build(ui);

    let menu = ACTIONS
        .iter()
        .fold(GlassMenu::new(160.0), |menu, &item| menu.item(item))
        .on_select(move |ui, i| say(ui, status, format!("Menu: {}", ACTIONS[i])))
        .build();
    let button = GlassButton::new("Menu", 135.0, 40.0)
        .at(Vec2::new(24.0, 104.0))
        .build(ui);
    let context = menu.clone();
    button.set_on_click(ui, move |ui| menu.open_by(ui, button.root));
    // the same menu, at the pointer
    ui.on_mouse_event(move |ui, event| {
        if event.kind == MouseKind::Press(MouseButton::Right) {
            context.open_at(ui, event.cursor.get().into());
        }
    });

    let modal = GlassModal::new(320.0, 170.0).build(ui, |ui| {
        text(ui, "A glass modal", 17.0, (28.0, 20.0));
        GlassCheckbox::new("Do not ask again", 260.0)
            .at(Vec2::new(28.0, 58.0))
            .build(ui);
    });
    let inside = modal.clone();
    ui.child_of(modal.card, |ui| {
        GlassButton::new("Close", 120.0, 36.0)
            .at(Vec2::new(172.0, 112.0))
            .on_click(move |ui| inside.close(ui))
            .build(ui);
    });
    GlassButton::new("Modal", 135.0, 40.0)
        .at(Vec2::new(171.0, 104.0))
        .on_click(move |ui| modal.open(ui))
        .build(ui);

    GlassToggle::new()
        .on(true)
        .at(Vec2::new(24.0, 164.0))
        .on_change(move |ui, on| say(ui, status, format!("Toggle: {on}")))
        .build(ui);
    GlassCheckbox::new("Sound", 200.0)
        .at(Vec2::new(24.0, 212.0))
        .on_change(move |ui, on| say(ui, status, format!("Sound: {on}")))
        .build(ui);
    GlassRadioGroup::new(SIZES, 200.0)
        .selected(1)
        .at(Vec2::new(24.0, 252.0))
        .on_change(move |ui, i| say(ui, status, format!("Size: {}", SIZES[i])))
        .build(ui);
}

fn values(ui: &mut Ui, status: NodeId) {
    let bar = GlassProgressBar::new(282.0)
        .value(0.4)
        .at(Vec2::new(24.0, 112.0))
        .build(ui);
    GlassSlider::new(282.0)
        .value(0.4)
        .at(Vec2::new(24.0, 58.0))
        .on_change(move |ui, value| {
            bar.set(ui, value);
            say(ui, status, format!("Slider: {:.0}%", value * 100.0));
        })
        .build(ui);
    GlassDropdown::new(QUALITY, 282.0)
        .selected(1)
        .at(Vec2::new(24.0, 150.0))
        .on_change(move |ui, i| say(ui, status, format!("Quality: {}", QUALITY[i])))
        .build(ui);
    GlassTextInput::new(282.0)
        .placeholder("Search, then press Enter")
        .at(Vec2::new(24.0, 208.0))
        .on_submit(move |ui, query| say(ui, status, format!("Search: {query}")))
        .build(ui);
}

/// The second row: the widgets of `yoru` on glass, and the rest.
fn more(ui: &mut Ui) {
    GlassComboBox::new(PAGES, 240.0)
        .placeholder("Combo box")
        .at((20.0, 500.0))
        .build(ui);
    GlassDatePicker::new(240.0).at((20.0, 550.0)).build(ui);
    GlassNumberInput::new(240.0)
        .range(0.0, 100.0)
        .at((20.0, 600.0))
        .build(ui);
    glass_password_input(
        ui,
        PasswordInput::new(240.0)
            .placeholder("Password")
            .at((20.0, 650.0)),
    );

    let popover = GlassPopover::new(220.0, 80.0).build(ui, |ui| {
        text(ui, "A glass popover", 14.0, (16.0, 26.0));
    });
    let button = GlassButton::new("Popover", 140.0, 40.0)
        .at(Vec2::new(20.0, 700.0))
        .build(ui);
    button.set_on_click(ui, move |ui| popover.open_by(ui, button.root));

    let table = ["Name", "Kind"].iter().fold(
        Table::new(Size::Px(320.0), Size::Px(200.0)),
        |table, &title| table.column(title, 160.0),
    );
    let table = table.count(1000).cell(|ui, row, column| {
        let value = if column == 0 {
            format!("Item {row}")
        } else {
            "Glass".to_string()
        };
        Text::new(&value).font_size(14.0).build(ui);
    });
    glass_table(ui, table.at(Vec2::new(280.0, 500.0)));

    GlassCollapsible::new("Advanced", 320.0, 50.0)
        .at((280.0, 715.0))
        .build(ui, |ui| {
            GlassCheckbox::new("Verbose", 160.0)
                .at((16.0, 8.0))
                .build(ui);
        });

    glass_color_picker(ui, (640.0, 500.0), ColorPicker::new(240.0));
}

/// Switches between the dark theme and the white one.
fn theme_button(ui: &mut Ui) {
    let button = GlassButton::new("White theme", 140.0, 40.0)
        .at(Vec2::new(920.0, 420.0))
        .build(ui);
    let mut dark = false;
    button.set_on_click(ui, move |ui| {
        dark = !dark;
        // glass has a theme of its own, and the table's cells are widgets of `yoru`
        GlobalGlassTheme::set_theme(dark.then(GlassTheme::dark));
        GlobalWidgetTheme::set_theme((!dark).then(WidgetTheme::light));
        button.set_text(ui, if dark { "White theme" } else { "Dark theme" });
    });
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut app = App::new()
        .set_app_title("yoru-glass studio")
        .set_window_size(1080.0, 900.0)
        .set_min_window_size(1080.0, 900.0);

    app.setup(|ui| {
        background(ui);
        let status = text(ui, "Try anything", 15.0, (20.0, 860.0));
        let toasts = GlassToasts::new().duration(Duration::from_secs(2));

        panel(ui, "Controls", 20.0, |ui| controls(ui, status, toasts));
        panel(ui, "Values", 375.0, |ui| values(ui, status));
        panel(ui, "Loupe", 730.0, |ui| {
            text(ui, "Drag it over anything", 14.0, (24.0, 54.0));
            text(ui, "small print worth a closer look", 9.0, (24.0, 110.0));
        });

        GlassTabBar::new(PAGES, 120.0)
            .at(Vec2::new(355.0, 420.0))
            .on_change(move |ui, i| say(ui, status, format!("Tab: {}", PAGES[i])))
            .build(ui);
        more(ui);
        theme_button(ui);
        GlassLoupe::new(120.0).at(Vec2::new(850.0, 200.0)).build(ui);
    });

    app.run()
}
