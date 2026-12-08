//! The todo screen of `iced_todo.rs`, written in Slint. `virtual` is a `ListView`, which creates
//! only the visible rows, `plain` creates all of them. The filter tabs are drawn but do nothing.

use std::{cell::RefCell, rc::Rc, time::Duration};

use slint::{ComponentHandle, Model, RenderingState, VecModel};
use todo_bench::{Meter, Options, Work, options, seed};

slint::slint! {
    #[edition = "1.19"]
    import { Button, CheckBox, LineEdit, ListView, Palette, ScrollView } from "std-widgets.slint";

    export struct Item { text: string, done: bool }

    component Row inherits Rectangle {
        in property <Item> item;
        callback toggled(bool);
        callback delete();
        width: 560px;
        height: 52px;
        background: #181a20;
        border-radius: 10px;
        CheckBox {
            x: 16px;
            y: (parent.height - self.height) / 2;
            checked: root.item.done;
            toggled => { root.toggled(self.checked); }
        }
        Text {
            x: 52px;
            y: (parent.height - self.height) / 2;
            text: root.item.text;
            color: root.item.done ? #9a9daa : #ffffff;
        }
        Button {
            x: parent.width - 48px;
            y: 10px;
            width: 32px;
            height: 32px;
            text: "×";
            clicked => { root.delete(); }
        }
    }

    export component TodoWindow inherits Window {
        title: "todos";
        preferred-width: 900px;
        preferred-height: 700px;
        background: #0f1014;
        in property <[Item]> todos;
        in property <bool> plain;
        in property <string> counter;
        in property <length> scroll;
        callback toggled(int, bool);
        callback delete(int);
        callback submit(string);
        property <length> page: max(0px, (self.width - 560px) / 2);

        init => { Palette.color-scheme = ColorScheme.dark; }

        Text { x: root.page; y: 24px; text: "Todos"; font-size: 28px; color: #ffffff; }
        Text { x: root.page; y: 68px; text: root.counter; color: #9a9daa; }
        LineEdit {
            x: root.page;
            y: 100px;
            width: 560px;
            placeholder-text: "What needs doing? Press Enter";
            accepted(text) => { root.submit(text); self.text = ""; }
        }
        for name[i] in ["All", "Active", "Done"]: Button {
            x: root.page + i * 188px;
            y: 156px;
            width: 184px;
            height: 36px;
            text: name;
            primary: i == 0;
        }

        if !root.plain: ListView {
            x: root.page;
            y: 210px;
            width: 560px;
            height: root.height - 234px;
            property <length> target: root.scroll;
            changed target => { self.content-y = -self.target; }
            for item[i] in root.todos: Rectangle {
                height: 60px;
                Row {
                    y: 0;
                    item: item;
                    toggled(on) => { root.toggled(i, on); }
                    delete => { root.delete(i); }
                }
            }
        }
        if root.plain: ScrollView {
            x: root.page;
            y: 210px;
            width: 560px;
            height: root.height - 234px;
            property <length> target: root.scroll;
            changed target => { self.content-y = -self.target; }
            VerticalLayout {
                alignment: start;
                spacing: 8px;
                for item[i] in root.todos: Row {
                    item: item;
                    toggled(on) => { root.toggled(i, on); }
                    delete => { root.delete(i); }
                }
            }
        }
    }
}

struct State {
    window: slint::Weak<TodoWindow>,
    todos: Rc<VecModel<Item>>,
    work: Work,
    tick: usize,
    meter: Meter,
}

fn count(window: &TodoWindow, todos: &VecModel<Item>) {
    let left = todos.iter().filter(|t| !t.done).count();
    window.set_counter(format!("{left} of {} left", todos.row_count()).into());
}

fn toggle(window: &TodoWindow, todos: &VecModel<Item>, i: usize, done: bool) {
    if let Some(mut item) = todos.row_data(i) {
        item.done = done;
        todos.set_row_data(i, item);
        count(window, todos);
    }
}

impl State {
    fn step(&mut self) {
        let Some(window) = self.window.upgrade() else {
            return;
        };
        if self.meter.frame() {
            let _ = slint::quit_event_loop();
            return;
        }
        match self.work {
            Work::Scroll => window.set_scroll(self.meter.scroll()),
            Work::Toggle => {
                self.tick += 1;
                let i = self.tick % self.todos.row_count().min(4);
                if let Some(item) = self.todos.row_data(i) {
                    toggle(&window, &self.todos, i, !item.done);
                }
            }
        }
        window.window().request_redraw();
    }
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let Options {
        count: total,
        work,
        plain,
    } = options();
    let name = format!(
        "slint {} {total} {}",
        if plain { "plain" } else { "virtual" },
        if work == Work::Scroll {
            "scroll"
        } else {
            "toggle"
        },
    );
    // started here, like the others, so the first frame times compare
    let meter = Meter::new(name);

    let window = TodoWindow::new()?;
    let items = seed(total).into_iter().map(|todo| Item {
        text: todo.text.into(),
        done: todo.done,
    });
    let todos = Rc::new(VecModel::from(items.collect::<Vec<_>>()));
    window.set_plain(plain);
    window.set_todos(todos.clone().into());
    count(&window, &todos);

    let (weak, model) = (window.as_weak(), todos.clone());
    window.on_toggled(move |i, on| {
        if let Some(window) = weak.upgrade() {
            toggle(&window, &model, i as usize, on);
        }
    });
    let (weak, model) = (window.as_weak(), todos.clone());
    window.on_delete(move |i| {
        if let Some(window) = weak.upgrade() {
            model.remove(i as usize);
            count(&window, &model);
        }
    });
    let (weak, model) = (window.as_weak(), todos.clone());
    window.on_submit(move |text| {
        if let Some(window) = weak.upgrade()
            && !text.trim().is_empty()
        {
            model.push(Item {
                text: text.trim().into(),
                done: false,
            });
            count(&window, &model);
        }
    });

    let state = Rc::new(RefCell::new(State {
        window: window.as_weak(),
        todos,
        work,
        tick: 0,
        meter,
    }));
    window
        .window()
        .set_rendering_notifier(move |phase, _| {
            // nothing may change while rendering, so the work for the next frame waits for it
            if matches!(phase, RenderingState::AfterRendering) {
                let state = state.clone();
                slint::Timer::single_shot(Duration::ZERO, move || state.borrow_mut().step());
            }
        })
        .map_err(|error| format!("no rendering notifier: {error:?}"))?;

    window.run()?;
    Ok(())
}
