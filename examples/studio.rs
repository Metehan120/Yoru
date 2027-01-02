//! Every widget, in cards that fill the window, with a switch between the dark theme and the white
//! one. The first card plays by itself, to show the animations, which it can turn off. The Titlebar
//! switch trades the title bar of the system for the one of `yoru`.
//! The line at the bottom says what the last one did. The Code tab shows how to build each widget.
//!
//! `cargo run --example studio`

#[path = "studio/browser.rs"]
mod browser;
#[path = "studio/code.rs"]
mod code;
#[path = "studio/highlight.rs"]
mod highlight;

use std::time::Duration;
use yoru::{
    App, FrameHandle, TextHandle, Ui,
    input::Shortcut,
    layout::{Align, GridLayout, Justify, StackLayout},
    raw_elements::frame::Frame,
    utils::{Color, Ease, Size, TextAlign},
    widgets::{
        Button, Checkbox, Collapsible, ColorPicker, ComboBox, DatePicker, Dropdown,
        GlobalWidgetTheme, HoverArea, Markdown, Menu, MenuBar, Modal, NumberInput, PasswordInput,
        Popover, ProgressBar, RadioGroup, ScrollArea, Slider, Spinner, Splitter, Table, Tabs, Text,
        TextInput, TitleBar, Toast, Toggle, ToggleHandle, Tooltip, TreeView, Widget, WidgetColor,
        WidgetTheme,
    },
};

/// What a card needs for what is in it.
const CARD_WIDTH: f32 = 292.0;
const CARD_HEIGHT: f32 = 640.0;
const GAP: f32 = 16.0;
const PADDING: f32 = 20.0;
/// The room at each end of the header, the same so that the tabs are in the middle.
const SIDE: f32 = 280.0;
/// How wide what is in a card can be.
const WIDTH: f32 = CARD_WIDTH - 2.0 * PADDING;
/// How often the animated card moves on.
const STEP: Duration = Duration::from_millis(1200);

// colors of the theme, so the cards change with the widgets
const CARD: Color = WidgetColor::Card.of(Widget::Modal, Color::hex(0x181A20));
const EDGE: Color = WidgetColor::Border.of(Widget::Modal, Color::hex(0x2E313B));
const FAINT: Color = WidgetColor::Faint.of(Widget::Text, Color::hex(0x9A9DAA));

fn say(ui: &mut Ui, status: TextHandle, said: impl AsRef<str>) {
    status.set_text(ui, said.as_ref());
}

fn caption(ui: &mut Ui, text: &str) {
    Text::new(text)
        .font_size(13.0)
        .bold()
        .color(FAINT)
        .build(ui);
}

