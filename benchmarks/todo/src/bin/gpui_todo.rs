//! `examples/todo.rs` written in gpui, with the same sizes and colors.
//!
//! gpui has no stock widgets, so the checkboxes, tabs and buttons are divs. The text field is
//! drawn but cannot be typed into, since the run is scripted and never types.

use gpui::{
    App, Bounds, Context, IntoElement, Render, ScrollHandle, UniformListScrollHandle, Window,
    WindowBounds, WindowOptions, div, point, prelude::*, px, rgb, size, uniform_list,
};
use gpui_platform::application;
use todo_bench::{Meter, Options, Todo, Work, options, seed};

const BG: u32 = 0x0F1014;
const CARD: u32 = 0x181A20;
const MUTED: u32 = 0x9A9DAA;
const DANGER: u32 = 0xE5484D;
const ACCENT: u32 = 0x7C5CFF;
const FIELD: u32 = 0x22242C;

const WIDTH: f32 = 560.0;
const ROW_H: f32 = 52.0;
const GAP: f32 = 8.0;

struct Todos {
    todos: Vec<Todo>,
    filter: usize,
    work: Work,
    plain: bool,
    tick: usize,
    meter: Meter,
    list: UniformListScrollHandle,
    column: ScrollHandle,
}

impl Todos {
    fn shown(&self) -> Vec<usize> {
        let filter = self.filter;
        (0..self.todos.len())
            .filter(|&i| match filter {
                0 => true,
                1 => !self.todos[i].done,
                _ => self.todos[i].done,
            })
            .collect()
    }

    fn row(&self, i: usize, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let todo = &self.todos[i];
        let color = if todo.done { MUTED } else { 0xFFFFFF };
        let mark = div()
            .id(("check", i))
            .flex_none()
            .size(px(20.0))
            .rounded(px(5.0))
            .border_2()
            .border_color(rgb(if todo.done { ACCENT } else { 0x3A3D49 }))
            .bg(rgb(if todo.done { ACCENT } else { FIELD }))
            .on_click(cx.listener(move |this, _, _, cx| {
                this.todos[i].done = !this.todos[i].done;
                cx.notify();
            }));
        let delete = div()
            .id(("delete", i))
            .flex_none()
            .size(px(32.0))
            .rounded(px(8.0))
            .flex()
            .items_center()
            .justify_center()
            .text_size(px(20.0))
            .text_color(rgb(MUTED))
            .hover(|style| style.bg(rgb(DANGER)))
            .child("\u{d7}")
            .on_click(cx.listener(move |this, _, _, cx| {
                this.todos.remove(i);
                cx.notify();
            }));

        div()
            .w(px(WIDTH))
            .h(px(ROW_H))
            .flex_none()
            .px(px(16.0))
            .rounded(px(10.0))
            .bg(rgb(CARD))
            .flex()
            .flex_row()
            .items_center()
            .justify_between()
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(10.0))
                    .text_size(px(15.0))
                    .text_color(rgb(color))
                    .child(mark)
                    .child(todo.text.clone()),
            )
            .child(delete)
    }
}

impl Render for Todos {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if self.meter.frame() {
            cx.quit();
        }
        match self.work {
            Work::Scroll => {
                let at = point(px(0.0), px(-self.meter.scroll()));
                if self.plain {
                    self.column.set_offset(at);
                } else {
                    self.list.0.borrow().base_handle.set_offset(at);
                }
            }
            Work::Toggle => {
                self.tick += 1;
                let i = self.tick % self.todos.len().min(4);
                self.todos[i].done = !self.todos[i].done;
            }
        }
        // a frame every frame, like the others
        window.request_animation_frame();

        let left = self.todos.iter().filter(|t| !t.done).count();
        let shown = self.shown();

        let tabs = div().flex().gap(px(4.0)).children(
            ["All", "Active", "Done"]
                .into_iter()
                .enumerate()
                .map(|(i, name)| {
                    let active = i == self.filter;
                    div()
                        .id(("tab", i))
                        .flex_1()
                        .h(px(36.0))
                        .rounded(px(8.0))
                        .flex()
                        .items_center()
                        .justify_center()
                        .text_size(px(15.0))
                        .text_color(rgb(if active { 0xFFFFFF } else { MUTED }))
                        .bg(rgb(if active { ACCENT } else { FIELD }))
                        .child(name)
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.filter = i;
                            cx.notify();
                        }))
                }),
        );

        let list = if self.plain {
            div()
                .id("list")
                .flex_1()
                .min_h_0()
                .overflow_y_scroll()
                .track_scroll(&self.column)
                .flex()
                .flex_col()
                .gap(px(GAP))
                .children(shown.iter().map(|&i| self.row(i, cx)))
                .into_any_element()
        } else {
            let count = shown.len();
            uniform_list(
                "list",
                count,
                cx.processor(move |this, range: std::ops::Range<usize>, _, cx| {
                    let shown = this.shown();
                    range
                        .filter_map(|n| shown.get(n).copied())
                        .map(|i| div().pb(px(GAP)).child(this.row(i, cx)))
                        .collect::<Vec<_>>()
                }),
            )
            .track_scroll(&self.list)
            .flex_1()
            .into_any_element()
        };

        div()
            .size_full()
            .bg(rgb(BG))
            .flex()
            .justify_center()
            .py(px(24.0))
            .child(
                div()
                    .w(px(WIDTH))
                    .h_full()
                    .flex()
                    .flex_col()
                    .gap(px(12.0))
                    .text_color(rgb(0xFFFFFF))
                    .child(div().text_size(px(28.0)).child("Todos"))
                    .child(
                        div()
                            .text_size(px(15.0))
                            .text_color(rgb(MUTED))
                            .child(format!("{left} of {} left", self.todos.len())),
                    )
                    .child(
                        div()
                            .h(px(40.0))
                            .px(px(12.0))
                            .rounded(px(8.0))
                            .bg(rgb(FIELD))
                            .flex()
                            .items_center()
                            .text_size(px(15.0))
                            .text_color(rgb(MUTED))
                            .child("What needs doing? Press Enter"),
                    )
                    .child(tabs)
                    .child(list),
            )
    }
}

fn main() {
    let Options { count, work, plain } = options();
    let name = format!(
        "gpui {} {count} {}",
        if plain { "plain" } else { "virtual" },
        if work == Work::Scroll {
            "scroll"
        } else {
            "toggle"
        },
    );
    // started here, like the others, so the first frame times compare
    let meter = Meter::new(name);

    application().run(move |cx: &mut App| {
        let bounds = Bounds::centered(None, size(px(900.0), px(700.0)), cx);
        cx.open_window(
            WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(bounds)),
                ..Default::default()
            },
            move |_, cx| {
                cx.new(|_| Todos {
                    todos: seed(count),
                    filter: 0,
                    work,
                    plain,
                    tick: 0,
                    meter,
                    list: UniformListScrollHandle::new(),
                    column: ScrollHandle::new(),
                })
            },
        )
        .detach_and_log_err(cx);
        cx.activate(true);
    });
}
