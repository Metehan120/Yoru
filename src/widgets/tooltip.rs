use std::{cell::RefCell, rc::Rc, time::Duration};

use crate::{
    Ui,
    input::MouseKind,
    raw_elements::{
        NodeId,
        frame::{Frame, Shadow},
        text,
    },
    ui::{EventId, TaskId},
    utils::{Color, Direction, Font, Size, TextAlign, Vec2},
    widgets::{chain, common::line_height},
};

/// Over dropdown lists too.
const LAYER: u16 = 512;

/// Colors and sizes of a `Tooltip`.
#[derive(Clone, Copy)]
pub struct TooltipStyle {
    pub background: Color,
    pub text: Color,
    pub border_color: Color,
    pub border_width: f32,
    pub radius: u32,
    pub font_size: f32,
    pub font: Font,
    pub padding: Vec2,
    pub max_width: f32,
    pub shadow: Option<Shadow>,
    /// Between the tooltip and what it is about.
    pub gap: f32,
}

impl Default for TooltipStyle {
    fn default() -> Self {
        Self {
            background: Color::hex(0x2E313B),
            text: Color::hex(0xFFFFFF),
            border_color: Color::hex(0x3A3D48),
            border_width: 1.0,
            radius: 6,
            font_size: 13.0,
            font: Font::Default,
            padding: Vec2::new(8.0, 4.0),
            max_width: 280.0,
            shadow: Some(Shadow {
                offset: Vec2::new(0.0, 4.0),
                blur: 10.0,
                color: Color::rgba(0, 0, 0, 120),
            }),
            gap: 6.0,
        }
    }
}

struct State {
    text: String,
    style: TooltipStyle,
    delay: Duration,
    side: Direction,
    /// Waiting for the delay to pass.
    waiting: Option<TaskId>,
    shown: Option<NodeId>,
    /// Hides it on a press or the wheel.
    listener: Option<EventId>,
}

/// Changes an attached `Tooltip`.
#[derive(Clone)]
pub struct TooltipHandle {
    target: NodeId,
    state: Rc<RefCell<State>>,
}

impl TooltipHandle {
    pub fn set_text(&self, ui: &mut Ui, text: impl Into<String>) {
        self.state.borrow_mut().text = text.into();
        if self.is_shown() {
            self.remove(ui);
            self.show(ui);
        }
    }

    pub fn is_shown(&self) -> bool {
        self.state.borrow().shown.is_some()
    }

    /// Takes it away, or stops it from showing, until the mouse comes over again.
    pub fn hide(&self, ui: &mut Ui) {
        let (waiting, listener) = {
            let mut state = self.state.borrow_mut();
            (state.waiting.take(), state.listener.take())
        };
        if let Some(task) = waiting {
            ui.cancel(task);
        }
        if let Some(event) = listener {
            ui.remove_event(event);
        }
        self.remove(ui);
    }

    pub(crate) fn enter(&self, ui: &mut Ui) {
        self.hide(ui);
        let delay = self.state.borrow().delay;
        let handle = self.clone();
        let waiting = ui.after(self.target, delay, move |ui, _| {
            handle.state.borrow_mut().waiting = None;
            handle.show(ui);
        });
        let handle = self.clone();
        let listener = ui.on_mouse_event(move |ui, event| {
            if matches!(event.kind, MouseKind::Press(_) | MouseKind::Wheel { .. }) {
                handle.hide(ui);
            }
        });
        let mut state = self.state.borrow_mut();
        (state.waiting, state.listener) = (Some(waiting), Some(listener));
    }

    fn remove(&self, ui: &mut Ui) {
        let shown = self.state.borrow_mut().shown.take();
        if let Some(id) = shown {
            ui.remove_element(id);
        }
    }

    fn show(&self, ui: &mut Ui) {
        let Some(node) = ui.tree.nodes.get(self.target) else {
            return;
        };
        let anchor = node.element.geometry().area();
        let (content, style, side) = {
            let state = self.state.borrow();
            (state.text.clone(), state.style, state.side)
        };

        let size = style.font_size;
        // without a GPU, as in tests, the size is a guess
        let measured = ui
            .text_width(&content, size, style.font)
            .unwrap_or(content.chars().count() as f32 * size * 0.55);
        let width = (measured.ceil() + 1.0).min(style.max_width);
        let height = ui
            .text_layout(&content, size, width, TextAlign::Left, style.font)
            .map_or(line_height(size), |layout| layout.height());
        let outer = Vec2::new(width, height) + style.padding * 2.0;
        let at = place(
            side,
            anchor.pos,
            anchor.size,
            outer,
            ui.window_size(),
            style.gap,
        );

        let mut panel = Frame::new(Size::Px(outer.x()), Size::Px(outer.y()), style.background)
            .at(at)
            .radius(style.radius)
            .border(style.border_width, style.border_color);
        panel.style.shadow = style.shadow;
        panel.geometry.layer = LAYER;
        let label =
            text::RawText::new(content, Size::Px(width), Size::Px(height), size, style.text)
                .font(style.font)
                .at(style.padding);

        // a root of its own, so no parent clips it
        let ui = &mut Ui {
            tree: ui.tree.reborrow(),
            parent: None,
        };
        let panel = ui.frame(panel);
        ui.child_of(panel, |ui| {
            ui.text(label);
        });
        // a removed target never gets a leave
        let handle = self.clone();
        ui.on_update(panel, move |ui, _| {
            if ui.position_of(handle.target).is_none() {
                handle.hide(ui);
            }
        });
        self.state.borrow_mut().shown = Some(panel);
    }
}

