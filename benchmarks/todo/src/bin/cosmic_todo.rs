//! The todo screen of `iced_todo.rs`, written with libcosmic's widgets.

use cosmic::{
    Application, Core, Element,
    app::{Settings, Task},
    executor,
    iced::{self, Alignment, Length, Subscription, widget::operation, widget::scrollable, window},
    widget,
};
use todo_bench::{Meter, Todo, Work, options, seed};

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

struct App {
    core: Core,
    todos: Vec<Todo>,
    filter: usize,
    input: String,
    list: widget::Id,
    work: Work,
    tick: usize,
    meter: Meter,
}

impl Application for App {
    type Executor = executor::Default;
    type Flags = (usize, Work, Meter);
    type Message = Message;
    const APP_ID: &'static str = "dev.yoru.TodoBench";

    fn core(&self) -> &Core {
        &self.core
    }

    fn core_mut(&mut self) -> &mut Core {
        &mut self.core
    }

    fn init(mut core: Core, (count, work, meter): Self::Flags) -> (Self, Task<Message>) {
        // the others have no header bar either
        core.window.show_headerbar = false;
        let app = Self {
            core,
            todos: seed(count),
            filter: 0,
            input: String::new(),
            list: widget::Id::unique(),
            work,
            tick: 0,
            meter,
        };
        (app, Task::none())
    }

    fn subscription(&self) -> Subscription<Message> {
        window::frames().map(|_| Message::Frame)
    }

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
        let tabs = ["All", "Active", "Done"].into_iter().enumerate().fold(
            widget::row::with_capacity(3),
            |row, (i, name)| {
                let tab = if i == self.filter {
                    widget::button::suggested(name)
                } else {
                    widget::button::standard(name)
                };
                row.push(tab.width(Length::Fill).on_press(Message::Filter(i)))
            },
        );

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
        let list = widget::column::with_children(rows).spacing(GAP);

        let page = widget::column::with_capacity(5)
            .push(widget::text(String::from("Todos")).size(28))
            .push(widget::text(format!("{left} of {} left", self.todos.len())))
            .push(
                widget::text_input("What needs doing? Press Enter", &self.input)
                    .on_input(Message::Input)
                    .on_submit(|_| Message::Submit),
            )
            .push(tabs)
            .push(
                widget::scrollable(list)
                    .id(self.list.clone())
                    .height(Length::Fill),
            )
            .width(WIDTH)
            .spacing(12)
            .padding([24, 0]);

        widget::container(page)
            .center_x(Length::Fill)
            .height(Length::Fill)
            .into()
    }
}

fn item(i: usize, todo: &Todo) -> Element<'_, Message> {
    let line = widget::row::with_capacity(3)
        .push(
            widget::checkbox(todo.done)
                .label(todo.text.as_str())
                .on_toggle(move |on| Message::Toggle(i, on)),
        )
        .push(widget::space::horizontal())
        .push(widget::button::text("\u{d7}").on_press(Message::Delete(i)))
        .align_y(Alignment::Center);

    widget::container(line)
        .width(WIDTH)
        .height(ROW_H)
        .padding([0, 16])
        .align_y(Alignment::Center)
        .class(cosmic::theme::Container::Card)
        .into()
}

fn main() -> iced::Result {
    let options = options();
    let name = format!(
        "libcosmic {} {}",
        options.count,
        if options.work == Work::Scroll {
            "scroll"
        } else {
            "toggle"
        },
    );
    let settings = Settings::default().size(iced::Size::new(900.0, 700.0));
    cosmic::app::run::<App>(settings, (options.count, options.work, Meter::new(name)))
}
