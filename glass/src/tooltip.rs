use crate::colors;
use std::{cell::Cell, rc::Rc, time::Duration};
use yoru::widgets::Widget;

use yoru_core::{
    HookId, NodeId, TaskId, Ui,
    utils::{Font, Size, Vec2},
};

use crate::{GlassStyle, popup};

const HEIGHT: f32 = 32.0;
const DELAY: Duration = Duration::from_millis(450);
/// Over the lists and the modal.
const LAYER: u16 = 110;

#[derive(Default)]
struct State {
    waiting: Cell<Option<TaskId>>,
    shown: Cell<Option<(NodeId, HookId)>>,
}

impl State {
    fn hide(&self, ui: &mut Ui) {
        if let Some(task) = self.waiting.take() {
            ui.cancel(task);
        }
        if let Some((tip, hook)) = self.shown.take() {
            ui.remove_element(tip);
            ui.remove_on_layout(hook);
        }
    }
}

fn show(ui: &mut Ui, target: NodeId, text: &str, state: &Rc<State>) {
    let Some(area) = ui.area(target) else {
        return;
    };
    let width = ui
        .text_width(text, 14.0, Font::Default)
        .unwrap_or(text.chars().count() as f32 * 8.0)
        .ceil()
        + 30.0;
    let size = Vec2::new(width, HEIGHT);
    let at = crate::dropdown::below(area.pos, area.size.y(), size, ui.window_size());
    let style = GlassStyle {
        radius: 10,
        tint: colors::tint(Widget::Tooltip, 150),
        shadow_blur: 12.0,
        ..GlassStyle::of(Widget::Tooltip)
    };
    let mut frame = style.frame(Size::Px(width), Size::Px(HEIGHT)).at(at);
    frame.geometry.layer = LAYER;
    // the mouse goes on to what is under it
    frame.block_under = false;

    let root = &mut ui.at_root();
    let tip = root.frame(frame);
    root.child_of(tip, |ui| {
        ui.text(popup::label(
            Widget::Tooltip,
            text.to_string(),
            width - 14.0,
            HEIGHT,
        ));
    });
    // a target that goes away or is hidden never says the mouse left
    let inner = state.clone();
    let hook = ui.add_on_layout(move |ui| {
        if !ui.is_shown(target) {
            inner.hide(ui);
        }
    });
    state.shown.set(Some((tip, hook)));
}

/// Adds a tooltip to a frame, such as the `root` of a widget here: it shows after the mouse has
/// been on it for a moment. It is added to the hover handlers already there.
///
/// ```
/// # use yoru_glass::{GlassButton, glass_tooltip};
/// # fn demo(ui: &mut yoru_core::Ui) {
/// let save = GlassButton::new("Save", 100.0, 40.0).build(ui);
/// glass_tooltip(ui, save.root, "Ctrl+S");
/// # }
/// ```
pub fn glass_tooltip(ui: &mut Ui, target: NodeId, text: impl Into<String>) {
    let text: Rc<str> = text.into().into();
    let state = Rc::new(State::default());
    let Some(mut frame) = ui.frame_mut(target) else {
        return;
    };
    let enter = state.clone();
    frame.add_on_hover(move |ui, _| {
        enter.hide(ui);
        let (state, text) = (enter.clone(), text.clone());
        let task = ui.timeout(DELAY, move |ui| {
            state.waiting.set(None);
            show(ui, target, &text, &state);
        });
        enter.waiting.set(Some(task));
    });
    frame.add_on_leave(move |ui, _| state.hide(ui));
}
