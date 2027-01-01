//! What `round_clip` cuts, case by case. The toggle at the top turns it off and on for all of them,
//! and the stripes are there to show that what is behind a corner stays visible.

use std::{
    cell::{Cell, RefCell},
    rc::Rc,
    sync::Arc,
    time::Duration,
};

use yoru::{
    App, FrameHandle, TextHandle, Ui,
    layout::StackLayout,
    raw_elements::frame::{Frame, Texture},
    utils::{Color, Size, Vec2},
    widgets::{Panel, Text, Toggle, VirtualList, VirtualListStyle},
};

const BG: Color = Color::hex(0x0F1014);
const STRIPE: Color = Color::hex(0x252A3A);
const CARD: Color = Color::hex(0x181A20);
const MUTED: Color = Color::hex(0x9A9DAA);
const ACCENT: Color = Color::hex(0xFFB454);
const BLUE: Color = Color::hex(0x3FA9FF);
const RED: Color = Color::hex(0xE5484D);

const COLUMNS: usize = 5;
const CELL: Vec2 = Vec2::new(270.0, 215.0);
const START: Vec2 = Vec2::new(40.0, 90.0);
const WIDTH: f32 = 230.0;
const HEIGHT: f32 = 160.0;

/// Every frame with a round clip, for the toggle.
type Clips = Rc<RefCell<Vec<FrameHandle>>>;

/// Puts one case after the other into a grid.
struct Cases {
    count: usize,
    clips: Clips,
}

impl Cases {
    /// The place of the next case, which gets its name under it.
    fn place(&mut self, ui: &mut Ui, name: &str) -> Vec2 {
        let (column, row) = (self.count % COLUMNS, self.count / COLUMNS);
        self.count += 1;
        let at = START + Vec2::new(column as f32 * CELL.x(), row as f32 * CELL.y());
        Text::new(name)
            .color(MUTED)
            .width(Size::Px(WIDTH))
            .at(at + Vec2::new(0.0, HEIGHT + 8.0))
            .build(ui);
        at
    }

    /// A case that is a frame with a round clip: `look` changes the frame, and `fill` is what it
    /// holds.
    fn add(
        &mut self,
        ui: &mut Ui,
        name: &str,
        look: impl FnOnce(Frame) -> Frame,
        fill: impl FnOnce(&mut Ui),
    ) -> FrameHandle {
        let at = self.place(ui, name);
        let frame = Frame::new(Size::Px(WIDTH), Size::Px(HEIGHT), CARD);
        let id = ui.frame(look(frame.radius(28).at(at)).round_clip(true));
        self.clips.borrow_mut().push(id);
        ui.child_of(id, fill);
        id
    }
}

fn picture(size: u32) -> Option<Box<Texture>> {
    let mut rgba = Vec::with_capacity((size * size * 4) as usize);
    for y in 0..size {
        for x in 0..size {
            rgba.extend([(x * 255 / size) as u8, (y * 255 / size) as u8, 200, 255]);
        }
    }
    Texture::new(Arc::new(rgba), size, size).map(Box::new)
}

fn image() -> Frame {
    let mut frame = Frame::new(Size::Fill, Size::Fill, Color::TRANSPARENT);
    frame.texture = picture(64);
    frame
}

/// The color of row `i`, so rows next to each other differ.
fn shade(i: usize) -> Color {
    BLUE.lerp(RED, (i % 8) as f32 / 7.0)
}

fn row(ui: &mut Ui, i: usize, width: Size, height: Size) {
    let row = ui.frame(Frame::new(width, height, shade(i)));
    ui.child_of(row, |ui| {
        Text::new(&format!("row {i}"))
            .at(Vec2::new(10.0, 7.0))
            .build(ui);
    });
}

