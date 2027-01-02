//! One small example of every glass widget. The Code tab of the studio runs each one and shows its
//! source, which it takes from this file, so what is shown is what runs.

use yoru_core::Ui;

pub struct Example {
    pub group: &'static str,
    pub title: &'static str,
    /// Of the function.
    pub name: &'static str,
    pub about: &'static str,
    pub build: fn(&mut Ui),
}

macro_rules! examples {
    ($($group:literal, $title:literal => $name:ident, $about:literal;)*) => {
        /// In the order listed, those of a group together.
        pub const EXAMPLES: &[Example] = &[$(Example {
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
    "Navigation", "Tab bar" => tab_bar,
        "A row of tabs that says which is picked.";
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
    "Data", "Scroll area" => scroll_area,
        "A column that scrolls when it grows.";
    "Data", "Virtual list" => virtual_list,
        "A hundred thousand rows without building them all.";
    "Data", "Tree view" => tree_view,
        "Folders and files, of which only those in view are built.";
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
    "Graphics", "SVG" => svg,
        "A vector picture, tinted and sharp at the window's scale.";
    "Graphics", "Loupe" => loupe,
        "A magnifying glass that can be dragged around.";
    "Graphics", "Theme" => theme,
        "One call restyles all glass.";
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
    use yoru_core::utils::Icon;
    use yoru_glass::GlassButton;

    GlassButton::new("Save", 140.0, 40.0)
        .icon(Icon::Save)
        .on_click(|_| println!("saved"))
        .build(ui);
}

pub fn toggle(ui: &mut Ui) {
    use yoru_glass::GlassToggle;

    GlassToggle::new()
        .on(true)
        .on_change(|_, on| println!("{on}"))
        .build(ui);
}

pub fn checkbox(ui: &mut Ui) {
    use yoru_glass::GlassCheckbox;

    GlassCheckbox::new("Remember me", 200.0)
        .on_change(|_, on| println!("{on}"))
        .build(ui);
}

pub fn radio_group(ui: &mut Ui) {
    use yoru_glass::GlassRadioGroup;

    GlassRadioGroup::new(["Small", "Medium", "Large"], 200.0)
        .selected(1)
        .on_change(|_, index| println!("{index}"))
        .build(ui);
}

pub fn slider(ui: &mut Ui) {
    use yoru_glass::{GlassProgressBar, GlassSlider};

    let progress = GlassProgressBar::new(280.0).value(0.4).build(ui);
    GlassSlider::new(280.0)
        .value(0.4)
        .on_change(move |ui, value| progress.set(ui, value))
        .build(ui);
}

pub fn spinner(ui: &mut Ui) {
    use yoru_glass::GlassSpinner;

    GlassSpinner::new(32.0).build(ui);
}

pub fn text_input(ui: &mut Ui) {
    use yoru_glass::GlassTextInput;

    GlassTextInput::new(280.0)
        .placeholder("Type, then press Enter")
        .on_submit(|_, text| println!("{text}"))
        .build(ui);
    GlassTextInput::new(280.0)
        .placeholder("Several lines")
        .multiline(true)
        .build(ui);
}

pub fn password_input(ui: &mut Ui) {
    use yoru_glass::GlassPasswordInput;

    GlassPasswordInput::new(280.0)
        .placeholder("Password")
        .on_submit(|_, password| println!("{} letters", password.chars().count()))
        .build(ui);
}

pub fn number_input(ui: &mut Ui) {
    use yoru_glass::GlassNumberInput;

    GlassNumberInput::new(240.0)
        .range(0.0, 100.0)
        .step(0.5)
        .decimals(1)
        .on_change(|_, value| println!("{value}"))
        .build(ui);
}

pub fn dropdown(ui: &mut Ui) {
    use yoru_glass::GlassDropdown;

    GlassDropdown::new(["Low", "Medium", "High"], 240.0)
        .placeholder("Quality")
        .on_change(|_, index| println!("{index}"))
        .build(ui);
}

pub fn combo_box(ui: &mut Ui) {
    use yoru_glass::GlassComboBox;

    GlassComboBox::new(["Home", "Search", "Library"], 240.0)
        .placeholder("Type to search")
        .on_change(|_, index| println!("{index}"))
        .build(ui);
}

pub fn date_picker(ui: &mut Ui) {
    use yoru_glass::GlassDatePicker;

    GlassDatePicker::new(240.0).build(ui);
}

pub fn color_picker(ui: &mut Ui) {
    use yoru_core::utils::Color;
    use yoru_glass::GlassColorPicker;

    GlassColorPicker::new(240.0)
        .value(Color::hex(0x4C8DFF))
        .alpha(true)
        .build(ui);
}

pub fn tab_bar(ui: &mut Ui) {
    use yoru_glass::GlassTabBar;

    GlassTabBar::new(["Home", "Search", "Library"], 120.0)
        .on_change(|_, index| println!("{index}"))
        .build(ui);
}

pub fn tabs(ui: &mut Ui) {
    use yoru::widgets::Text;
    use yoru_glass::GlassTabs;

    GlassTabs::new(360.0, 160.0)
        .tab("One", |ui| {
            Text::new("The first page").at((12.0, 12.0)).build(ui);
        })
        .tab("Two", |ui| {
            Text::new("The second page").at((12.0, 12.0)).build(ui);
        })
        .on_change(|_, index| println!("{index}"))
        .build(ui);
}

pub fn collapsible(ui: &mut Ui) {
    use yoru_glass::{GlassCheckbox, GlassCollapsible};

    GlassCollapsible::new("Advanced", 320.0, 50.0).build(ui, |ui| {
        GlassCheckbox::new("Verbose", 160.0)
            .at((16.0, 8.0))
            .build(ui);
    });
}

pub fn menu(ui: &mut Ui) {
    use yoru_glass::{GlassButton, GlassMenu};

    let menu = GlassMenu::new(170.0)
        .item("Copy")
        .item("Paste")
        .separator()
        .disabled_item("Delete")
        .on_select(|_, index| println!("{index}"))
        .build();
    let button = GlassButton::new("Open menu", 140.0, 40.0).build(ui);
    button.set_on_click(ui, move |ui| menu.open_below(ui, button.root.id));
}

pub fn menu_bar(ui: &mut Ui) {
    use yoru_core::input::Shortcut;
    use yoru_glass::{GlassMenu, GlassMenuBar};

    let file = GlassMenu::new(200.0)
        .item("Open")
        .shortcut(Shortcut::cmd('o'))
        .item("Print")
        .shortcut(Shortcut::cmd('p'))
        .on_select(|_, index| println!("File: {index}"));
    let help = GlassMenu::new(200.0).item("About");
    GlassMenuBar::new()
        .menu("File", file)
        .menu("Help", help)
        .build(ui);
}

pub fn modal(ui: &mut Ui) {
    use yoru::widgets::Text;
    use yoru_glass::{GlassButton, GlassModal};

    let modal = GlassModal::new(320.0, 120.0)
        .on_close(|_| println!("dismissed"))
        .build(ui, |ui| {
            Text::new("Escape or a click outside closes.")
                .at((24.0, 48.0))
                .build(ui);
        });
    GlassButton::new("Open modal", 140.0, 40.0)
        .on_click(move |ui| modal.open(ui))
        .build(ui);
}

pub fn popover(ui: &mut Ui) {
    use yoru::widgets::Text;
    use yoru_glass::{GlassButton, GlassPopover};

    let popover = GlassPopover::new(220.0, 80.0).build(ui, |ui| {
        Text::new("A glass popover").at((16.0, 28.0)).build(ui);
    });
    let button = GlassButton::new("Open popover", 140.0, 40.0).build(ui);
    button.set_on_click(ui, move |ui| popover.open_below(ui, button.root.id));
}

pub fn toast(ui: &mut Ui) {
    use yoru_glass::{GlassButton, GlassToasts};

    let toasts = GlassToasts::new();
    GlassButton::new("Show a toast", 140.0, 40.0)
        .on_click(move |ui| {
            toasts.show(ui, "Saved");
        })
        .build(ui);
}

pub fn tooltip(ui: &mut Ui) {
    use yoru_core::utils::Direction;
    use yoru_glass::{GlassButton, GlassTooltip};

    let button = GlassButton::new("Rest on me", 140.0, 40.0).build(ui);
    GlassTooltip::new("A glass tooltip")
        .side(Direction::Right)
        .attach(ui, button.root);
}

pub fn table(ui: &mut Ui) {
    use yoru::widgets::Text;
    use yoru_core::utils::Size;
    use yoru_glass::GlassTable;

    GlassTable::new(Size::Px(420.0), Size::Px(240.0))
        .column("Name", 200.0)
        .column("Number", 200.0)
        .count(1000)
        .cell(|ui, row, column| {
            let value = if column == 0 {
                format!("Item {row}")
            } else {
                format!("{}", row * 7 % 1000)
            };
            Text::new(&value).font_size(14.0).build(ui);
        })
        .build(ui);
}

pub fn tree_view(ui: &mut Ui) {
    use yoru_glass::{GlassText, GlassTreeView};

    // a node is a number: ten times its folder's and up
    GlassTreeView::new(320.0, 240.0)
        .roots([1, 2, 3])
        .open([1])
        .children(|node| match node {
            1..100 => (node * 10..node * 10 + 3).collect(),
            _ => Vec::new(),
        })
        .row(|ui, node| {
            GlassText::new(&format!("Item {node}")).build(ui);
        })
        .build(ui);
}

pub fn splitter(ui: &mut Ui) {
    use yoru::widgets::Text;
    use yoru_core::utils::Size;
    use yoru_glass::GlassSplitter;

    GlassSplitter::horizontal(Size::Px(420.0), Size::Px(120.0))
        .first_size(210.0)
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

pub fn panel(ui: &mut Ui) {
    use yoru_core::utils::Size;
    use yoru_glass::{GlassButton, GlassPanel};

    GlassPanel::new(Size::Px(320.0), Size::Px(120.0)).build(ui, |ui| {
        GlassButton::new("On glass", 140.0, 40.0)
            .at((24.0, 40.0))
            .build(ui);
    });
}

pub fn loupe(ui: &mut Ui) {
    use yoru::widgets::Text;
    use yoru_core::{
        raw_elements::frame::Frame,
        utils::{Color, Size, Vec2},
    };
    use yoru_glass::GlassLoupe;

    let area = ui.frame(Frame::new(
        Size::Px(420.0),
        Size::Px(200.0),
        Color::TRANSPARENT,
    ));
    ui.child_of(area, |ui| {
        Text::new("Drag the glass over this text")
            .at((20.0, 90.0))
            .build(ui);
        GlassLoupe::new(120.0).at(Vec2::new(240.0, 40.0)).build(ui);
    });
}

pub fn theme(ui: &mut Ui) {
    use yoru_glass::{GlassButton, GlassTheme, GlobalGlassTheme};

    // for all glass: its colors change at once, the rest for what is built afterwards
    GlassButton::new("Dark glass", 140.0, 40.0)
        .on_click(|_| GlobalGlassTheme::set_theme(Some(GlassTheme::dark())))
        .build(ui);
    GlassButton::new("Light glass", 140.0, 40.0)
        .on_click(|_| GlobalGlassTheme::set_theme(None))
        .build(ui);
}

pub fn text(ui: &mut Ui) {
    use yoru_glass::GlassText;

    GlassText::new("Hello").font_size(24.0).bold().build(ui);
    GlassText::new("Text can be selected and copied.").build(ui);
}

pub fn scroll_area(ui: &mut Ui) {
    use yoru_core::utils::Size;
    use yoru_glass::{GlassScrollArea, GlassText};

    let log = GlassScrollArea::new(Size::Px(320.0), Size::Px(180.0))
        .gap(4.0)
        .padding(16.0)
        .build(ui, |_| {});
    for line in 1..=30 {
        log.add(ui, |ui| {
            GlassText::new(&format!("Line {line}")).build(ui);
        });
    }
}

pub fn virtual_list(ui: &mut Ui) {
    use yoru_glass::{GlassText, GlassVirtualList};

    // only the rows in view are built
    GlassVirtualList::new(320.0, 220.0)
        .count(100_000)
        .row(|ui, index, _| {
            GlassText::new(&format!("  Row {index}")).build(ui);
        })
        .build(ui);
}

pub fn markdown(ui: &mut Ui) {
    use yoru_core::utils::Size;
    use yoru_glass::GlassMarkdown;

    GlassMarkdown::new("### Title\n\n**Bold**, `code` and\n\n| a | b |\n|---|---|\n| 1 | 2 |")
        .width(Size::Px(360.0))
        .build(ui);
}

pub fn shapes(ui: &mut Ui) {
    use yoru_core::utils::{Color, Direction, Size};
    use yoru_glass::{PlainCircle, PlainRect, PlainRing, PlainStar, PlainTriangle};

    PlainRect::new(Size::Px(200.0), Size::Px(40.0), Color::hex(0x4C8DFF))
        .radius(12)
        .gradient(Color::hex(0x7C6CFF), 90.0)
        .build(ui);
    PlainCircle::new(32.0, Color::hex(0xE5489A)).build(ui);
    PlainTriangle::new(
        Size::Px(36.0),
        Size::Px(30.0),
        Direction::Up,
        Color::hex(0x40C878),
    )
    .build(ui);
    PlainStar::new(40.0, 5, Color::hex(0xFFB454)).build(ui);
    PlainRing::new(40.0, 6.0, Color::hex(0x35B8D0))
        .sweep(0.0, 270.0)
        .build(ui);
}

pub fn image(ui: &mut Ui) {
    use std::sync::Arc;
    use yoru_core::utils::Size;
    use yoru_glass::PlainImage;

    // RGBA pixels, here a gradient
    let pixels: Vec<u8> = (0..64 * 64)
        .flat_map(|i| [(i % 64 * 4) as u8, (i / 64 * 4) as u8, 200, 255])
        .collect();
    PlainImage::new(Arc::new(pixels), 64, 64)
        .size(Size::Px(140.0), Size::Px(140.0))
        .corners(16, 16, 16, 16)
        .build(ui);
}

pub fn canvas(ui: &mut Ui) {
    use yoru::wgpu;
    use yoru_core::utils::Size;
    use yoru_glass::PlainCanvas;

    // drawn with wgpu itself, here only cleared
    PlainCanvas::new(Size::Px(280.0), Size::Px(140.0), |target| {
        let color = wgpu::Color {
            r: 0.1,
            g: 0.2,
            b: 0.5,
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

pub fn hover_area(ui: &mut Ui) {
    use yoru_core::utils::Size;
    use yoru_glass::{GlassText, PlainHoverArea};

    PlainHoverArea::new(Size::Px(280.0), Size::Px(48.0))
        .on_enter(|_| println!("hovering"))
        .build(ui, |ui| {
            // the pointer goes through to the area
            GlassText::new("Hover area")
                .selectable(false)
                .block_under(false)
                .at((12.0, 14.0))
                .build(ui);
        });
}

pub fn svg(ui: &mut Ui) {
    use yoru::widgets::Svg;
    use yoru_core::utils::Color;

    const STAR: &str = r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 16 16"><path d="M8 1l2 5h5l-4 3 2 6-5-4-5 4 2-6-4-3h5z"/></svg>"#;
    Svg::new(STAR)
        .size(96.0, 96.0)
        .tint(Color::hex(0xFFB454))
        .build(ui);
}
