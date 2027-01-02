//! Every glass widget, in cards that fill the window. The Code tab shows how to build each one.
//! The line at the bottom says what the last one did. The first card plays by itself, to show the
//! animations, and the Titlebar switch trades the title bar of glass for the one of the system.

#[path = "studio/browser.rs"]
mod browser;
#[path = "studio/code.rs"]
mod code;
#[path = "studio/highlight.rs"]
mod highlight;

use std::time::Duration;
use yoru_core::input::{MouseButton, MouseKind};

use yoru::widgets::{GlobalWidgetTheme, ScrollArea, Svg, Text, Widget, WidgetColor, WidgetTheme};
use yoru_core::{
    App, FrameHandle, StackHandle, TextHandle, Ui, WindowOptions,
    layout::{Align, GridLayout, Justify, StackLayout},
    raw_elements::{frame::Frame, text::RawText},
    utils::{Color, Size, TextAlign, Vec2, Weight, WindowColor},
};
use yoru_glass::{
    GlassButton, GlassCheckbox, GlassCollapsible, GlassColorPicker, GlassComboBox, GlassDatePicker,
    GlassDropdown, GlassLoupe, GlassMarkdown, GlassMenu, GlassModal, GlassNumberInput, GlassPanel,
    GlassPasswordInput, GlassPopover, GlassProgressBar, GlassRadioGroup, GlassSlider, GlassSpinner,
    GlassSplitter, GlassTabBar, GlassTable, GlassTabs, GlassText, GlassTextInput, GlassTheme,
    GlassTitleBar, GlassToasts, GlassToggle, GlassToggleHandle, GlassTooltip, GlassTreeView,
    GlobalGlassTheme, PlainHoverArea,
};

const QUALITY: [&str; 3] = ["Low", "Medium", "High"];
const SIZES: [&str; 3] = ["Small", "Medium", "Large"];
const ACTIONS: [&str; 3] = ["Copy", "Paste", "Delete"];
const PAGES: [&str; 3] = ["Home", "Search", "Library"];
/// White on the dark theme, and the text color of the white one.
const TEXT: Color = WidgetColor::Text.of(Widget::Text, Color::WHITE);
/// What a card needs for what is in it.
const CARD_WIDTH: f32 = 330.0;
const CARD_HEIGHT: f32 = 380.0;
const GAP: f32 = 16.0;
/// How often the animated card moves on.
const STEP: Duration = Duration::from_millis(1200);
const FOLDER: &str = r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 16 16"><path d="M1 3h5l2 2h7v8H1z"/></svg>"#;
/// The window colors of the two themes, see-through so that the desktop shows.
const LIGHT_WINDOW: Color = Color::rgba(0xF6, 0xF7, 0xF9, 170);
const DARK_WINDOW: Color = Color::rgba(0x0F, 0x10, 0x14, 170);
/// Goes over the circles on the dark theme, where bright ones drown the text on the glass.
const SHADE: Color = Color::rgba(0x0F, 0x10, 0x14, 170);

fn text(ui: &mut Ui, content: &str, size: f32, at: (f32, f32)) -> TextHandle {
    let line = size * 1.6;
    let mut text = RawText::new(content.into(), Size::Px(282.0), Size::Px(line), size, TEXT)
        .at(Vec2::new(at.0, at.1));
    text.style.line_height = 1.6;
    ui.text(text)
}

fn say(ui: &mut Ui, status: TextHandle, what: String) {
    if let Some(mut line) = ui.text_mut(status) {
        line.text = what.into();
    }
}

/// Circles for the glass to show, spread over the window whatever its size. Returns the shade over
/// them, which is hidden.
fn background(ui: &mut Ui) -> FrameHandle {
    let circles = [
        (0.02, 0.0, 340.0, 0xFFC56E, 0xFF7A90),
        (0.3, 0.45, 300.0, 0x6FB1FF, 0x7C6CFF),
        (0.58, -0.08, 320.0, 0xFF8A70, 0xE5489A),
        (0.82, 0.42, 340.0, 0x6FE0A8, 0x35B8D0),
        (0.06, 0.74, 240.0, 0xC49BFF, 0x6F8CFF),
    ]
    .map(|(x, y, size, from, to)| {
        let circle = Frame::new(Size::Px(size), Size::Px(size), Color::hex(from))
            .gradient(Color::hex(to), 135.0)
            .circle();
        (ui.frame(circle), Vec2::new(x, y))
    });
    ui.on_resize(move |ui, window| {
        for (circle, at) in circles {
            if let Some(mut frame) = ui.frame_mut(circle) {
                frame.geometry.offset = Vec2::new(at.x() * window.x(), at.y() * window.y());
            }
        }
    });
    ui.frame(Frame::new(Size::Fill, Size::Fill, SHADE).visible(false))
}

