//! `examples/todo.rs` written in egui, with the same sizes and colors.

// the data, the scripted work and the measuring of the other apps
#[path = "../../src/lib.rs"]
mod shared;

use eframe::egui::{
    self, Align, Button, CentralPanel, Color32, Frame, Layout, Margin, RichText, ScrollArea,
    TextEdit, ViewportCommand,
};
use shared::{Meter, Todo, Work, options, seed};

const BG: Color32 = Color32::from_rgb(0x0F, 0x10, 0x14);
const CARD: Color32 = Color32::from_rgb(0x18, 0x1A, 0x20);
const MUTED: Color32 = Color32::from_rgb(0x9A, 0x9D, 0xAA);

const WIDTH: f32 = 560.0;
const ROW_H: f32 = 52.0;
const GAP: f32 = 8.0;

struct State {
    todos: Vec<Todo>,
    filter: usize,
    input: String,
    work: Work,
    plain: bool,
    tick: usize,
    meter: Meter,
}

impl eframe::App for State {
    fn ui(&mut self, ui: &mut egui::Ui, _: &mut eframe::Frame) {
        if self.meter.frame() {
            ui.ctx().send_viewport_cmd(ViewportCommand::Close);
            return;
        }
        ui.ctx().request_repaint();
        if self.work == Work::Toggle {
            self.tick += 1;
            let i = self.tick % self.todos.len().min(4);
            self.todos[i].done = !self.todos[i].done;
        }

        CentralPanel::default()
            .frame(Frame::new().fill(BG))
            .show(ui, |ui| {
                let side = ((ui.available_width() - WIDTH) / 2.0).max(0.0);
                ui.horizontal_top(|ui| {
                    ui.add_space(side);
                    ui.vertical(|ui| {
                        ui.set_width(WIDTH);
                        self.page(ui);
                    });
                });
            });
    }
}

impl State {
    fn page(&mut self, ui: &mut egui::Ui) {
        ui.add_space(24.0);
        ui.label(RichText::new("Todos").size(28.0));
        let left = self.todos.iter().filter(|t| !t.done).count();
        ui.label(RichText::new(format!("{left} of {} left", self.todos.len())).color(MUTED));

        let input = ui.add(
            TextEdit::singleline(&mut self.input)
                .hint_text("What needs doing? Press Enter")
                .desired_width(WIDTH),
        );
        if input.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) {
            let text = self.input.trim();
            if !text.is_empty() {
                self.todos.push(Todo {
                    text: text.to_string(),
                    done: false,
                });
                self.input.clear();
            }
        }

        ui.horizontal(|ui| {
            let width = (WIDTH - 2.0 * ui.spacing().item_spacing.x) / 3.0;
            for (i, name) in ["All", "Active", "Done"].into_iter().enumerate() {
                let tab = Button::new(name).selected(i == self.filter);
                if ui.add_sized([width, 36.0], tab).clicked() {
                    self.filter = i;
                }
            }
        });

        let filter = self.filter;
        let view: Vec<usize> = self
            .todos
            .iter()
            .enumerate()
            .filter(|(_, t)| match filter {
                0 => true,
                1 => !t.done,
                _ => t.done,
            })
            .map(|(i, _)| i)
            .collect();

        ui.spacing_mut().item_spacing.y = GAP;
        let mut area = ScrollArea::vertical().auto_shrink(false);
        if self.work == Work::Scroll {
            area = area.vertical_scroll_offset(self.meter.scroll());
        }
        let mut delete = None;
        let todos = &mut self.todos;
        if self.plain {
            area.show(ui, |ui| {
                for &i in &view {
                    row(ui, &mut todos[i], i, &mut delete);
                }
            });
        } else {
            area.show_rows(ui, ROW_H, view.len(), |ui, range| {
                for &i in &view[range] {
                    row(ui, &mut todos[i], i, &mut delete);
                }
            });
        }
        if let Some(i) = delete {
            self.todos.remove(i);
        }
    }
}

fn row(ui: &mut egui::Ui, todo: &mut Todo, i: usize, delete: &mut Option<usize>) {
    let color = if todo.done { MUTED } else { Color32::WHITE };
    Frame::new()
        .fill(CARD)
        .corner_radius(10.0)
        .inner_margin(Margin::symmetric(16, 0))
        .show(ui, |ui| {
            ui.set_width(WIDTH - 32.0);
            ui.set_height(ROW_H);
            ui.horizontal_centered(|ui| {
                ui.checkbox(&mut todo.done, RichText::new(&todo.text).color(color));
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    let cross = Button::new(RichText::new("\u{d7}").size(20.0).color(MUTED))
                        .frame(false);
                    if ui.add_sized([32.0, 32.0], cross).clicked() {
                        *delete = Some(i);
                    }
                });
            });
        });
}

fn main() -> eframe::Result {
    let options = options();
    let name = format!(
        "egui {} {} {}",
        if options.plain { "plain" } else { "virtual" },
        options.count,
        if options.work == Work::Scroll {
            "scroll"
        } else {
            "toggle"
        },
    );
    // started here, like the others, so the first frame times compare
    let meter = Meter::new(name);

    let native = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("todos")
            .with_inner_size([900.0, 700.0])
            .with_min_inner_size([480.0, 360.0]),
        ..Default::default()
    };
    eframe::run_native(
        "todos",
        native,
        Box::new(move |cc| {
            cc.egui_ctx.set_theme(egui::Theme::Dark);
            Ok(Box::new(State {
                todos: seed(options.count),
                filter: 0,
                input: String::new(),
                work: options.work,
                plain: options.plain,
                tick: 0,
                meter,
            }))
        }),
    )
}
