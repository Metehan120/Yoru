//! Every widget on one screen, in cards, with a switch between the dark theme and the white one.
//! The line at the bottom says what the last one did.

use yoru::{
    App, NodeId, Ui,
    layout::{GridLayout, StackLayout},
    raw_elements::frame::Frame,
    utils::{Color, Size},
    widgets::{
        Button, Checkbox, Collapsible, ColorPicker, ComboBox, DatePicker, Dropdown,
        GlobalWidgetTheme, HoverArea, Markdown, Menu, Modal, NumberInput, PasswordInput, Popover,
        ProgressBar, RadioGroup, Slider, Spinner, Splitter, Table, Tabs, Text, TextInput, Toast,
        Toggle, Tooltip, Widget, WidgetColor, WidgetTheme,
    },
};

const CARD_WIDTH: f32 = 292.0;
const PADDING: f32 = 20.0;
/// How wide what is in a card can be.
const WIDTH: f32 = CARD_WIDTH - 2.0 * PADDING;

// colors of the theme, so the cards change with the widgets
const CARD: Color = WidgetColor::Card.of(Widget::Modal, Color::hex(0x181A20));
const EDGE: Color = WidgetColor::Border.of(Widget::Modal, Color::hex(0x2E313B));
const FAINT: Color = WidgetColor::Faint.of(Widget::Text, Color::hex(0x9A9DAA));

fn say(ui: &mut Ui, status: NodeId, said: impl AsRef<str>) {
    Text::set_text(ui, status, said.as_ref());
}

fn caption(ui: &mut Ui, text: &str) {
    Text::new(text).font_size(13.0).color(FAINT).build(ui);
}

fn card(ui: &mut Ui, title: &str, build: impl FnOnce(&mut Ui)) {
    let frame = Frame::new(Size::Px(CARD_WIDTH), Size::Px(640.0), CARD)
        .radius(14)
        .border(1.0, EDGE);
    let card = ui.frame(frame);
    ui.child_of(card, |ui| {
        let column = StackLayout::vertical(Size::Fill, Size::Auto)
            .gap(14.0)
            .padding(PADDING);
        ui.stack(column, |ui| {
            caption(ui, title);
            build(ui);
        });
    });
}

/// Two of the same width beside each other.
fn pairs(ui: &mut Ui, build: impl FnOnce(&mut Ui)) {
    let grid = GridLayout::new(Size::Px(WIDTH), Size::Auto)
        .columns(2)
        .gap(10.0);
    ui.grid(grid, build);
}

fn small(label: &str) -> Button {
    Button::new(label, (WIDTH - 10.0) / 2.0, 36.0)
}

/// What a tab shows, apart from the tabs above it.
fn page(ui: &mut Ui, text: &str) {
    let column = StackLayout::vertical(Size::Fill, Size::Auto).padding(10.0);
    ui.stack(column, |ui| {
        Text::new(text).build(ui);
    });
}

fn choices(ui: &mut Ui, status: NodeId) {
    pairs(ui, |ui| {
        let button = small("Button")
            .on_click(move |ui| say(ui, status, "clicked"))
            .build(ui);
        Tooltip::new("A tooltip").attach(ui, button.root);

        let toast = Toast::new().build(ui);
        small("Toast")
            .on_click(move |ui| {
                toast.show(ui, "A toast");
            })
            .build(ui);
    });

    Toggle::new()
        .on(true)
        .on_change(move |ui, on| say(ui, status, format!("toggle: {on}")))
        .build(ui);
    Checkbox::new("Checkbox", WIDTH)
        .checked(true)
        .on_change(move |ui, on| say(ui, status, format!("checkbox: {on}")))
        .build(ui);
    RadioGroup::new(["Small", "Medium", "Large"], WIDTH)
        .selected(1)
        .on_change(move |ui, i| say(ui, status, format!("radio: {i}")))
        .build(ui);

    caption(ui, "Values");
    let progress = ProgressBar::new(WIDTH).value(0.6).build(ui);
    // the knob reaches past the ends of the track
    Slider::new(WIDTH - 20.0)
        .value(0.6)
        .on_change(move |ui, value| {
            progress.set(ui, value);
            say(ui, status, format!("slider: {:.0}%", value * 100.0));
        })
        .build(ui);
    Spinner::new(28.0).build(ui);

    caption(ui, "Tabs");
    Tabs::new((WIDTH - 8.0) / 2.0, 34.0)
        .tab("One", |ui| page(ui, "The first page"))
        .tab("Two", |ui| page(ui, "The second page"))
        .on_change(move |ui, i| say(ui, status, format!("tab: {i}")))
        .build(ui);
}

fn inputs(ui: &mut Ui, status: NodeId) {
    TextInput::new(WIDTH)
        .placeholder("Text, then Enter")
        .on_submit(move |ui, text| say(ui, status, format!("text: {text}")))
        .build(ui);
    PasswordInput::new(WIDTH).placeholder("Password").build(ui);
    TextInput::new(WIDTH)
        .placeholder("Several lines")
        .multiline(true)
        .build(ui);
    NumberInput::new(WIDTH)
        .range(0.0, 100.0)
        .on_change(move |ui, value| say(ui, status, format!("number: {value}")))
        .build(ui);
    Dropdown::new(["Apple", "Banana", "Cherry"], WIDTH)
        .placeholder("Dropdown")
        .on_change(move |ui, i| say(ui, status, format!("dropdown: {i}")))
        .build(ui);
    ComboBox::new((1..=5_000).map(|i| format!("Option {i}")), WIDTH)
        .placeholder("Combo box of 5,000")
        .on_change(move |ui, i| say(ui, status, format!("combo box: {i}")))
        .build(ui);
    DatePicker::new(WIDTH).build(ui);
}

