use crate::colors;
use std::{
    cell::{Cell, RefCell},
    rc::Rc,
    time::Duration,
};
use yoru::widgets::Widget;

use yoru_core::{
    EventId, FrameHandle, HookId, NodeId, TaskId, Ui,
    input::MouseKind,
    utils::{Direction, Font, Size, Vec2},
};

use crate::{GlassStyle, dropdown::below, popup};

const HEIGHT: f32 = 32.0;
const DELAY: Duration = Duration::from_millis(450);
/// Over the lists and the modal.
const LAYER: u16 = 110;

const GAP: f32 = 6.0;

struct State {
    text: RefCell<Rc<str>>,
    delay: Duration,
    side: Direction,
    style: Cell<Option<GlassStyle>>,
    waiting: Cell<Option<TaskId>>,
    shown: Cell<Option<(FrameHandle, HookId)>>,
    /// Hides it on a press or the wheel.
    listener: Cell<Option<EventId>>,
}

/// Where the tip goes: on the wanted side of the target, or on the opposite one when only that has
/// room, and inside the window.
pub(crate) fn place(side: Direction, target: Vec2, size: Vec2, tip: Vec2, window: Vec2) -> Vec2 {
    let before = target - tip - Vec2::splat(GAP);
    let after = target + size + Vec2::splat(GAP);
    let middle = target + (size - tip) / 2.0;
    let at = match side {
        Direction::Down => return below(target, size.y(), tip, window),
        Direction::Up => {
            let under = before.y() < 0.0 && after.y() + tip.y() <= window.y();
            Vec2::new(target.x(), if under { after.y() } else { before.y() })
        }
        Direction::Left => {
            let right = before.x() < 0.0 && after.x() + tip.x() <= window.x();
            Vec2::new(if right { after.x() } else { before.x() }, middle.y())
        }
        Direction::Right => {
            let left = after.x() + tip.x() > window.x() && before.x() >= 0.0;
            Vec2::new(if left { before.x() } else { after.x() }, middle.y())
        }
    };
    popup::inside(at, tip, window)
}

/// Changes an attached `GlassTooltip`.
#[derive(Clone)]
pub struct GlassTooltipHandle {
    target: NodeId,
    state: Rc<State>,
}

impl GlassTooltipHandle {
    pub(crate) fn target(&self) -> NodeId {
        self.target
    }

    /// Changes what it says.
    pub fn set_text(&self, ui: &mut Ui, text: impl Into<String>) {
        *self.state.text.borrow_mut() = text.into().into();
        if self.is_shown() {
            self.remove(ui);
            self.show(ui);
        }
    }

    /// Changes what it looks like.
    pub fn set_style(&self, ui: &mut Ui, style: GlassStyle) {
        self.state.style.set(Some(style));
        if self.is_shown() {
            self.remove(ui);
            self.show(ui);
        }
    }

    /// Whether it is on screen.
    pub fn is_shown(&self) -> bool {
        self.state.shown.get().is_some()
    }

    /// Takes it away, or stops it from showing, until the mouse comes over again.
    pub fn hide(&self, ui: &mut Ui) {
        if let Some(task) = self.state.waiting.take() {
            let _ = ui.cancel(task);
        }
        if let Some(listener) = self.state.listener.take() {
            let _ = ui.remove_event(listener);
        }
        self.remove(ui);
    }

    fn enter(&self, ui: &mut Ui) {
        self.hide(ui);
        let tooltip = self.clone();
        let task = ui.timeout(self.state.delay, move |ui| {
            tooltip.state.waiting.set(None);
            tooltip.show(ui);
        });
        self.state.waiting.set(Some(task));
        let tooltip = self.clone();
        let listener = ui.on_mouse_event(move |ui, event| {
            if matches!(event.kind, MouseKind::Press(_) | MouseKind::Wheel { .. }) {
                tooltip.hide(ui);
            }
        });
        self.state.listener.set(Some(listener));
    }