/// Centered on the wanted side of the target, or on the opposite one when only that has room, and
/// inside the window.
pub(crate) fn place(
    side: Direction,
    target: Vec2,
    size: Vec2,
    tip: Vec2,
    window: Vec2,
    gap: f32,
) -> Vec2 {
    let before = target - tip - Vec2::splat(gap);
    let after = target + size + Vec2::splat(gap);
    let center = target + (size - tip) / 2.0;
    let fits_before = |at: f32| at >= 0.0;
    let fits_after = |at: f32, tip: f32, window: f32| at + tip <= window;
    // the one asked for, unless it does not fit and the other does
    let pick = |wants_before: bool, before: f32, after: f32, tip: f32, window: f32| {
        let (low, high) = (fits_before(before), fits_after(after, tip, window));
        if (wants_before && (low || !high)) || (!wants_before && !high && low) {
            before
        } else {
            after
        }
    };
    let at = match side {
        Direction::Up | Direction::Down => Vec2::new(
            center.x(),
            pick(
                side == Direction::Up,
                before.y(),
                after.y(),
                tip.y(),
                window.y(),
            ),
        ),
        Direction::Left | Direction::Right => Vec2::new(
            pick(
                side == Direction::Left,
                before.x(),
                after.x(),
                tip.x(),
                window.x(),
            ),
            center.y(),
        ),
    };
    at.min(window - tip).max(Vec2::ZERO)
}

/// A line of help that shows when the mouse rests on an element.
///
/// ```
/// # use yoru::{widgets::{Button, Tooltip}, utils::Direction};
/// # fn demo(ui: &mut yoru::Ui) {
/// let save = Button::new("Save", 120.0, 36.0).build(ui);
/// Tooltip::new("Writes the file to disk")
///     .side(Direction::Right)
///     .attach(ui, save);
/// # }
/// ```
pub struct Tooltip {
    text: String,
    delay: Duration,
    side: Direction,
    style: TooltipStyle,
}

impl Tooltip {
    pub fn new(text: impl Into<String>) -> Self {
        Self {
            text: text.into(),
            delay: Duration::from_millis(500),
            side: Direction::Up,
            style: TooltipStyle::default(),
        }
    }

    /// How long the mouse has to rest first, half a second by default.
    pub fn delay(mut self, delay: Duration) -> Self {
        self.delay = delay;
        self
    }

    /// Where it shows, `Up` by default. It flips when there is no room there.
    pub fn side(mut self, side: Direction) -> Self {
        self.side = side;
        self
    }

    pub fn style(mut self, style: TooltipStyle) -> Self {
        self.style = style;
        self
    }

    /// Puts it on a frame or a text, next to the hover handlers already there. Setting
    /// `set_on_hover` or `set_on_leave` afterwards replaces it.
    pub fn attach(self, ui: &mut Ui, target: impl Into<NodeId>) -> TooltipHandle {
        let target = target.into();
        let handle = TooltipHandle {
            target,
            state: Rc::new(RefCell::new(State {
                text: self.text,
                style: self.style,
                delay: self.delay,
                side: self.side,
                waiting: None,
                shown: None,
                listener: None,
            })),
        };
        let (enter, leave) = (handle.clone(), handle.clone());
        if let Some(mut frame) = ui.frame_mut(target) {
            let handlers = frame.handlers_mut();
            chain(&mut handlers.hover, move |ui, _| enter.enter(ui));
            chain(&mut handlers.leave, move |ui, _| leave.hide(ui));
        } else if let Some(mut text) = ui.text_mut(target) {
            let handlers = text.handlers_mut();
            chain(&mut handlers.hover, move |ui, _| enter.enter(ui));
            chain(&mut handlers.leave, move |ui, _| leave.hide(ui));
        }
        handle
    }
}
