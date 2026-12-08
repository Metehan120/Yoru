//! `examples/todo.rs` written in iced, with the same sizes and colors.

use std::cell::RefCell;

use iced::{
    Background, Border, Color, Element, Length, Subscription, Task, Theme, color,
    widget::{
        Id, button, checkbox, column, container, operation, row, scrollable, space, text,
        text_input,
    },
    window,
};
use todo_bench::{Meter, Todo, Work, options, seed};

const BG: Color = color!(0x0F1014);
const CARD: Color = color!(0x181A20);
const MUTED: Color = color!(0x9A9DAA);
const DANGER: Color = color!(0xE5484D);

const WIDTH: f32 = 560.0;
const ROW_H: f32 = 52.0;
const GAP: f32 = 8.0;

#[derive(Clone, Debug)]
enum Message {
    Frame,
    Input(String),
    Submit,
    Filter(usize),
    Toggle(usize, bool),
    Delete(usize),
}

struct State {
    todos: Vec<Todo>,
    filter: usize,
    input: String,
    list: Id,
    work: Work,
    tick: usize,
    meter: Meter,
}

impl State {
    fn update(&mut self, message: Message) -> Task<Message> {
        match message {
            Message::Frame => {
                if self.meter.frame() {
                    return iced::exit();
                }
                match self.work {
                    Work::Scroll => {
                        let offset = scrollable::AbsoluteOffset {
                            x: 0.0,
                            y: self.meter.scroll(),
                        };
                        return operation::scroll_to(self.list.clone(), offset);
                    }
                    Work::Toggle => {
                        self.tick += 1;
                        let i = self.tick % self.todos.len().min(4);
                        self.todos[i].done = !self.todos[i].done;
                    }
                }
            }
            Message::Input(input) => self.input = input,
            Message::Submit => {
                let text = self.input.trim();
                if !text.is_empty() {
                    self.todos.push(Todo {
                        text: text.to_string(),
                        done: false,
                    });
                    self.input.clear();
                }
            }
            Message::Filter(filter) => self.filter = filter,
            Message::Toggle(i, done) => self.todos[i].done = done,
            Message::Delete(i) => {
                self.todos.remove(i);
            }
        }
        Task::none()
    }

    fn view(&self) -> Element<'_, Message> {
        let left = self.todos.iter().filter(|t| !t.done).count();
        let tabs = row(["All", "Active", "Done"]
            .into_iter()
            .enumerate()
            .map(|(i, name)| {
                button(text(name).center().width(Length::Fill))
                    .width(Length::Fill)
                    .height(36.0)
                    .style(if i == self.filter {
                        button::primary
                    } else {
                        button::secondary
                    })
                    .on_press(Message::Filter(i))
                    .into()
            }));

        let filter = self.filter;
        let rows = self
            .todos
            .iter()
            .enumerate()
            .filter(move |(_, t)| match filter {
                0 => true,
                1 => !t.done,
                _ => t.done,
            })
            .map(|(i, todo)| item(i, todo));

        let page = column![
            text("Todos").size(28),
            text(format!("{left} of {} left", self.todos.len())).color(MUTED),
            text_input("What needs doing? Press Enter", &self.input)
                .on_input(Message::Input)
                .on_submit(Message::Submit)
                .padding(10),
            tabs,
            scrollable(column(rows).spacing(GAP))
                .id(self.list.clone())
                .height(Length::Fill),
        ]
        .width(WIDTH)
        .spacing(12)
        .padding([24, 0]);

        container(page)
            .center_x(Length::Fill)
            .height(Length::Fill)
            .style(|_: &Theme| container::Style {
                background: Some(Background::Color(BG)),
                ..Default::default()
            })
            .into()
    }

    fn subscription(&self) -> Subscription<Message> {
        window::frames().map(|_| Message::Frame)
    }
}

fn item(i: usize, todo: &Todo) -> Element<'_, Message> {
    let color = if todo.done { MUTED } else { Color::WHITE };
    let line = row![
        checkbox(todo.done)
            .label(todo.text.as_str())
            .on_toggle(move |on| Message::Toggle(i, on))
            .style(move |theme: &Theme, status| checkbox::Style {
                text_color: Some(color),
                ..checkbox::primary(theme, status)
            }),
        space::horizontal(),
        button(text("\u{d7}").size(20).center().width(Length::Fill))
            .width(32.0)
            .height(32.0)
            .padding(0)
            .style(|_: &Theme, status| button::Style {
                background: (status == button::Status::Hovered)
                    .then_some(Background::Color(DANGER)),
                text_color: MUTED,
                border: Border::default().rounded(8),
                ..Default::default()
            })
            .on_press(Message::Delete(i)),
    ]
    .align_y(iced::Center);

    container(line)
        .width(WIDTH)
        .height(ROW_H)
        .padding([0, 16])
        .align_y(iced::Center)
        .style(|_: &Theme| container::Style {
            background: Some(Background::Color(CARD)),
            border: Border::default().rounded(10),
            ..Default::default()
        })
        .into()
}

fn main() -> iced::Result {
    let options = options();
    let name = format!(
        "iced {} {}",
        options.count,
        if options.work == Work::Scroll {
            "scroll"
        } else {
            "toggle"
        },
    );
    // started here, like the other one, so the first frame times compare
    let meter = RefCell::new(Some(Meter::new(name)));

    iced::application(
        move || State {
            todos: seed(options.count),
            filter: 0,
            input: String::new(),
            list: Id::unique(),
            work: options.work,
            tick: 0,
            meter: meter.borrow_mut().take().expect("boots once"),
        },
        State::update,
        State::view,
    )
    .subscription(State::subscription)
    .theme(|_: &State| Theme::Dark)
    .title("todos")
    .window_size((900.0, 700.0))
    .run()
}