    fn remove(&self, ui: &mut Ui) {
        if let Some((tip, hook)) = self.state.shown.take() {
            let _ = tip.remove(ui);
            ui.remove_on_layout(hook);
        }
    }

    fn show(&self, ui: &mut Ui) {
        let Some(area) = ui.area(self.target) else {
            return;
        };
        let text = self.state.text.borrow().clone();
        let width = ui
            .text_width(&text, 14.0, Font::Default)
            .unwrap_or(text.chars().count() as f32 * 8.0)
            .ceil()
            + 30.0;
        let size = Vec2::new(width, HEIGHT);
        let at = place(self.state.side, area.pos, area.size, size, ui.window_size());
        let style = self.state.style.get().unwrap_or_else(|| GlassStyle {
            radius: 10,
            tint: colors::tint(Widget::Tooltip, 150),
            shadow_blur: 12.0,
            ..GlassStyle::of(Widget::Tooltip)
        });
        let mut frame = style.frame(Size::Px(width), Size::Px(HEIGHT)).at(at);
        frame.geometry.layer = LAYER;
        // the mouse goes on to what is under it
        frame.block_under = false;

        let root = &mut ui.at_root();
        let tip = root.frame(frame);
        tip.add(root, |ui| {
            let mut label = popup::label(Widget::Tooltip, text.to_string(), width - 14.0, HEIGHT);
            label.style.color = style.text_or(Widget::Tooltip);
            ui.text(label);
        });
        // a target that goes away or is hidden never says the mouse left
        let tooltip = self.clone();
        let hook = ui.add_on_layout(move |ui| {
            if !ui.is_shown(tooltip.target) {
                tooltip.hide(ui);
            }
        });
        self.state.shown.set(Some((tip, hook)));
    }
}

/// A line of help that shows when the mouse rests on an element.
///
/// ```
/// # use yoru_glass::{GlassButton, GlassTooltip};
/// # use yoru_core::utils::Direction;
/// # fn demo(ui: &mut yoru_core::Ui) {
/// let save = GlassButton::new("Save", 100.0, 40.0).build(ui);
/// GlassTooltip::new("Ctrl+S")
///     .side(Direction::Right)
///     .attach(ui, save.root);
/// # }
/// ```
pub struct GlassTooltip {
    text: String,
    delay: Duration,
    side: Direction,
    style: Option<GlassStyle>,
}

impl GlassTooltip {
    /// A tooltip that says `text`. It is shown below what it is on, after a short wait.
    pub fn new(text: impl Into<String>) -> Self {
        Self {
            text: text.into(),
            delay: DELAY,
            side: Direction::Down,
            style: None,
        }
    }

    style_builder!(
        /// The look of the tip.
    );

    /// How long the mouse has to rest first.
    pub fn delay(mut self, delay: Duration) -> Self {
        self.delay = delay;
        self
    }

    /// Where it shows, `Down` by default. It flips when there is no room there.
    pub fn side(mut self, side: Direction) -> Self {
        self.side = side;
        self
    }

    /// Puts it on a frame or a text, next to the hover handlers already there.
    pub fn attach(self, ui: &mut Ui, target: impl Into<NodeId>) -> GlassTooltipHandle {
        let target = target.into();
        let handle = GlassTooltipHandle {
            target,
            state: Rc::new(State {
                text: RefCell::new(self.text.into()),
                delay: self.delay,
                side: self.side,
                style: Cell::new(self.style),
                waiting: Cell::new(None),
                shown: Cell::new(None),
                listener: Cell::new(None),
            }),
        };
        let (enter, leave) = (handle.clone(), handle.clone());
        if let Some(mut frame) = ui.frame_mut(target) {
            frame.add_on_hover(move |ui, _| enter.enter(ui));
            frame.add_on_leave(move |ui, _| leave.hide(ui));
        } else if let Some(mut text) = ui.text_mut(target) {
            text.add_on_hover(move |ui, _| enter.enter(ui));
            text.add_on_leave(move |ui, _| leave.hide(ui));
        }
        handle
    }
}
