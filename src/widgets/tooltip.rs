use crate::widgets::motion::Motion;
use std::{cell::RefCell, rc::Rc, time::Duration};

use crate::widgets::theme::{Widget, WidgetColor};
use crate::{
    EventId, FrameHandle, TaskId, Ui,
    input::MouseKind,
    raw_elements::{
        NodeId,
        frame::{Frame, Shadow},
        text,
    },
    utils::{Backdrop, Color, Direction, Font, Size, Vec2},
    widgets::common::{glass, text_box},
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
            background: WidgetColor::Card.of(Widget::Tooltip, Color::hex(0x2E313B)),
            text: Widget::Tooltip.text(),
            border_color: WidgetColor::Border.of(Widget::Tooltip, Color::hex(0x3A3D48)),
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
    motion: Motion,
    text: String,
    style: TooltipStyle,
    backdrop: Option<Backdrop>,
    delay: Duration,
    side: Direction,
    /// Waiting for the delay to pass.
    waiting: Option<TaskId>,
    shown: Option<FrameHandle>,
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
    pub(crate) fn target(&self) -> NodeId {
        self.target
    }

    pub fn set_style(&self, ui: &mut Ui, style: TooltipStyle) {
        self.state.borrow_mut().style = style;
        if self.is_shown() {
            self.remove(ui);
            self.show(ui);
        }
    }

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
            let _ = ui.cancel(task);
        }
        if let Some(event) = listener {
            let _ = ui.remove_event(event);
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
            let _ = id.remove(ui);
        }
    }

    fn show(&self, ui: &mut Ui) {
        let Some(anchor) = ui.area(self.target) else {
            return;
        };
        let (content, style, side, backdrop) = {
            let state = self.state.borrow();
            (state.text.clone(), state.style, state.side, state.backdrop)
        };

        let size = style.font_size;
        let text = text_box(ui, &content, size, style.font, style.max_width);
        let outer = text + style.padding * 2.0;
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
        panel = glass(panel, backdrop);
        panel.style.shadow = style.shadow;
        panel.geometry.layer = LAYER;
        let label = text::RawText::new(
            content,
            Size::Px(text.x()),
            Size::Px(text.y()),
            size,
            style.text,
        )
        .font(style.font)
        .at(style.padding);

        // a root of its own, so no parent clips it
        let ui = &mut ui.at_root();
        let panel = ui.frame(panel);
        let motion = self.state.borrow().motion;
        motion.slide(ui, panel, at, Vec2::new(0.0, 4.0));
        panel.add(ui, |ui| {
            ui.text(label);
        });
        // a removed target never gets a leave
        let handle = self.clone();
        panel.on_update(ui, move |ui, _| {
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
    motion: Motion,
    text: String,
    delay: Duration,
    side: Direction,
    style: TooltipStyle,
    backdrop: Option<Backdrop>,
}

impl Tooltip {
    pub fn new(text: impl Into<String>) -> Self {
        Self {
            text: text.into(),
            delay: Duration::from_millis(500),
            side: Direction::Up,
            motion: Motion::default(),
            style: TooltipStyle::default(),
            backdrop: None,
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

    animated_builder!(motion);

    backdrop_builder!("the tooltip", backdrop);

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
                backdrop: self.backdrop,
                delay: self.delay,
                side: self.side,
                waiting: None,
                shown: None,
                listener: None,
                motion: self.motion,
            })),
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
