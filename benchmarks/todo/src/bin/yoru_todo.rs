use std::{
    cell::{Cell, RefCell},
    rc::Rc,
    sync::Arc,
};

use todo_bench::{Meter, Todo, Work, options, seed};
use yoru::{
    App, NodeId, Ui,
    layout::StackLayout,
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

struct State {
    todos: RefCell<Vec<Todo>>,
    filter: Cell<usize>,
    view: RefCell<Vec<usize>>,
    list: RefCell<Option<VirtualHandle>>,
    column: Cell<Option<NodeId>>,
    counter: NodeId,
}

type Cx = Rc<State>;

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
    if let Some(mut l) = ui.text_mut(cx.counter) {
        l.text = Arc::new(format!("{left} of {} left", todos.len()));
    }

    let filter = cx.filter.get();
    if let Some(column) = cx.column.get() {
        ui.clear_children(column);
        ui.child_of(column, |ui| {
            for (i, todo) in todos.iter().enumerate() {
                if shown(filter, todo) {
                    row(ui, cx, i, todo);
                }
            }
        });
        return;
    }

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
        .id
}

fn center(ui: &mut Ui, id: NodeId, x: f32) {
    if let Some(mut f) = ui.frame_mut(id) {
        f.geometry.offset = Vec2::new(x, f.geometry.offset.y());
    } else if let Some(mut l) = ui.text_mut(id) {
        l.geometry.offset = Vec2::new(x, l.geometry.offset.y());
    }
}

fn plain_list(ui: &mut Ui, cx: &Cx) -> NodeId {
    Panel::new(Size::Px(WIDTH), Size::Px(LIST_H), CLEAR)
        .scrollable(true)
        .at(Vec2::new(40.0, 210.0))
        .build(ui, |ui| {
            let column = ui.stack(
                StackLayout::vertical(Size::Px(WIDTH), Size::Auto).gap(GAP),
                |_| {},
            );
            cx.column.set(Some(column.id));
        })
        .id
}

fn virtual_list(ui: &mut Ui, cx: &Cx) -> NodeId {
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
    let id = list.list.id;
    *cx.list.borrow_mut() = Some(list);
    id
}

fn build(ui: &mut Ui, count: usize, plain: bool) -> (Cx, NodeId) {
    let mut built = None;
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
            todos: RefCell::new(seed(count)),
            filter: Cell::new(0),
            view: RefCell::new(Vec::new()),
            list: RefCell::new(None),
            column: Cell::new(None),
            counter: counter.id,
        });

        let list_id = if plain {
            plain_list(ui, &cx)
        } else {
            virtual_list(ui, &cx)
        };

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
            .build(ui);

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
            for id in [title.id, counter.id, input.root.id, tabs.root.id, list_id] {
                center(ui, id, x);
            }
            if plain && let Some(mut f) = ui.frame_mut(list_id) {
                f.geometry.height = Size::Px((window.y() - 210.0 - 24.0).max(120.0));
            }
        });

        render(ui, &cx);
        built = Some((cx.clone(), list_id));
    });
    built.expect("the panel runs its closure")
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let options = options();
    let name = format!(
        "yoru {} {} {}",
        if options.plain { "plain" } else { "virtual" },
        options.count,
        if options.work == Work::Scroll {
            "scroll"
        } else {
            "toggle"
        },
    );
    let mut meter = Meter::new(name);
    let mut app = App::new()
        .set_app_title("todos".to_string())
        .set_window_size(900.0, 700.0)
        .set_min_window_size(480.0, 360.0);
    let waker = app.waker();

    app.setup(|ui| {
        let (cx, list) = build(ui, options.count, options.plain);
        let mut tick = 0;
        ui.add_on_draw(move |ui| {
            match options.work {
                Work::Scroll => {
                    if let Some(mut f) = ui.frame_mut(list) {
                        f.geometry.scroll = Vec2::new(0.0, meter.scroll());
                    }
                }
                Work::Toggle => {
                    tick += 1;
                    {
                        let mut todos = cx.todos.borrow_mut();
                        let i = tick % todos.len().min(4);
                        todos[i].done = !todos[i].done;
                    }
                    render(ui, &cx);
                }
            }
            if meter.frame() {
                ui.close();
            } else {
                waker.request_redraw();
            }
        });
    });
    app.run()
}
