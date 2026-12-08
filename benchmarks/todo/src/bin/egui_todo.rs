//! The todo screen of `iced_todo.rs`, written in egui. `virtual` builds only the visible rows
//! (`ScrollArea::show_rows`), `plain` builds all of them.

use eframe::egui::{
    self, Align, Button, CentralPanel, Color32, CornerRadius, Frame, Layout, Margin, Rect,
    RichText, ScrollArea, TextEdit, UiBuilder, Vec2, ViewportBuilder, vec2,
};
use todo_bench::{Meter, Options, Todo, Work, options, seed};

const BG: Color32 = Color32::from_rgb(0x0F, 0x10, 0x14);
const CARD: Color32 = Color32::from_rgb(0x18, 0x1A, 0x20);
const MUTED: Color32 = Color32::from_rgb(0x9A, 0x9D, 0xAA);

const WIDTH: f32 = 560.0;
const ROW_H: f32 = 52.0;
const GAP: f32 = 8.0;

struct App {
    todos: Vec<Todo>,
    filter: usize,
    input: String,
    work: Work,
    plain: bool,
    tick: usize,
    meter: Meter,
}

impl App {
    fn row(todo: &mut Todo, ui: &mut egui::Ui) -> bool {
        let mut delete = false;
        Frame::new()
            .fill(CARD)
            .corner_radius(CornerRadius::same(10))
            .inner_margin(Margin::symmetric(16, 0))
            .show(ui, |ui| {
                let size = vec2(WIDTH - 32.0, ROW_H);
                ui.allocate_ui_with_layout(size, Layout::left_to_right(Align::Center), |ui| {
                    ui.set_min_size(size);
                    let color = if todo.done { MUTED } else { Color32::WHITE };
                    ui.checkbox(&mut todo.done, RichText::new(&todo.text).color(color));
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        let cross = RichText::new("\u{d7}").size(20.0).color(MUTED);
                        let button = Button::new(cross).frame(false);
                        delete = ui.add_sized(Vec2::splat(32.0), button).clicked();
                    });
                });
            });
        delete
    }

    fn list(&mut self, ui: &mut egui::Ui) {
        let filter = self.filter;
        let shown = |todo: &Todo| match filter {
            0 => true,
            1 => !todo.done,
            _ => todo.done,
        };
        let mut area = ScrollArea::vertical().auto_shrink(false);
        if self.work == Work::Scroll {
            area = area.vertical_scroll_offset(self.meter.scroll());
        }
        ui.spacing_mut().item_spacing.y = GAP;

        let todos = &mut self.todos;
        let mut delete = None;
        if self.plain {
            area.show(ui, |ui| {
                for (i, todo) in todos.iter_mut().enumerate() {
                    if shown(todo) && App::row(todo, ui) {
                        delete = Some(i);
                    }
                }
            });
        } else {
            // only a filtered list needs the indices of what it shows
            let view: Option<Vec<usize>> =
                (filter != 0).then(|| (0..todos.len()).filter(|&i| shown(&todos[i])).collect());
            let count = view.as_ref().map_or(todos.len(), Vec::len);
            area.show_rows(ui, ROW_H, count, |ui, rows| {
                for k in rows {
                    let i = view.as_ref().map_or(k, |view| view[k]);
                    if App::row(&mut todos[i], ui) {
                        delete = Some(i);
                    }
                }
            });
        }
        if let Some(i) = delete {
            self.todos.remove(i);
        }
    }
}

impl eframe::App for App {
    fn ui(&mut self, ui: &mut egui::Ui, _: &mut eframe::Frame) {
        if self.meter.frame() {
            ui.ctx().send_viewport_cmd(egui::ViewportCommand::Close);
            return;
        }
        if self.work == Work::Toggle {
            self.tick += 1;
            let i = self.tick % self.todos.len().min(4);
            self.todos[i].done = !self.todos[i].done;
        }
        ui.ctx().request_repaint();

        CentralPanel::default()
            .frame(Frame::new().fill(BG))
            .show(ui, |ui| {
                let side = ((ui.available_width() - WIDTH) / 2.0).max(0.0);
                let at = ui.max_rect().min + vec2(side, 24.0);
                let page = Rect::from_min_size(at, vec2(WIDTH, ui.available_height() - 48.0));
                ui.scope_builder(UiBuilder::new().max_rect(page), |ui| {
                    ui.set_width(WIDTH);
                    ui.spacing_mut().item_spacing.y = 12.0;
                    ui.label(RichText::new("Todos").size(28.0));
                    let left = self.todos.iter().filter(|t| !t.done).count();
                    let counter = format!("{left} of {} left", self.todos.len());
                    ui.label(RichText::new(counter).color(MUTED));

                    let input = TextEdit::singleline(&mut self.input)
                        .hint_text("What needs doing? Press Enter")
                        .desired_width(WIDTH)
                        .margin(Margin::same(10));
                    let submitted = ui.add(input).lost_focus()
                        && ui.input(|input| input.key_pressed(egui::Key::Enter));
                    let text = self.input.trim();
                    if submitted && !text.is_empty() {
                        self.todos.push(Todo {
                            text: text.to_string(),
                            done: false,
                        });
                        self.input.clear();
                    }

                    ui.horizontal(|ui| {
                        let gap = ui.spacing().item_spacing.x;
                        let size = vec2((WIDTH - 2.0 * gap) / 3.0, 36.0);
                        for (i, name) in ["All", "Active", "Done"].into_iter().enumerate() {
                            let tab = Button::new(name).selected(self.filter == i);
                            if ui.add_sized(size, tab).clicked() {
                                self.filter = i;
                            }
                        }
                    });

                    self.list(ui);
                });
            });
    }
}

fn main() -> eframe::Result {
    let Options { count, work, plain } = options();
    let name = format!(
        "egui {} {count} {}",
        if plain { "plain" } else { "virtual" },
        if work == Work::Scroll {
            "scroll"
        } else {
            "toggle"
        },
    );
    // started here, like the others, so the first frame times compare
    let meter = Meter::new(name);

    let mut options = eframe::NativeOptions {
        viewport: ViewportBuilder::default().with_inner_size([900.0, 700.0]),
        ..Default::default()
    };
    // one frame queued, like the others
    options.wgpu_options.surface.desired_maximum_frame_latency = Some(1);

    eframe::run_native(
        "todos",
        options,
        Box::new(move |context| {
            context.egui_ctx.set_visuals(egui::Visuals::dark());
            Ok(Box::new(App {
                todos: seed(count),
                filter: 0,
                input: String::new(),
                work,
                plain,
                tick: 0,
                meter,
            }))
        }),
    )
}