fn cases(ui: &mut Ui, clips: &Clips) {
    let mut cases = Cases {
        count: 0,
        clips: clips.clone(),
    };

    let scrolls = |frame: Frame| frame.scrollable(true);
    cases.add(ui, "a list that scrolls", scrolls, |ui| {
        ui.stack(StackLayout::vertical(Size::Fill, Size::Auto), |ui| {
            for i in 0..40 {
                row(ui, i, Size::Fill, Size::Px(34.0));
            }
        });
    });

    let bordered = |frame: Frame| frame.scrollable(true).border(6.0, ACCENT);
    cases.add(ui, "a list in a border", bordered, |ui| {
        ui.stack(StackLayout::vertical(Size::Fill, Size::Auto), |ui| {
            for i in 0..40 {
                row(ui, i, Size::Fill, Size::Px(34.0));
            }
        });
    });

    let sideways = |frame: Frame| frame.scrollable_x(true);
    cases.add(ui, "sideways, shift and the wheel", sideways, |ui| {
        ui.stack(StackLayout::horizontal(Size::Auto, Size::Fill), |ui| {
            for i in 0..20 {
                row(ui, i, Size::Px(70.0), Size::Fill);
            }
        });
    });

    let at = cases.place(ui, "a virtual list of 10,000 rows");
    let list = VirtualList::new(WIDTH, HEIGHT)
        .at(at)
        .style(VirtualListStyle {
            background: CARD,
            radius: 28,
            gap: 0.0,
            ..VirtualListStyle::default()
        })
        .round_clip(true)
        .count(10_000)
        .row(|ui, i, _| row(ui, i, Size::Fill, Size::Px(34.0)))
        .build(ui);
    clips.borrow_mut().push(list.list);

    cases.add(
        ui,
        "an image",
        |frame| frame,
        |ui| {
            ui.frame(image());
        },
    );

    cases.add(
        ui,
        "text up to the edge",
        |frame| frame,
        |ui| {
            Text::new(&"the quick brown fox jumps over the lazy dog ".repeat(12))
                .width(Size::Px(WIDTH))
                .build(ui);
        },
    );

    let corners = |frame: Frame| frame.corners(80, 0, 40, 12);
    cases.add(ui, "every corner different", corners, |ui| {
        let fill = Frame::new(Size::Fill, Size::Fill, ACCENT);
        ui.frame(fill.gradient(BLUE, 135.0));
    });

    let circle = |frame: Frame| frame.circle();
    cases.add(ui, "a pill", circle, |ui| {
        ui.frame(image());
    });

    // the inner one starts in a corner of the outer one, which cuts it too
    let inner = cases.clips.clone();
    cases.add(
        ui,
        "one in another",
        |frame| frame.radius(60),
        |ui| {
            let frame = Frame::new(Size::Px(170.0), Size::Px(120.0), BG).radius(40);
            let id = ui.frame(frame.round_clip(true));
            inner.borrow_mut().push(id);
            ui.child_of(id, |ui| {
                ui.frame(Frame::new(Size::Fill, Size::Fill, RED).gradient(ACCENT, 90.0));
            });
        },
    );

    let tilted = |frame: Frame| frame.rotation(-8.0);
    cases.add(ui, "a panel that is tilted", tilted, |ui| {
        ui.frame(image());
    });

    cases.add(
        ui,
        "a child that is tilted",
        |frame| frame,
        |ui| {
            let child = Frame::new(Size::Px(260.0), Size::Px(90.0), ACCENT)
                .radius(16)
                .border(6.0, BLUE);
            ui.frame(child.at((-20.0, 60.0)).rotation(-30.0));
        },
    );

    cases.add(
        ui,
        "a child that spins",
        |frame| frame.radius(70),
        |ui| {
            let child = Frame::new(Size::Px(300.0), Size::Px(110.0), BLUE).gradient(RED, 90.0);
            let child = ui.frame(child.at((-35.0, 25.0)));
            ui.every(child, Duration::from_millis(16), |ui, id| {
                if let Some(mut frame) = ui.frame_mut(id) {
                    frame.geometry.rotation = (frame.geometry.rotation + 0.6) % 360.0;
                }
            });
        },
    );

    // the button fills the panel, and is not there where it is cut off
    cases.add(
        ui,
        "clicks, not in the corners",
        |frame| frame.radius(80),
        |ui| {
            let clicks = Cell::new(0);
            let mut button = Frame::new(Size::Fill, Size::Fill, BLUE);
            let mut label = None;
            button.set_on_hover(|_, (mut style, _)| style.color = ACCENT);
            button.set_on_leave(|_, (mut style, _)| style.color = BLUE);
            let shown = Rc::new(Cell::new(None::<TextHandle>));
            let text = shown.clone();
            button.set_on_click(move |ui, _| {
                clicks.set(clicks.get() + 1);
                if let Some(id) = text.get() {
                    id.set_text(ui, &format!("{} clicks", clicks.get()));
                }
            });
            let button = ui.frame(button);
            ui.child_of(button, |ui| {
                label = Some(
                    Text::new("0 clicks")
                        .color(BG)
                        .width(Size::Px(100.0))
                        .at(Vec2::new(80.0, 70.0))
                        .build(ui),
                );
            });
            shown.set(label);
        },
    );
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut app = App::new()
        .set_app_title("round clip".to_string())
        .set_window_size(1400.0, 760.0);

    app.setup(|ui| {
        Panel::new(Size::Fill, Size::Fill, BG)
            .scrollable(true)
            .build(ui, |ui| {
                for i in 0..36 {
                    let stripe = Frame::new(Size::Fill, Size::Px(10.0), STRIPE);
                    ui.frame(stripe.at((0.0, 80.0 + i as f32 * 20.0)));
                }

                Text::new("round_clip")
                    .font_size(24.0)
                    .at(Vec2::new(40.0, 24.0))
                    .build(ui);

                let clips = Clips::default();
                cases(ui, &clips);

                let toggle = Toggle::new().on(true).at(Vec2::new(200.0, 28.0)).build(ui);
                toggle.set_on_change(move |ui, on| {
                    for &id in clips.borrow().iter() {
                        // `clip` stays on, so this shows square against round
                        if let Some(mut frame) = ui.frame_mut(id) {
                            frame.round_clip = on;
                        }
                    }
                });
            });
    });

    app.run()
}