fn popups(ui: &mut Ui, status: NodeId) {
    ColorPicker::new(WIDTH)
        .value(Color::hex(0xFFB454))
        .build(ui);

    caption(ui, "Popups");
    pairs(ui, |ui| {
        let modal = Modal::new(Size::Px(320.0), Size::Px(120.0)).build(ui, |ui| {
            Text::new("Escape or a click outside closes.")
                .at((24.0, 48.0))
                .build(ui);
        });
        small("Modal").on_click(move |ui| modal.open(ui)).build(ui);

        let popover = Popover::new(Size::Px(220.0), Size::Px(80.0)).build(ui, |ui| {
            Text::new("A popover").at((16.0, 28.0)).build(ui);
        });
        let button = small("Popover").build(ui);
        button.set_on_click(ui, move |ui| popover.open_below(ui, button.root));

        let menu = Menu::new(170.0)
            .item("Rename")
            .item("Duplicate")
            .separator()
            .disabled_item("Paste")
            .on_select(move |ui, i| say(ui, status, format!("menu: {i}")))
            .build();
        let button = small("Menu").build(ui);
        button.set_on_click(ui, move |ui| menu.open_below(ui, button.root));
    });

    Collapsible::new("Collapsible", Size::Px(WIDTH)).build(ui, |ui| {
        Text::new("What was folded away").build(ui);
    });
}

fn data(ui: &mut Ui, status: NodeId) {
    Table::new(Size::Px(WIDTH), Size::Px(220.0))
        .column("Name", (WIDTH - 12.0) / 2.0)
        .column("Number", (WIDTH - 12.0) / 2.0)
        .count(100_000)
        .cell(|ui, row, column| {
            let value = if column == 0 {
                format!("Item {row}")
            } else {
                format!("{}", row * 7 % 1000)
            };
            Text::new(&value).font_size(14.0).build(ui);
        })
        .on_select(move |ui, row| say(ui, status, format!("row: {row}")))
        .build(ui);

    Splitter::horizontal(Size::Px(WIDTH), Size::Px(70.0))
        .first_size(WIDTH / 2.0)
        .min_sizes(60.0, 60.0)
        .build(
            ui,
            |ui| {
                Text::new("Drag the").at((8.0, 24.0)).build(ui);
            },
            |ui| {
                Text::new("divider").at((12.0, 24.0)).build(ui);
            },
        );

    HoverArea::new(Size::Px(WIDTH), Size::Px(48.0))
        .on_enter(move |ui| say(ui, status, "hovering"))
        .build(ui, |ui| {
            // the pointer goes through to the area
            Text::new("Hover area")
                .selectable(false)
                .block_under(false)
                .at((12.0, 14.0))
                .build(ui);
        });

    Markdown::new("### Markdown\n\n**Bold**, `code`, and\n\n| a | b |\n|---|---|\n| 1 | 2 |")
        .build(ui);
}

fn setup(ui: &mut Ui) {
    // see-through, so the window's color of the theme shows
    let root = Frame::new(Size::Fill, Size::Fill, Color::TRANSPARENT)
        .scrollable(true)
        .scrollable_x(true);
    let root = ui.frame(root);
    ui.child_of(root, |ui| {
        let page = StackLayout::vertical(Size::Px(1280.0), Size::Auto)
            .gap(16.0)
            .padding(32.0);
        ui.stack(page, |ui| {
            let header = StackLayout::horizontal(Size::Px(1216.0), Size::Auto);
            ui.stack(header, |ui| {
                Text::new("Yoru studio")
                    .font_size(24.0)
                    .width(Size::Px(1076.0))
                    .build(ui);

                let mut light = false;
                let theme = Button::new("White theme", 140.0, 36.0).build(ui);
                theme.set_on_click(ui, move |ui| {
                    light = !light;
                    GlobalWidgetTheme::set_theme(light.then(WidgetTheme::light));
                    theme.set_text(ui, if light { "Dark theme" } else { "White theme" });
                });
            });

            let cards = ui.stack(
                StackLayout::horizontal(Size::Px(1216.0), Size::Auto).gap(16.0),
                |_| {},
            );
            // below the cards, which are filled after it is there to be told
            let status = Text::new("Try anything")
                .color(FAINT)
                .width(Size::Px(1216.0))
                .build(ui);

            ui.child_of(cards, |ui| {
                card(ui, "Choices", |ui| choices(ui, status));
                card(ui, "Inputs", |ui| inputs(ui, status));
                card(ui, "Color", |ui| popups(ui, status));
                card(ui, "Data", |ui| data(ui, status));
            });
        });
    });
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut app = App::new()
        .set_app_title("studio")
        .set_window_size(1280.0, 790.0);
    app.setup(setup);
    app.run()
}
