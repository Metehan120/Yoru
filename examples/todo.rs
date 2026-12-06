use std::{
    cell::{Cell, RefCell},
    rc::Rc,
    sync::Arc,
};

use yoru::{
    App, Ui, Waker,
    elements::NodeId,
    utils::{Color, Size, Vec2},
    widgets::{
        Button, ButtonStyle, Checkbox, CheckboxStyle, Panel, Tabs, Text, TextInput, TextInputStyle,
        VirtualHandle, VirtualList, VirtualListStyle,
    },
};

const BG: Color = Color::hex(0x0F1014);
const CARD: Color = Color::hex(0x181A20);
const WHITE: Color = Color::hex(0xFFFFFF);
const MUTED: Color = Color::hex(0x9A9DAA);
const DANGER: Color = Color::hex(0xE5484D);
const CLEAR: Color = Color::rgba(0, 0, 0, 0);

const WIDTH: f32 = 560.0;
const ROW_H: f32 = 52.0;
const GAP: f32 = 8.0;
const LIST_H: f32 = 470.0;

struct Todo {
    text: String,
    done: bool,
}

struct State {
    todos: RefCell<Vec<Todo>>,
    filter: Cell<usize>,
    view: RefCell<Vec<usize>>,
    list: RefCell<Option<VirtualHandle>>,
    counter: NodeId,
}

type Cx = Rc<State>;

fn seed() -> Vec<Todo> {
    [
        ("Write the README", true),
        ("Add a todo app example", false),
        ("Profile the renderer", false),
        ("Buy milk", false),
    ]
    .into_iter()
    .map(|(text, done)| Todo {
        text: text.to_string(),
        done,
    })
    .collect()
}

fn shown(filter: usize, todo: &Todo) -> bool {
    match filter {
        0 => true,
        1 => !todo.done,
        _ => todo.done,
    }
}

fn render(ui: &mut Ui, cx: &Cx) {
    let todos = cx.todos.borrow();
    let left = todos.iter().filter(|t| !t.done).count();
    if let Some(l) = ui.text_mut(cx.counter) {
        l.text = Arc::new(format!("{left} of {} left", todos.len()));
    }

    let filter = cx.filter.get();
    let view: Vec<usize> = todos
        .iter()
        .enumerate()
        .filter(|(_, todo)| shown(filter, todo))
        .map(|(i, _)| i)
        .collect();
    let count = view.len();
    *cx.view.borrow_mut() = view;
    drop(todos);

    let list = cx.list.borrow().clone();
    if let Some(list) = list {
        list.set_count(ui, count);
    }
}

fn row(ui: &mut Ui, cx: &Cx, i: usize, todo: &Todo) -> NodeId {
    let (toggle, delete) = (cx.clone(), cx.clone());

    Panel::new(Size::Px(WIDTH), Size::Px(ROW_H), CARD)
        .radius(10)
        .build(ui, |ui| {
            Checkbox::new(&todo.text, WIDTH - 90.0)
                .at(Vec2::new(16.0, (ROW_H - 24.0) / 2.0))
                .checked(todo.done)
                .style(CheckboxStyle {
                    text: if todo.done { MUTED } else { WHITE },
                    ..CheckboxStyle::default()
                })
                .on_change(move |ui, on| {
                    toggle.todos.borrow_mut()[i].done = on;
                    render(ui, &toggle);
                })
                .build(ui);

            Button::new("\u{d7}", 32.0, 32.0)
                .at(Vec2::new(WIDTH - 48.0, (ROW_H - 32.0) / 2.0))
                .style(ButtonStyle {
                    background: CLEAR,
                    hover: DANGER,
                    text: MUTED,
                    radius: 8,
                    font_size: 20.0,
                    ..ButtonStyle::default()
                })
                .on_click(move |ui| {
                    delete.todos.borrow_mut().remove(i);
                    render(ui, &delete);
                })
                .build(ui);
        })
}

fn center(ui: &mut Ui, id: NodeId, x: f32) {
    if let Some(f) = ui.frame_mut(id) {
        f.geometry.offset = Vec2::new(x, f.geometry.offset.y());
    } else if let Some(l) = ui.text_mut(id) {
        l.geometry.offset = Vec2::new(x, l.geometry.offset.y());
    }
}

fn build(ui: &mut Ui, waker: &Waker) {
    Panel::new(Size::Fill, Size::Fill, BG).build(ui, |ui| {
        let title = Text::new("Todos")
            .font_size(28.0)
            .at(Vec2::new(40.0, 24.0))
            .build(ui);

        let counter = Text::new("")
            .color(MUTED)
            .width(Size::Px(WIDTH))
            .at(Vec2::new(40.0, 68.0))
            .build(ui);

        let cx: Cx = Rc::new(State {
            todos: RefCell::new(seed()),
            filter: Cell::new(0),
            view: RefCell::new(Vec::new()),
            list: RefCell::new(None),
            counter,
        });

        let rows = cx.clone();
        let list = VirtualList::new(WIDTH, LIST_H)
            .at(Vec2::new(40.0, 210.0))
            .fit(|window| Vec2::new(WIDTH, (window.y() - 210.0 - 24.0).max(120.0)))
            .style(VirtualListStyle {
                gap: GAP,
                ..VirtualListStyle::default()
            })
            .row(move |ui, k, _| {
                let i = rows.view.borrow()[k];
                let todos = rows.todos.borrow();
                row(ui, &rows, i, &todos[i]);
            })
            .build(ui);
        let list_id = list.list;
        *cx.list.borrow_mut() = Some(list);

        let add = cx.clone();
        let input = TextInput::new(WIDTH)
            .at(Vec2::new(40.0, 100.0))
            .placeholder("What needs doing? Press Enter")
            .clear_on_submit(true)
            .style(TextInputStyle {
                background: CARD,
                ..TextInputStyle::default()
            })
            .on_submit(move |ui, text| {
                let text = text.trim();
                if text.is_empty() {
                    return;
                }
                add.todos.borrow_mut().push(Todo {
                    text: text.to_string(),
                    done: false,
                });
                render(ui, &add);
            })
            .build(ui, waker);

        let filter = cx.clone();
        let tabs = Tabs::new(WIDTH, 36.0)
            .at(Vec2::new(40.0, 156.0))
            .tab("All", |_| {})
            .tab("Active", |_| {})
            .tab("Done", |_| {})
            .on_change(move |ui, i| {
                filter.filter.set(i);
                render(ui, &filter);
            })
            .build(ui);

        ui.on_resize(move |ui, window| {
            let x = ((window.x() - WIDTH) / 2.0).max(0.0);
            for id in [title, counter, input.root, tabs.root, list_id] {
                center(ui, id, x);
            }
        });

        render(ui, &cx);
    });
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut app = App::new()
        .set_app_title("todos".to_string())
        .set_window_size(900.0, 700.0)
        .set_min_window_size(480.0, 360.0);

    let waker = app.waker();
    app.setup(|ui| build(ui, &waker));
    app.run()
}