fn card(ui: &mut Ui, title: &str, children: impl FnOnce(&mut Ui)) {
    GlassPanel::new(Size::Fill, Size::Px(CARD_HEIGHT)).build(ui, |ui| {
        let heading = text(ui, title, 17.0, (24.0, 14.0));
        if let Some(mut heading) = ui.text_mut(heading) {
            heading.style.weight = Weight::BOLD;
        }
        children(ui);
    });
}

/// Widgets that change by themselves, so their animations can be watched. Returns the switch that
/// it flips, for the tests. Its checkbox turns the animations of all widgets off, and stops it.
fn animated(ui: &mut Ui) -> GlassToggleHandle {
    let animations = GlassCheckbox::new("Animations", 200.0)
        .checked(true)
        .on_change(|_, on| GlobalWidgetTheme::set_animations(on))
        .at(Vec2::new(24.0, 50.0))
        .build(ui);
    let toggle = GlassToggle::new().at(Vec2::new(24.0, 92.0)).build(ui);
    GlassSpinner::new(28.0).at((270.0, 88.0)).build(ui);
    let checkbox = GlassCheckbox::new("Checkbox", 200.0)
        .at(Vec2::new(24.0, 130.0))
        .build(ui);
    let radio = GlassRadioGroup::new(["One", "Two", "Three"], 200.0)
        .selected(0)
        .at(Vec2::new(24.0, 166.0))
        .build(ui);
    let progress = GlassProgressBar::new(282.0)
        .at(Vec2::new(24.0, 276.0))
        .build(ui);
    let folding = GlassCollapsible::new("Collapsible", 282.0, 34.0)
        .at((24.0, 296.0))
        .build(ui, |ui| {
            text(ui, "Opens and closes", 14.0, (16.0, 6.0));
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
        progress.set(ui, if on { 1.0 } else { 0.0 });
        folding.set_open(ui, on);
    });
    flipped
}

fn layout(ui: &mut Ui, status: TextHandle) {
    GlassSplitter::horizontal(Size::Px(282.0), Size::Px(70.0))
        .first_size(141.0)
        .min_sizes(60.0, 60.0)
        .at((24.0, 54.0))
        .build(
            ui,
            |ui| {
                text(ui, "Drag the", 14.0, (8.0, 24.0));
            },
            |ui| {
                text(ui, "divider", 14.0, (12.0, 24.0));
            },
        );
    PlainHoverArea::new(Size::Px(282.0), Size::Px(48.0))
        .at(Vec2::new(24.0, 136.0))
        .on_enter(move |ui| say(ui, status, "Hovering".into()))
        .build(ui, |ui| {
            // the pointer goes through to the area
            GlassText::new("Hover area")
                .selectable(false)
                .block_under(false)
                .at((12.0, 14.0))
                .build(ui);
        });
    GlassTabs::new(282.0, 150.0)
        .tab("One", |ui| {
            text(ui, "The first page", 14.0, (8.0, 12.0));
        })
        .tab("Two", |ui| {
            text(ui, "The second page", 14.0, (8.0, 12.0));
        })
        .at((24.0, 204.0))
        .on_change(move |ui, i| say(ui, status, format!("Page: {i}")))
        .build(ui);
}

fn markdown(ui: &mut Ui) {
    GlassMarkdown::new("### Markdown\n\n**Bold**, `code`, and\n\n| a | b |\n|---|---|\n| 1 | 2 |")
        .width(Size::Px(282.0))
        .at((24.0, 56.0))
        .build(ui);
}

