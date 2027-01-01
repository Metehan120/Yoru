//! The Code tab: a list of the widgets, and for the picked one a live example and its source.

use std::{cell::Cell, rc::Rc, time::Duration};

use yoru::{
    FrameHandle, StackHandle, TextHandle, Ui, clipboard,
    layout::{Align, Justify, StackLayout},
    raw_elements::{frame::Frame, text::RawText},
    utils::{Color, Cursor, Font, Size, Vec2, Weight, Wrap},
    widgets::{
        Button, ButtonHandle, ButtonStyle, ScrollArea, ScrollAreaHandle, Widget, WidgetColor,
    },
};

use crate::{code, highlight};

const GAP: f32 = 16.0;
const CODE_SIZE: f32 = 13.5;
const LINE_HEIGHT: f32 = 1.65;

const TEXT: Color = WidgetColor::Text.of(Widget::Text, Color::hex(0xE6E6EA));
const FAINT: Color = WidgetColor::Faint.of(Widget::Text, Color::hex(0x9A9DAA));
const HOVER: Color = WidgetColor::SurfaceHover.of(Widget::Button, Color::hex(0x2B2E38));
const ACCENT: Color = WidgetColor::Accent.of(Widget::Button, Color::hex(0xFFB454));
const ON_ACCENT: Color = WidgetColor::OnAccent.of(Widget::Button, Color::hex(0x1C1308));

fn surface(ui: &mut Ui, width: Size, height: Size, children: impl FnOnce(&mut Ui)) {
    let frame = Frame::new(width, height, crate::CARD)
        .radius(14)
        .border(1.0, crate::EDGE)
        .round_clip(true);
    let id = ui.frame(frame);
    ui.child_of(id, children);
}

fn copy_button(ui: &mut Ui) -> ButtonHandle {
    let style = ButtonStyle {
        background: WidgetColor::Surface.of(Widget::Button, Color::hex(0x22242C)),
        hover: HOVER,
        text: TEXT,
        ..ButtonStyle::default()
    };
    Button::new("Copy", 80.0, 30.0).style(style).build(ui)
}

fn copy_on_click(ui: &mut Ui, button: ButtonHandle, source: impl Fn() -> &'static str + 'static) {
    button.set_on_click(ui, move |ui| {
        clipboard::set(source());
        button.set_text(ui, "Copied");
        ui.timeout(Duration::from_secs(1), move |ui| {
            button.set_text(ui, "Copy")
        });
    });
}

/// What changes when another example is picked.
#[derive(Clone)]
struct View {
    picked: Rc<Cell<usize>>,
    /// The scroll area of each, the room over it that centers it, and the example itself.
    previews: Rc<[(FrameHandle, FrameHandle, StackHandle)]>,
    title: TextHandle,
    about: TextHandle,
    source: TextHandle,
    scroll: ScrollAreaHandle,
}

impl View {
    fn show(&self, ui: &mut Ui, index: usize) {
        self.picked.set(index);
        let example = &code::EXAMPLES[index];
        for (other, &(preview, ..)) in self.previews.iter().enumerate() {
            if let Some(mut frame) = ui.frame_mut(preview) {
                frame.visible = other == index;
            }
        }
        if let Some(mut title) = ui.text_mut(self.title) {
            title.text = example.title.to_string().into();
        }
        if let Some(mut about) = ui.text_mut(self.about) {
            about.text = example.about.to_string().into();
        }
        let source = code::source(example.name);
        if let Some(mut text) = ui.text_mut(self.source) {
            text.set_spans(highlight::spans(source, TEXT, FAINT));
            let lines = source.lines().count() as f32;
            text.geometry.height = Size::Px(lines * CODE_SIZE * LINE_HEIGHT);
        }
        self.scroll.scroll_to(ui, Vec2::ZERO);
    }
}

fn line(content: &str, size: f32, color: Color, width: Size) -> RawText {
    let height = size * 1.5;
    let mut text = RawText::new(content.into(), width, Size::Px(height), size, color);
    text.style.line_height = 1.5;
    text
}

