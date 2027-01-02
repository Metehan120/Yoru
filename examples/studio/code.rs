//! One small example of every widget. The Code tab of the studio runs each one and shows its
//! source, which it takes from this file, so what is shown is what runs.

use yoru::Ui;

pub struct Example {
    pub group: &'static str,
    pub title: &'static str,
    /// Of the function.
    pub name: &'static str,
    pub about: &'static str,
    pub build: fn(&mut Ui),
}

macro_rules! examples {
    ($($(#[$when:meta])* $group:literal, $title:literal => $name:ident, $about:literal;)*) => {
        /// In the order listed, those of a group together.
        pub const EXAMPLES: &[Example] = &[$($(#[$when])* Example {
            group: $group,
            title: $title,
            name: stringify!($name),
            about: $about,
            build: $name,
        },)*];
    };
}

examples! {
    "Basics", "Button" => button,
        "Runs something when clicked, with an optional icon.";
    "Basics", "Text" => text,
        "Selectable text in any size.";
    "Basics", "Toggle" => toggle,
        "A switch that is on or off.";
    "Basics", "Checkbox" => checkbox,
        "A box to tick, with its label.";
    "Basics", "Radio group" => radio_group,
        "Picks one of a few options.";
    "Basics", "Slider" => slider,
        "A value dragged along a track, here moving a progress bar.";
    "Basics", "Spinner" => spinner,
        "Shows that something is going on.";
    "Inputs", "Text input" => text_input,
        "A field to type in, of one line or several.";
    "Inputs", "Password" => password_input,
        "A field that hides what is typed.";
    "Inputs", "Number input" => number_input,
        "A number with a range and steps.";
    "Inputs", "Dropdown" => dropdown,
        "A button that opens a list to pick from.";
    "Inputs", "Combo box" => combo_box,
        "A list that narrows as you type.";
    "Inputs", "Date picker" => date_picker,
        "A day from a calendar.";
    "Inputs", "Color picker" => color_picker,
        "A color by hue, shade or hex code.";
    "Navigation", "Tabs" => tabs,
        "Tabs with a page under each.";
    "Navigation", "Collapsible" => collapsible,
        "A section that folds away.";
    "Navigation", "Menu" => menu,
        "Actions in a list that opens at a point.";
    "Navigation", "Menu bar" => menu_bar,
        "Menus along the top of a window, with their shortcuts.";
    "Overlays", "Modal" => modal,
        "A card over the window that takes all the input.";
    "Overlays", "Popover" => popover,
        "A card that opens by what was clicked.";
    "Overlays", "Toast" => toast,
        "Short messages that go away by themselves.";
    "Overlays", "Tooltip" => tooltip,
        "A line of help where the mouse rests.";
    "Data", "Table" => table,
        "Columns of many rows, of which only those in view are built.";
    "Data", "Virtual list" => virtual_list,
        "A hundred thousand rows without building them all.";
    "Data", "Tree view" => tree_view,
        "Folders and files, of which only those in view are built.";
    "Data", "Scroll area" => scroll_area,
        "A column that scrolls when it grows.";
    "Data", "Markdown" => markdown,
        "Headings, emphasis, code and tables from a string.";
    "Layout", "Splitter" => splitter,
        "Two sides with a divider to drag.";
    "Layout", "Hover area" => hover_area,
        "Knows when the mouse is over it.";
    "Layout", "Panel" => panel,
        "A surface that takes children.";
    "Graphics", "Shapes" => shapes,
        "Rectangles, circles, triangles, stars and rings.";
    "Graphics", "Image" => image,
        "Pixels, fitted and rounded.";
    "Graphics", "Canvas" => canvas,
        "A place to draw with wgpu itself.";
    #[cfg(feature = "svg")]
    "Graphics", "SVG" => svg,
        "A vector picture, tinted and sharp at the window's scale.";
}

/// The source of the function of this name in this file.
pub fn source(name: &str) -> &'static str {
    let file = include_str!("code.rs");
    let Some(start) = file.find(&format!("\npub fn {name}(")) else {
        return "";
    };
    let body = &file[start + 1..];
    body.find("\n}\n").map_or(body, |end| &body[..end + 2])
}

pub fn button(ui: &mut Ui) {
    use yoru::{utils::Icon, widgets::Button};

    Button::new("Save", 120.0, 36.0)
        .icon(Icon::Save)
        .on_click(|_| println!("saved"))
        .build(ui);
}

pub fn text(ui: &mut Ui) {
    use yoru::widgets::Text;

    Text::new("Hello").font_size(24.0).build(ui);
    Text::new("Text can be selected and copied.").build(ui);
}

pub fn toggle(ui: &mut Ui) {
    use yoru::widgets::Toggle;

    Toggle::new()
        .on(true)
        .on_change(|_, on| println!("{on}"))
        .build(ui);
}

pub fn checkbox(ui: &mut Ui) {
    use yoru::widgets::Checkbox;

    Checkbox::new("Remember me", 200.0)
        .checked(true)
        .on_change(|_, on| println!("{on}"))
        .build(ui);
}

pub fn radio_group(ui: &mut Ui) {
    use yoru::widgets::RadioGroup;

    RadioGroup::new(["Small", "Medium", "Large"], 200.0)
        .selected(1)
        .on_change(|_, index| println!("{index}"))
        .build(ui);
}

pub fn slider(ui: &mut Ui) {
    use yoru::widgets::{ProgressBar, Slider};

    let progress = ProgressBar::new(240.0).value(0.4).build(ui);
    Slider::new(240.0)
        .value(0.4)
        .on_change(move |ui, value| progress.set(ui, value))
        .build(ui);
}

pub fn spinner(ui: &mut Ui) {
    use yoru::widgets::Spinner;

    Spinner::new(32.0).build(ui);
}

pub fn text_input(ui: &mut Ui) {
    use yoru::widgets::TextInput;

    TextInput::new(240.0)
        .placeholder("Type, then press Enter")
        .on_submit(|_, text| println!("{text}"))
        .build(ui);
    TextInput::new(240.0)
        .placeholder("Several lines")
        .multiline(true)
        .build(ui);
}

pub fn password_input(ui: &mut Ui) {
    use yoru::widgets::PasswordInput;

    PasswordInput::new(240.0).placeholder("Password").build(ui);
}

pub fn number_input(ui: &mut Ui) {
    use yoru::widgets::NumberInput;

    NumberInput::new(240.0)
        .range(0.0, 100.0)
        .step(5.0)
        .on_change(|_, value| println!("{value}"))
        .build(ui);
}

pub fn dropdown(ui: &mut Ui) {
    use yoru::widgets::Dropdown;

    Dropdown::new(["Apple", "Banana", "Cherry"], 240.0)
        .placeholder("Pick a fruit")
        .on_change(|_, index| println!("{index}"))
        .build(ui);
}

pub fn combo_box(ui: &mut Ui) {
    use yoru::widgets::ComboBox;

    ComboBox::new((1..=5_000).map(|i| format!("Option {i}")), 240.0)
        .placeholder("Type to search 5,000")
        .on_change(|_, index| println!("{index}"))
        .build(ui);
}

pub fn date_picker(ui: &mut Ui) {
    use yoru::widgets::DatePicker;

    DatePicker::new(240.0).build(ui);
}

pub fn color_picker(ui: &mut Ui) {
    use yoru::{utils::Color, widgets::ColorPicker};

    ColorPicker::new(240.0)
        .value(Color::hex(0xFFB454))
        .alpha(true)
        .build(ui);
}

pub fn tabs(ui: &mut Ui) {
    use yoru::widgets::{Tabs, Text};

    Tabs::new(320.0, 140.0)
        .tab("One", |ui| {
            Text::new("The first page").build(ui);
        })
        .tab("Two", |ui| {
            Text::new("The second page").build(ui);
        })
        .on_change(|_, index| println!("{index}"))
        .build(ui);
}

pub fn collapsible(ui: &mut Ui) {
    use yoru::{
        utils::Size,
        widgets::{Collapsible, Text},
    };

    Collapsible::new("Advanced", Size::Px(280.0)).build(ui, |ui| {
        Text::new("What was folded away").build(ui);
    });
}

pub fn menu(ui: &mut Ui) {
    use yoru::widgets::{Button, Menu};

    let menu = Menu::new(170.0)
        .item("Rename")
        .item("Duplicate")
        .separator()
        .disabled_item("Paste")
        .on_select(|_, index| println!("{index}"))
        .build();
    let button = Button::new("Open menu", 140.0, 36.0).build(ui);
    button.set_on_click(ui, move |ui| menu.open_below(ui, button.root.id));
}

pub fn menu_bar(ui: &mut Ui) {
    use yoru::{
        input::Shortcut,
        widgets::{Menu, MenuBar},
    };

    let file = Menu::new(200.0)
        .item("Open")
        .shortcut(Shortcut::cmd('o'))
        .item("Print")
        .shortcut(Shortcut::cmd('p'))
        .on_select(|_, index| println!("File: {index}"));
    let help = Menu::new(200.0).item("About");
    MenuBar::new()
        .menu("File", file)
        .menu("Help", help)
        .build(ui);
}

pub fn modal(ui: &mut Ui) {
    use yoru::{
        utils::Size,
        widgets::{Button, Modal, Text},
    };

    let modal = Modal::new(Size::Px(320.0), Size::Px(120.0)).build(ui, |ui| {
        Text::new("Escape or a click outside closes.")
            .at((24.0, 48.0))
            .build(ui);
    });
    Button::new("Open modal", 140.0, 36.0)
        .on_click(move |ui| modal.open(ui))
        .build(ui);
}

pub fn popover(ui: &mut Ui) {
    use yoru::{
        utils::Size,
        widgets::{Button, Popover, Text},
    };

    let popover = Popover::new(Size::Px(220.0), Size::Px(80.0)).build(ui, |ui| {
        Text::new("A popover").at((16.0, 28.0)).build(ui);
    });
    let button = Button::new("Open popover", 140.0, 36.0).build(ui);
    button.set_on_click(ui, move |ui| popover.open_below(ui, button.root));
}

pub fn toast(ui: &mut Ui) {
    use yoru::widgets::{Button, Toast};

    let toast = Toast::new().build(ui);
    Button::new("Show a toast", 140.0, 36.0)
        .on_click(move |ui| {
            toast.show(ui, "Saved");
        })
        .build(ui);
}

pub fn tooltip(ui: &mut Ui) {
    use yoru::widgets::{Button, Tooltip};

    let button = Button::new("Rest on me", 140.0, 36.0).build(ui);
    Tooltip::new("A tooltip").attach(ui, button.root);
}

pub fn table(ui: &mut Ui) {
    use yoru::{
        utils::Size,
        widgets::{Table, Text},
    };

    Table::new(Size::Px(420.0), Size::Px(220.0))
        .column("Name", 200.0)
        .column("Number", 200.0)
        .count(100_000)
        .cell(|ui, row, column| {
            let value = if column == 0 {
                format!("Item {row}")
            } else {
                format!("{}", row * 7 % 1000)
            };
            Text::new(&value).font_size(14.0).build(ui);
        })
        .on_select(|_, row| println!("{row}"))
        .build(ui);
}

pub fn virtual_list(ui: &mut Ui) {
    use yoru::widgets::{Text, VirtualList};

    // only the rows in view are built
    VirtualList::new(320.0, 220.0)
        .count(100_000)
        .row(|ui, index, _| {
            Text::new(&format!("Row {index}")).build(ui);
        })
        .build(ui);
}

pub fn tree_view(ui: &mut Ui) {
    use yoru::widgets::{Text, TreeView};

    // a node is a number: ten times its folder's and up
    TreeView::new(320.0, 220.0)
        .roots([1, 2, 3])
        .open([1])
        .children(|node| match node {
            1..100 => (node * 10..node * 10 + 3).collect(),
            _ => Vec::new(),
        })
        .row(|ui, node| {
            Text::new(&format!("Item {node}")).build(ui);
        })
        .on_select(|_, node| println!("{node}"))
        .build(ui);
}

pub fn scroll_area(ui: &mut Ui) {
    use yoru::{
        utils::Size,
        widgets::{ScrollArea, Text},
    };

    let log = ScrollArea::new(Size::Px(320.0), Size::Px(180.0))
        .gap(4.0)
        .padding(8.0)
        .build(ui, |_| {});
    for line in 1..=30 {
        log.add(ui, |ui| {
            Text::new(&format!("Line {line}")).build(ui);
        });
    }
}

pub fn splitter(ui: &mut Ui) {
    use yoru::{
        utils::Size,
        widgets::{Splitter, Text},
    };

    Splitter::horizontal(Size::Px(420.0), Size::Px(120.0))
        .first_size(210.0)
        .min_sizes(60.0, 60.0)
        .build(
            ui,
            |ui| {
                Text::new("Drag the").at((12.0, 48.0)).build(ui);
            },
            |ui| {
                Text::new("divider").at((12.0, 48.0)).build(ui);
            },
        );
}

pub fn hover_area(ui: &mut Ui) {
    use yoru::{
        utils::Size,
        widgets::{HoverArea, Text},
    };

    HoverArea::new(Size::Px(280.0), Size::Px(48.0))
        .on_enter(|_| println!("hovering"))
        .build(ui, |ui| {
            // the pointer goes through to the area
            Text::new("Hover area")
                .selectable(false)
                .block_under(false)
                .at((12.0, 14.0))
                .build(ui);
        });
}

pub fn panel(ui: &mut Ui) {
    use yoru::{
        utils::{Color, Size},
        widgets::{Panel, Rect},
    };

    // scrolls what does not fit
    Panel::new(Size::Px(320.0), Size::Px(180.0), Color::hex(0x2B2E38))
        .scrollable(true)
        .scrollable_x(true)
        .build(ui, |ui| {
            Rect::new(Size::Px(600.0), Size::Px(300.0), Color::hex(0xFFB454)).build(ui);
        });
}

pub fn shapes(ui: &mut Ui) {
    use yoru::{
        utils::{Color, Direction, Size},
        widgets::{Circle, Rect, Ring, Star, Triangle},
    };

    Rect::new(Size::Px(200.0), Size::Px(50.0), Color::hex(0xFFB454))
        .radius(12)
        .gradient(Color::hex(0x3E63DD), 90.0)
        .build(ui);
    Circle::new(40.0, Color::hex(0xE5484D)).build(ui);
    Triangle::new(Size::Px(40.0), Size::Px(34.0), Direction::Up, Color::WHITE).build(ui);
    Star::new(48.0, 5, Color::hex(0xFFD43B)).build(ui);
    Ring::new(48.0, 6.0, Color::hex(0x40C878))
        .sweep(0.0, 270.0)
        .build(ui);
}

pub fn image(ui: &mut Ui) {
    use std::sync::Arc;
    use yoru::{utils::Size, widgets::Image};

    // RGBA pixels, here a gradient
    let pixels: Vec<u8> = (0..64 * 64)
        .flat_map(|i| [(i % 64 * 4) as u8, (i / 64 * 4) as u8, 200, 255])
        .collect();
    Image::new(Arc::new(pixels), 64, 64)
        .size(Size::Px(160.0), Size::Px(160.0))
        .corners(16, 16, 16, 16)
        .build(ui);
}

pub fn canvas(ui: &mut Ui) {
    use yoru::{utils::Size, wgpu, widgets::Canvas};

    // drawn with wgpu itself, here only cleared
    Canvas::new(Size::Px(320.0), Size::Px(180.0), |target| {
        let color = wgpu::Color {
            r: 0.1,
            g: 0.0,
            b: 0.3,
            a: 1.0,
        };
        target
            .encoder
            .begin_render_pass(&wgpu::RenderPassDescriptor {
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: target.view,
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(color),
                        store: wgpu::StoreOp::Store,
                    },
                })],
                ..Default::default()
            });
    })
    .radius(12)
    .build(ui);
}

pub fn markdown(ui: &mut Ui) {
    use yoru::widgets::Markdown;

    Markdown::new("### Title\n\n**Bold**, `code` and\n\n| a | b |\n|---|---|\n| 1 | 2 |").build(ui);
}

#[cfg(feature = "svg")]
pub fn svg(ui: &mut Ui) {
    use yoru::{utils::Color, widgets::Svg};

    const STAR: &str = r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 16 16"><path d="M8 1l2 5h5l-4 3 2 6-5-4-5 4 2-6-4-3h5z"/></svg>"#;
    Svg::new(STAR)
        .size(96.0, 96.0)
        .tint(Color::hex(0xFFB454))
        .build(ui);
}