fn controls(ui: &mut Ui, status: TextHandle, toasts: GlassToasts) {
    let hover = GlassButton::new("Hover me", 135.0, 40.0)
        .at(Vec2::new(24.0, 54.0))
        .on_click(move |ui| say(ui, status, "Button clicked".into()))
        .build(ui);
    GlassTooltip::new("A glass tooltip").attach(ui, hover.root);

    GlassButton::new("Toast", 135.0, 40.0)
        .at(Vec2::new(171.0, 54.0))
        .on_click(move |ui| {
            toasts.show(ui, "Saved");
        })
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
    button.set_on_click(ui, move |ui| menu.open_below(ui, button.root.id));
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

fn values(ui: &mut Ui, status: TextHandle) {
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
    GlassTabBar::new(PAGES, 90.0)
        .at(Vec2::new(24.0, 270.0))
        .on_change(move |ui, i| say(ui, status, format!("Tab: {}", PAGES[i])))
        .build(ui);
}

fn pickers(ui: &mut Ui) {
    GlassComboBox::new(PAGES, 282.0)
        .placeholder("Combo box")
        .at((24.0, 58.0))
        .build(ui);
    GlassDatePicker::new(282.0).at((24.0, 112.0)).build(ui);
    GlassNumberInput::new(282.0)
        .range(0.0, 100.0)
        .at((24.0, 166.0))
        .build(ui);
    GlassPasswordInput::new(282.0)
        .placeholder("Password")
        .at((24.0, 220.0))
        .build(ui);

    let popover = GlassPopover::new(220.0, 80.0).build(ui, |ui| {
        text(ui, "A glass popover", 14.0, (16.0, 26.0));
    });
    let button = GlassButton::new("Popover", 135.0, 40.0)
        .at(Vec2::new(24.0, 280.0))
        .build(ui);
    button.set_on_click(ui, move |ui| popover.open_below(ui, button.root.id));
}

fn table(ui: &mut Ui) {
    let table = ["Name", "Kind"].iter().fold(
        GlassTable::new(Size::Px(282.0), Size::Px(300.0)),
        |table, &title| table.column(title, 135.0),
    );
    table
        .count(1000)
        .cell(|ui, row, column| {
            let value = if column == 0 {
                format!("Item {row}")
            } else {
                "Glass".to_string()
            };
            Text::new(&value).font_size(14.0).build(ui);
        })
        .at((24.0, 56.0))
        .build(ui);
}

fn tree(ui: &mut Ui, status: TextHandle) {
    GlassTreeView::new(282.0, 300.0)
        .roots([1, 2, 3])
        .open([1])
        .children(|node| match node {
            1..100 => (node * 10..node * 10 + 4).collect(),
            _ => Vec::new(),
        })
        .row(|ui, node| {
            let kind = if node < 100 { "Folder" } else { "File" };
            if node < 100 {
                Svg::new(FOLDER)
                    .size(16.0, 16.0)
                    .tint(Color::hex(0xFFB454))
                    .build(ui);
            }
            GlassText::new(&format!("{kind} {node}"))
                .font_size(14.0)
                .build(ui);
        })
        .on_select(move |ui, node| say(ui, status, format!("Tree: {node}")))
        .at((24.0, 56.0))
        .build(ui);
}

fn loupe(ui: &mut Ui) {
    text(ui, "Drag it over anything", 14.0, (24.0, 54.0));
    text(ui, "small print worth a closer look", 9.0, (24.0, 110.0));
    GlassCollapsible::new("Advanced", 282.0, 50.0)
        .at((24.0, 260.0))
        .build(ui, |ui| {
            GlassCheckbox::new("Verbose", 160.0)
                .at((16.0, 8.0))
                .build(ui);
        });
    // last, so it is over the rest
    GlassLoupe::new(120.0).at(Vec2::new(60.0, 70.0)).build(ui);
}

/// The first page: as many cards beside each other as fit, and the rest below.
fn widgets(ui: &mut Ui, status: TextHandle, toasts: GlassToasts) {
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
                card(ui, "Controls", |ui| controls(ui, status, toasts));
                card(ui, "Values", |ui| values(ui, status));
                card(ui, "Pickers", pickers);
                card(ui, "Color", |ui| {
                    GlassColorPicker::new(250.0)
                        .alpha(true)
                        .at((24.0, 50.0))
                        .build(ui);
                });
                card(ui, "Table", table);
                card(ui, "Tree view", |ui| tree(ui, status));
                card(ui, "Layout", |ui| layout(ui, status));
                card(ui, "Markdown", markdown);
                card(ui, "Loupe", loupe);
            });
        });
}