/// A row of the list, filled while its example is picked.
fn row(ui: &mut Ui, title: &str) -> (FrameHandle, TextHandle) {
    let mut frame = Frame::new(Size::Fill, Size::Px(30.0), Color::TRANSPARENT).radius(8);
    frame.cursor = Some(Cursor::Click);
    let row = ui.frame(frame);
    let mut label = None;
    ui.child_of(row, |ui| {
        label = Some(
            ui.text(
                line(title, 14.0, TEXT, Size::Fill)
                    .at(Vec2::new(10.0, 4.5))
                    .selectable(false),
            ),
        );
    });
    (row, label.expect("built with its row"))
}

/// The list, with a heading over each group.
fn list(ui: &mut Ui, view: View) {
    let mut rows = Vec::with_capacity(code::EXAMPLES.len());
    let mut group = "";
    for example in code::EXAMPLES {
        if example.group != group {
            group = example.group;
            let mut heading = line(&group.to_uppercase(), 11.0, FAINT, Size::Fill);
            heading.style.weight = Weight::BOLD;
            heading.style.letter_spacing = 0.8;
            // room over every heading but the first
            let room = if rows.is_empty() { 4.0 } else { 14.0 };
            let holder = Frame::new(Size::Fill, Size::Px(room + 20.0), Color::TRANSPARENT);
            let holder = ui.frame(holder);
            ui.child_of(holder, |ui| {
                ui.text(heading.at(Vec2::new(10.0, room)));
            });
        }
        rows.push(row(ui, example.title));
    }

    let rows: Rc<[_]> = rows.into();
    let paint = {
        let (rows, picked) = (rows.clone(), view.picked.clone());
        move |ui: &mut Ui| {
            for (index, &(row, label)) in rows.iter().enumerate() {
                let on = index == picked.get();
                if let Some(mut frame) = ui.frame_mut(row) {
                    frame.style.color = if on { ACCENT } else { Color::TRANSPARENT };
                }
                if let Some(mut label) = ui.text_mut(label) {
                    label.style.color = if on { ON_ACCENT } else { TEXT };
                }
            }
        }
    };
    paint(ui);
    for (index, &(row, _)) in rows.iter().enumerate() {
        let (view, paint, picked) = (view.clone(), paint.clone(), view.picked.clone());
        let left = view.picked.clone();
        if let Some(mut frame) = ui.frame_mut(row) {
            frame.set_on_hover(move |_, (mut style, _)| {
                if picked.get() != index {
                    style.color = HOVER;
                }
            });
            frame.set_on_leave(move |_, (mut style, _)| {
                if left.get() != index {
                    style.color = Color::TRANSPARENT;
                }
            });
            frame.set_on_click(move |ui, _| {
                view.show(ui, index);
                paint(ui);
            });
        }
    }
}

/// Keeps the picked example in the middle of its stage, while it is smaller than that.
fn center(ui: &mut Ui, view: View) {
    ui.add_on_layout(move |ui| {
        let (preview, room, example) = view.previews[view.picked.get()];
        let (Some(stage), Some(content)) = (ui.area(preview), ui.area(example)) else {
            return;
        };
        let height = Size::Px(((stage.size.y() - content.size.y()) / 2.0).floor().max(0.0));
        // only when it moves, or every layout would ask for another
        if let Some(mut frame) = ui.frame_mut(room)
            && frame.geometry.height != height
        {
            frame.geometry.height = height;
        }
    });
}