fn card(ui: &mut Ui, title: &str, build: impl FnOnce(&mut Ui)) {
    let frame = Frame::new(Size::Fill, Size::Px(CARD_HEIGHT), CARD)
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

fn choices(ui: &mut Ui, status: TextHandle) {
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

/// Widgets that change by themselves, so their animations can be watched. Returns the switch that
/// it flips, for the tests. Its checkbox turns the animations of all widgets off, and stops it.
fn animated(ui: &mut Ui) -> ToggleHandle {
    let animations = Checkbox::new("Animations", WIDTH)
        .checked(true)
        .on_change(|_, on| GlobalWidgetTheme::set_animations(on))
        .build(ui);

    caption(ui, "Switches");
    let toggle = Toggle::new().build(ui);
    let checkbox = Checkbox::new("Checkbox", WIDTH).build(ui);
    let radio = RadioGroup::new(["One", "Two", "Three"], WIDTH)
        .selected(0)
        .build(ui);

    caption(ui, "Progress");
    let progress = ProgressBar::new(WIDTH).build(ui);
    Spinner::new(28.0).build(ui);

    let folding = Collapsible::new("Collapsible", Size::Px(WIDTH))
        .build(ui, |ui| {
            Text::new("Opens and closes").build(ui);
        });

    let (flipped, mut step) = (toggle.clone(), 0);
    ui.every(toggle.root, STEP, move |ui, id| {
        // nothing to watch on the other page
        if !animations.is_checked() || !ui.is_shown(id) {
            return;
        }
        step += 1;
        let on = step % 2 == 1;
        toggle.set_on(ui, on);
        checkbox.set_checked(ui, on);
        radio.set_selected(ui, Some(step % 3));
        folding.set_open(ui, on);
        // the bar has no animation of its own
        let (from, to) = if on { (0.0, 1.0) } else { (1.0, 0.0) };
        let progress = progress.clone();
        ui.animate(progress.bar, STEP / 2, Ease::InOut, move |ui, _, t| {
            progress.set(ui, from + (to - from) * t);
        });
    });
    flipped
}

fn inputs(ui: &mut Ui, status: TextHandle) {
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

fn popups(ui: &mut Ui, status: TextHandle) {
    ColorPicker::new(WIDTH)
        .value(Color::hex(0xFFB454))
        .alpha(true)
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
        button.set_on_click(ui, move |ui| menu.open_below(ui, button.root.id));
    });

    Collapsible::new("Collapsible", Size::Px(WIDTH)).build(ui, |ui| {
        Text::new("What was folded away").build(ui);
    });
}

fn data(ui: &mut Ui, status: TextHandle) {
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

/// A made up project: a folder holds ten times its number and up, two levels down.
fn files(ui: &mut Ui, status: TextHandle) {
    TreeView::new(WIDTH, 560.0)
        .roots([1, 2, 3])
        .open([1, 10])
        .children(|node| match node {
            1..100 => (node * 10..node * 10 + 4).collect(),
            _ => Vec::new(),
        })
        .row(|ui, node| {
            #[cfg(feature = "svg")]
            if node < 100 {
                yoru::widgets::Svg::new(FOLDER)
                    .size(16.0, 16.0)
                    .tint(Color::hex(0xFFB454))
                    .build(ui);
            }
            let kind = if node < 100 { "Folder" } else { "File" };
            Text::new(&format!("{kind} {node}"))
                .font_size(14.0)
                .build(ui);
        })
        .on_select(move |ui, node| say(ui, status, format!("tree: {node}")))
        .build(ui);
}

#[cfg(feature = "svg")]
const FOLDER: &str = r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 16 16"><path d="M1 3h5l2 2h7v8H1z"/></svg>"#;

/// The bar at the top of the window, whose shortcuts work from anywhere in it.
fn menus(ui: &mut Ui) {
    let file = Menu::new(220.0)
        .item("Quit")
        .shortcut(Shortcut::cmd('q'))
        .on_select(|ui, _| ui.close());
    let view = Menu::new(220.0)
        .item("Zoom in")
        .shortcut(Shortcut::cmd('+'))
        .item("Zoom out")
        .shortcut(Shortcut::cmd('-'))
        .item("Actual size")
        .shortcut(Shortcut::cmd('0'))
        .on_select(|ui, index| match index {
            2 => ui.reset_scale_factor(),
            _ => {
                let step = if index == 0 { 0.1 } else { -0.1 };
                let scale = (ui.scale_factor() + step).clamp(0.5, 3.0);
                ui.set_scale_factor(scale);
            }
        });
    MenuBar::new()
        .menu("File", file)
        .menu("View", view)
        .build(ui);
}

/// The first page: as many cards beside each other as fit, and the rest below.
fn widgets(ui: &mut Ui, status: TextHandle) {
    ScrollArea::new(Size::Fill, Size::Fill)
        .padding(GAP)
        .build(ui, |ui| {
            let grid = GridLayout::new(Size::Fill, Size::Auto)
                .min_cell(CARD_WIDTH)
                .gap(GAP);
            ui.grid(grid, |ui| {
                card(ui, "Animated", |ui| {
                    animated(ui);
                });
                card(ui, "Choices", |ui| choices(ui, status));
                card(ui, "Inputs", |ui| inputs(ui, status));
                card(ui, "Color", |ui| popups(ui, status));
                card(ui, "Data", |ui| data(ui, status));
                card(ui, "Tree view", |ui| files(ui, status));
            });
        });
}

/// How many times some stages of a frame had run at the last look, and how long they took together.
#[derive(Clone, Copy, Default)]
struct Seen {
    ui: (usize, f64),
    encode: (usize, f64),
    gpu: (usize, f64),
}

/// Writes the times of the latest frames into `line`, a few times a second:
///
/// - `ui`: hooks, animations, updates and layout, on the CPU.
/// - `encode`: uploading, recording and submitting the frame through wgpu, on the CPU.
/// - `gpu`: the graphics card running it.
///
/// Waiting for the display, to get a frame and to show it, is in none of them.
fn performance(ui: &mut Ui, line: TextHandle, mut seen: Seen) {
    let recordings = ui.get_recordings();
    let find = |name: &str| recordings.iter().find(|recording| recording.name == name);
    // of all frames so far: how often the first of the stages ran, and the time of all of them
    let so_far = |names: &[&str]| {
        let total =
            |name| find(name).map_or(0.0, |r| r.average.as_secs_f64() * 1e3 * r.frames as f64);
        let frames = find(names[0]).map_or(0, |r| r.frames);
        (frames, names.iter().map(|&name| total(name)).sum::<f64>())
    };
    // the average since `seen`
    let latest = |now: (usize, f64), seen: &mut (usize, f64)| {
        let (before, total) = std::mem::replace(seen, now);
        // one frame is the readout's own, and writing about it would draw another, for ever
        (now.0 > before + 1).then(|| (now.1 - total) / (now.0 - before) as f64)
    };
    if let Some(took) = latest(so_far(&["frame"]), &mut seen.ui) {
        let mut said = format!("ui {took:.2} ms");
        if let Some(frame) = find("frame") {
            said += &format!(" (1% low {:.2})", frame.low.as_secs_f64() * 1e3);
        }
        let encode = so_far(&["encode", "upload", "submit"]);
        if let Some(took) = latest(encode, &mut seen.encode) {
            said += &format!(" · encode {took:.2} ms");
        }
        // not every GPU can tell
        if let Some(took) = latest(so_far(&["gpu frame"]), &mut seen.gpu) {
            said += &format!(" · gpu {took:.2} ms");
        }
        if let Some(mut text) = ui.text_mut(line) {
            text.text = said.into();
        }
    }
    ui.timeout(Duration::from_millis(250), move |ui| {
        performance(ui, line, seen)
    });
}

/// The two pages, returned for the tests.
fn setup(ui: &mut Ui) -> [FrameHandle; 2] {
    let mut pages = None;
    // see-through, so the window's color of the theme shows
    let window = StackLayout::vertical(Size::Fill, Size::Fill);
    ui.stack(window, |ui| {
        // for when the switch in the header takes the system's away
        let bar = TitleBar::new("studio").build(ui);
        if let Some(mut frame) = ui.frame_mut(bar.root) {
            frame.visible = false;
        }
        menus(ui);
        let mut header = StackLayout::horizontal(Size::Fill, Size::Px(68.0)).padding(GAP);
        header.align = Align::Center;
        header.justify = Justify::SpaceBetween;
        let mut tabs = None;
        ui.stack(header, |ui| {
            Text::new("Yoru studio")
                .font_size(22.0)
                .bold()
                .width(Size::Px(SIDE))
                .build(ui);
            // only the headers: the pages are under the whole row
            tabs = Some(
                Tabs::new(220.0, 36.0)
                    .selected(1)
                    .tab("Widgets", |_| {})
                    .tab("Code", |_| {})
                    .build(ui),
            );
            let mut end = StackLayout::horizontal(Size::Px(SIDE), Size::Px(36.0)).gap(10.0);
            end.align = Align::Center;
            end.justify = Justify::End;
            ui.stack(end, |ui| {
                Text::new("Titlebar").width(Size::Px(60.0)).build(ui);
                Toggle::new()
                    .on_change(move |ui, on| {
                        ui.set_decorations(!on);
                        if let Some(mut frame) = ui.frame_mut(bar.root) {
                            frame.visible = on;
                        }
                    })
                    .build(ui);

                let mut light = false;
                let theme = Button::new("White theme", 140.0, 36.0).build(ui);
                theme.set_on_click(ui, move |ui| {
                    light = !light;
                    GlobalWidgetTheme::set_theme(light.then(WidgetTheme::light));
                    theme.set_text(ui, if light { "Dark theme" } else { "White theme" });
                });
            });
        });

        let mut body = None;
        let room = StackLayout::vertical(Size::Fill, Size::Fill);
        ui.stack(room, |ui| {
            body = Some(ui.frame(Frame::new(Size::Fill, Size::Fill, Color::TRANSPARENT)));
        });
        // below the pages, which are filled after it is there to be told
        let mut footer = StackLayout::horizontal(Size::Fill, Size::Px(32.0)).padding(6.0);
        footer.justify = Justify::SpaceBetween;
        let mut status = None;
        ui.stack(footer, |ui| {
            status = Some(
                Text::new("Try anything")
                    .color(FAINT)
                    .width(Size::Px(440.0))
                    .build(ui),
            );
            let line = Text::new("")
                .font_size(13.0)
                .color(FAINT)
                .align(TextAlign::Right)
                .width(Size::Px(420.0))
                .build(ui);
            performance(ui, line, Seen::default());
        });

        let (Some(tabs), Some(body), Some(status)) = (tabs, body, status) else {
            return;
        };
        ui.child_of(body, |ui| {
            let page = || Frame::new(Size::Fill, Size::Fill, Color::TRANSPARENT);
            let first = ui.frame(page().visible(false));
            ui.child_of(first, |ui| widgets(ui, status));
            let second = ui.frame(page());
            ui.child_of(second, browser::page);
            tabs.set_on_change(move |ui, picked| {
                for (index, page) in [first, second].into_iter().enumerate() {
                    if let Some(mut frame) = ui.frame_mut(page) {
                        frame.visible = index == picked;
                    }
                }
            });
            pages = Some([first, second]);
        });
    });
    pages.expect("built with their parent")
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut app = App::new()
        .set_app_title("studio")
        .set_window_size(1280.0, 800.0)
        .set_min_window_size(900.0, 640.0);
    app.setup(|ui| {
        setup(ui);
    });
    app.run()
}

#[cfg(test)]
mod test {
    use super::*;
    use yoru::testing::RenderTree;

    #[test]
    fn every_example_builds_and_has_its_source() {
        for &code::Example { name, build, .. } in code::EXAMPLES {
            let mut tree = RenderTree::new();
            build(&mut tree.ui());
            let source = code::source(name);
            assert!(source.starts_with(&format!("pub fn {name}(")), "{name}");
            assert!(source.ends_with("\n}"), "{name}");
        }
    }

    #[test]
    fn the_animated_card_moves_on_by_itself() {
        let mut tree = RenderTree::new();
        let toggle = animated(&mut tree.ui());
        assert!(!toggle.is_on());
        tree.run_tasks(std::time::Instant::now() + STEP);
        assert!(toggle.is_on());
    }

    #[test]
    fn the_studio_builds() {
        setup(&mut RenderTree::new().ui());
    }
}