/// Switches between the dark theme and the white one.
fn theme_button(ui: &mut Ui, shade: FrameHandle) {
    let button = GlassButton::new("Dark theme", 140.0, 40.0).build(ui);
    let mut dark = false;
    let label = button.clone();
    button.set_on_click(ui, move |ui| {
        dark = !dark;
        // glass has a theme of its own, and the table's cells are widgets of `yoru`
        GlobalGlassTheme::set_theme(dark.then(GlassTheme::dark));
        GlobalWidgetTheme::set_theme((!dark).then(WidgetTheme::light));
        let _ = ui.set_color(
            WindowColor::Background,
            if dark { DARK_WINDOW } else { LIGHT_WINDOW },
        );
        if let Some(mut shade) = ui.frame_mut(shade) {
            shade.visible = dark;
        }
        label.set_text(ui, if dark { "White theme" } else { "Dark theme" });
    });
}

/// The switch between the title bar of glass and that of the system, and the theme.
fn title_switch(ui: &mut Ui, title_bar: StackHandle, shade: FrameHandle) {
    GlassText::new("Titlebar").width(Size::Px(60.0)).build(ui);
    GlassToggle::new()
        .on(true)
        .on_change(move |ui, on| {
            ui.set_decorations(!on);
            if let Some(mut stack) = ui.stack_mut(title_bar) {
                stack.visible = on;
            }
        })
        .build(ui);
    theme_button(ui, shade);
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
    let _ = ui.set_color(WindowColor::Background, LIGHT_WINDOW);
    let shade = background(ui);
    let toasts = GlassToasts::new().duration(Duration::from_secs(2));
    let mut pages = None;
    let window = StackLayout::vertical(Size::Fill, Size::Fill);
    ui.stack(window, |ui| {
        // the window has no decorations, so this is what moves and closes it
        let bar = StackLayout::vertical(Size::Fill, Size::Px(52.0)).padding(8.0);
        let title_bar = ui.stack(bar, |ui| {
            GlassTitleBar::new("yoru-glass studio").build(ui);
        });
        let mut header = StackLayout::horizontal(Size::Fill, Size::Px(64.0)).padding(GAP);
        header.align = Align::Center;
        header.justify = Justify::SpaceBetween;
        let mut tabs = None;
        ui.stack(header, |ui| {
            let bar = GlassTabBar::new(["Widgets", "Code"], 120.0).selected(1);
            tabs = Some(bar.build(ui));
            let mut end = StackLayout::horizontal(Size::Px(280.0), Size::Px(40.0)).gap(10.0);
            end.align = Align::Center;
            end.justify = Justify::End;
            ui.stack(end, |ui| title_switch(ui, title_bar, shade));
        });

        let mut body = None;
        let room = StackLayout::vertical(Size::Fill, Size::Fill);
        ui.stack(room, |ui| {
            body = Some(ui.frame(Frame::new(Size::Fill, Size::Fill, Color::TRANSPARENT)));
        });
        // below the pages, which are filled after it is there to be told
        let mut footer = StackLayout::horizontal(Size::Fill, Size::Px(32.0)).padding(4.0);
        footer.justify = Justify::SpaceBetween;
        let mut status = None;
        ui.stack(footer, |ui| {
            status = Some(text(ui, "Try anything", 14.0, (0.0, 0.0)));
            let line = text(ui, "", 13.0, (0.0, 0.0));
            if let Some(mut line) = ui.text_mut(line) {
                line.geometry.width = Size::Px(420.0);
                line.align = TextAlign::Right;
            }
            performance(ui, line, Seen::default());
        });

        let (Some(tabs), Some(body), Some(status)) = (tabs, body, status) else {
            return;
        };
        ui.child_of(body, |ui| {
            let page = || Frame::new(Size::Fill, Size::Fill, Color::TRANSPARENT);
            let first = ui.frame(page().visible(false));
            ui.child_of(first, |ui| widgets(ui, status, toasts));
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

/// Does what the arguments say, in order:
/// `--click 80,84 --wait 300 --type hello --key Tab --scroll 100 --screenshot studio.png --tree tree.txt --at 80,84`
#[cfg(feature = "headless")]
fn headless(mut args: impl Iterator<Item = String>) -> Result<(), Box<dyn std::error::Error>> {
    use yoru_core::input::{Key, NamedKey};
    let mut app = yoru_core::Headless::new(1200.0, 780.0, 1.0)?;
    app.setup(|ui| {
        setup(ui);
    });
    while let Some(action) = args.next() {
        let value = args.next().ok_or("an action without a value")?;
        match action.as_str() {
            "--click" | "--move" | "--at" => {
                let (x, y) = value.split_once(',').ok_or("expected x,y")?;
                let (x, y) = (x.parse()?, y.parse()?);
                match action.as_str() {
                    "--click" => app.click(x, y),
                    "--move" => app.move_to(x, y),
                    _ => print!("{}", app.debug_at(x, y)),
                }
            }
            "--wait" => app.advance(Duration::from_millis(value.parse()?)),
            "--type" => app.type_text(&value),
            "--key" => app.key(Key::Named(match value.as_str() {
                "Tab" => NamedKey::Tab,
                "Enter" => NamedKey::Enter,
                "Escape" => NamedKey::Escape,
                "Down" => NamedKey::ArrowDown,
                "Up" => NamedKey::ArrowUp,
                _ => return Err(format!("no key named {value}").into()),
            })),
            "--scroll" => app.scroll(0.0, value.parse()?),
            "--screenshot" => app.screenshot()?.save_png(value)?,
            "--tree" => std::fs::write(value, app.debug_tree())?,
            _ => return Err(format!("no action named {action}").into()),
        }
    }
    Ok(())
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let window = WindowOptions::new("yoru-glass studio")
        .size(1200.0, 780.0)
        .min_size(900.0, 640.0)
        .decorations(false)
        .transparent(true)
        // only some compositors do it, the rest show the desktop as it is
        .blur(true);
    // with the feature `headless` it can be used without a window, see `headless`
    #[cfg(feature = "headless")]
    if std::env::args().len() > 1 {
        return headless(std::env::args().skip(1));
    }
    let mut app = App::new().set_window_options(window);

    app.setup(|ui| {
        setup(ui);
    });

    app.run()
}

#[cfg(test)]
mod test {
    use super::*;
    use yoru_core::testing::{RenderTree, tree_with_gpu};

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
    fn the_studio_fits_windows_of_any_size() {
        for (width, height) in [(900, 640), (1200, 780), (1920, 1040)] {
            let Some(mut tree) = tree_with_gpu(width, height) else {
                return;
            };
            let [widgets, examples] = setup(&mut tree.ui());
            let window = Vec2::new(width as f32, height as f32);
            // it opens on the code page, and the cards are on the other
            tree.ui().frame_mut(widgets).unwrap().visible = true;
            tree.ui().frame_mut(examples).unwrap().visible = false;
            tree.prepare();

            // the cards are all across the window, and what is under it can be scrolled to
            let scroll = tree.ui().children(widgets)[0];
            let column = tree.ui().children(scroll)[0];
            let grid = tree.ui().children(column)[0];
            let cards = tree.ui().children(grid).to_vec();
            assert_eq!(cards.len(), 10);
            for card in cards {
                let area = tree.ui().area(card).unwrap();
                // one that is scrolled out of view has no area
                if area.size == Vec2::ZERO {
                    continue;
                }
                assert!(
                    area.pos.x() >= 0.0 && area.end().x() <= window.x(),
                    "{area:?}"
                );
                assert!(area.size.x() >= CARD_WIDTH, "{area:?}");
            }

            // the code page needs no scrolling as a whole
            tree.ui().frame_mut(widgets).unwrap().visible = false;
            tree.ui().frame_mut(examples).unwrap().visible = true;
            tree.prepare();
            let row = tree.ui().children(examples)[0];
            let [list, column] = tree.ui().children(row).to_vec()[..] else {
                panic!("a list and a column");
            };
            let mut panels = tree.ui().children(column).to_vec();
            panels.push(list);
            for panel in panels {
                let area = tree.ui().area(panel).unwrap();
                assert!(area.size.x() >= 200.0 && area.size.y() >= 180.0, "{area:?}");
                assert!(area.end().x() <= window.x(), "{area:?}");
                assert!(area.end().y() <= window.y(), "{area:?}");
            }
        }
    }
}