pub fn page(ui: &mut Ui) {
    let row = StackLayout::horizontal(Size::Fill, Size::Fill)
        .gap(GAP)
        .padding(GAP);
    ui.stack(row, |ui| {
        // the list is filled last, when there is something for its rows to change
        let mut sidebar = None;
        surface(ui, Size::Px(220.0), Size::Fill, |ui| {
            let inset = StackLayout::vertical(Size::Fill, Size::Fill).padding(2.0);
            ui.stack(inset, |ui| {
                sidebar = Some(
                    ScrollArea::new(Size::Fill, Size::Fill)
                        .gap(2.0)
                        .padding(8.0)
                        .build(ui, |_| {}),
                );
            });
        });

        let mut stage = None;
        let mut code = None;
        let column = StackLayout::vertical(Size::Fill, Size::Fill).gap(GAP);
        ui.stack(column, |ui| {
            surface(ui, Size::Fill, Size::Fill, |ui| {
                let parts = StackLayout::vertical(Size::Fill, Size::Fill);
                ui.stack(parts, |ui| {
                    let heading = StackLayout::vertical(Size::Fill, Size::Px(68.0))
                        .gap(1.0)
                        .padding(12.0);
                    let mut names = None;
                    ui.stack(heading, |ui| {
                        let mut title = line("", 20.0, TEXT, Size::Fill);
                        title.style.weight = Weight::BOLD;
                        let title = ui.text(title);
                        names = Some((title, ui.text(line("", 13.0, FAINT, Size::Fill))));
                    });
                    // every example is built once, and only the picked one is seen
                    let mut previews = Vec::new();
                    let room = StackLayout::vertical(Size::Fill, Size::Fill);
                    ui.stack(room, |ui| {
                        let holder = Frame::new(Size::Fill, Size::Fill, Color::TRANSPARENT);
                        let holder = ui.frame(holder);
                        ui.child_of(holder, |ui| {
                            for (index, example) in code::EXAMPLES.iter().enumerate() {
                                previews.push(preview(ui, example.build, index == 0));
                            }
                        });
                    });
                    stage = names.map(|names| (names, previews));
                });
            });
            surface(ui, Size::Fill, Size::Fill, |ui| {
                let parts = StackLayout::vertical(Size::Fill, Size::Fill);
                ui.stack(parts, |ui| {
                    let mut bar = StackLayout::horizontal(Size::Fill, Size::Px(46.0)).padding(8.0);
                    bar.align = Align::Center;
                    bar.justify = Justify::SpaceBetween;
                    let mut copy = None;
                    ui.stack(bar, |ui| {
                        let mut name = line("Source", 14.0, FAINT, Size::Px(80.0));
                        name.style.weight = Weight::BOLD;
                        ui.text(name);
                        copy = Some(copy_button(ui));
                    });
                    let mut source = None;
                    let scroll =
                        ScrollArea::new(Size::Fill, Size::Fill)
                            .padding(14.0)
                            .build(ui, |ui| {
                                let mut text = line("", CODE_SIZE, TEXT, Size::Fill);
                                text.style.font = Font::Monospace;
                                text.style.line_height = LINE_HEIGHT;
                                text.style.wrap = Wrap::None;
                                source = Some(ui.text(text.selectable(true)));
                            });
                    code = copy
                        .zip(source)
                        .map(|(copy, source)| (copy, source, scroll));
                });
            });
        });

        let (Some(sidebar), Some(((title, about), previews)), Some((copy, source, scroll))) =
            (sidebar, stage, code)
        else {
            return;
        };
        let view = View {
            picked: Rc::default(),
            previews: previews.into(),
            title,
            about,
            source,
            scroll,
        };
        view.show(ui, 0);
        let picked = view.picked.clone();
        copy_on_click(ui, copy, move || {
            code::source(code::EXAMPLES[picked.get()].name)
        });
        center(ui, view.clone());
        sidebar.add(ui, |ui| list(ui, view));
    });
}

/// An example in the middle of a scroll area of its own.
fn preview(
    ui: &mut Ui,
    build: fn(&mut Ui),
    shown: bool,
) -> (FrameHandle, FrameHandle, StackHandle) {
    let mut parts = None;
    let area = ScrollArea::new(Size::Fill, Size::Fill).build(ui, |ui| {
        let room = ui.frame(Frame::new(Size::Fill, Size::Px(0.0), Color::TRANSPARENT));
        let mut column = StackLayout::vertical(Size::Fill, Size::Auto)
            .gap(12.0)
            .padding(GAP);
        column.align = Align::Center;
        parts = Some((room, ui.stack(column, build)));
    });
    if let Some(mut frame) = ui.frame_mut(area.root) {
        frame.visible = shown;
    }
    let (room, example) = parts.expect("built with their parent");
    (area.root, room, example)
}
