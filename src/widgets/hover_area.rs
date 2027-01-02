use crate::widgets::theme::{Widget, WidgetColor};
use crate::{
    FrameHandle, Ui,
    input::{KeyEvent, MouseEvent},
    raw_elements::{KeyHandler, MouseHandler},
    raw_elements::{NodeId, Pointer, frame::Frame},
    utils::{Backdrop, Color, Cursor, Size, Vec2},
    widgets::common::glass,
};
use std::{cell::Cell, rc::Rc};

/// Colors of a `HoverArea` and of the marker that follows the mouse over it.
#[derive(Clone, Copy)]
pub struct HoverAreaStyle {
    pub background: Color,
    pub highlight: Color,
    pub marker: Color,
    pub marker_size: f32,
    pub marker_layer: u16,
    pub show_marker: bool,
    pub border_color: Color,
    pub border_width: f32,
    pub radius: u32,
}

impl Default for HoverAreaStyle {
    fn default() -> Self {
        Self {
            background: Color::TRANSPARENT,
            highlight: WidgetColor::Highlight.of(Widget::HoverArea, Color::rgba(255, 255, 255, 18)),
            marker: Widget::HoverArea.accent(),
            marker_size: 14.0,
            marker_layer: 8,
            show_marker: true,
            border_color: Color::TRANSPARENT,
            border_width: 0.0,
            radius: 0,
        }
    }
}

/// What the handlers and the handle have in common.
struct Look {
    style: Cell<HoverAreaStyle>,
    hovered: Cell<bool>,
    /// Made when a style first asks for it.
    marker: Cell<Option<FrameHandle>>,
}

impl Look {
    fn marker(&self, ui: &mut Ui, area: FrameHandle) {
        let style = self.style.get();
        if self.marker.get().is_none() && style.show_marker {
            area.add(ui, |ui| {
                let frame = Frame::new(Size::Px(0.0), Size::Px(0.0), style.marker)
                    .circle()
                    .visible(false);
                self.marker.set(Some(ui.frame(frame)));
            });
        }
        if let Some(mut frame) = self.marker.get().and_then(|marker| marker.get_mut(ui)) {
            frame.geometry.set_px(style.marker_size, style.marker_size);
            frame.geometry.layer = style.marker_layer;
            frame.style.color = style.marker;
            frame.visible = style.show_marker && self.hovered.get();
        }
    }
}

/// Changes a built `HoverArea`.
#[derive(Clone)]
pub struct HoverAreaHandle {
    pub root: FrameHandle,
    look: Rc<Look>,
}

handle_methods!(HoverAreaHandle);

impl HoverAreaHandle {
    pub fn set_style(&self, ui: &mut Ui, style: HoverAreaStyle) {
        self.look.style.set(style);
        if let Some(mut frame) = self.root.get_mut(ui) {
            frame.style.color = if self.look.hovered.get() {
                style.highlight
            } else {
                style.background
            };
            frame.style.radius = yoru_core::utils::Corners::all(style.radius as f32);
            frame.style.border = style.border_width;
            frame.style.border_color = style.border_color;
        }
        self.look.marker(ui, self.root);
    }
}

/// A box with children that highlights under the mouse and reports it entering, moving and leaving.
///
/// ```
/// # use yoru::{widgets::{HoverArea, Text}, utils::Size};
/// # fn demo(ui: &mut yoru::Ui) {
/// HoverArea::new(Size::Px(200.0), Size::Px(80.0))
///     .on_enter(|_| println!("in"))
///     .on_leave(|_| println!("out"))
///     .build(ui, |ui| {
///         Text::new("Hover me").build(ui);
///     });
/// # }
/// ```
pub struct HoverArea {
    cursor: Option<Cursor>,
    width: Size,
    height: Size,
    at: Vec2,
    visible: bool,
    round_clip: bool,
    on_mouse: Option<MouseHandler>,
    focus_on_click: bool,
    stay_focused_on_escape: bool,
    on_key: Option<KeyHandler>,
    style: HoverAreaStyle,
    backdrop: Option<Backdrop>,
    on_enter: Option<Box<dyn FnMut(&mut Ui)>>,
    on_leave: Option<Box<dyn FnMut(&mut Ui)>>,
    on_move: Option<Box<dyn FnMut(&mut Ui, &Pointer)>>,
}

impl HoverArea {
    pub fn new(width: Size, height: Size) -> Self {
        Self {
            width,
            height,
            at: Vec2::ZERO,
            cursor: None,
            visible: true,
            round_clip: false,
            on_mouse: None,
            focus_on_click: false,
            stay_focused_on_escape: false,
            on_key: None,
            style: HoverAreaStyle::default(),
            backdrop: None,
            on_enter: None,
            on_leave: None,
            on_move: None,
        }
    }

    pub fn at(mut self, offset: impl Into<Vec2>) -> Self {
        self.at = offset.into();
        self
    }

    pub fn change_cursor(mut self, cursor: Cursor) -> Self {
        self.cursor = Some(cursor);
        self
    }

    pub fn visible(mut self, visible: bool) -> Self {
        self.visible = visible;
        self
    }

    /// Cuts what is in it at the round corners of its style's `radius`, see `Frame::round_clip`.
    pub fn round_clip(mut self, round: bool) -> Self {
        self.round_clip = round;
        self
    }

    /// Whether a click gives it the focus, which key events go to.
    pub fn focus_on_click(mut self, focus: bool) -> Self {
        self.focus_on_click = focus;
        self
    }

    pub fn stay_focused_on_escape(mut self, stay: bool) -> Self {
        self.stay_focused_on_escape = stay;
        self
    }

    /// Key events while it has the focus.
    ///
    /// ```
    /// # use yoru::{widgets::HoverArea, utils::Size};
    /// # fn demo(ui: &mut yoru::Ui) {
    /// HoverArea::new(Size::Px(200.0), Size::Px(80.0))
    ///     .focus_on_click(true)
    ///     .on_key(|_, _, event| println!("{:?}", event.logical_key))
    ///     .build(ui, |_| {});
    /// # }
    /// ```
    pub fn on_key<F>(mut self, f: F) -> Self
    where
        F: FnMut(&mut Ui, NodeId, &KeyEvent) + 'static,
    {
        self.on_key = Some(Box::new(f));
        self
    }

    /// ```
    /// # use yoru::{widgets::HoverArea, utils::Size};
    /// # fn demo(ui: &mut yoru::Ui) {
    /// HoverArea::new(Size::Px(200.0), Size::Px(80.0))
    ///     .on_mouse(|_, _, event| println!("{:?}", event.kind))
    ///     .build(ui, |_| {});
    /// # }
    /// ```
    pub fn on_mouse<F>(mut self, f: F) -> Self
    where
        F: FnMut(&mut Ui, NodeId, &MouseEvent) + 'static,
    {
        self.on_mouse = Some(Box::new(f));
        self
    }

    backdrop_builder!("the area", backdrop);

    pub fn style(mut self, style: HoverAreaStyle) -> Self {
        self.style = style;
        self
    }

    /// ```
    /// # use yoru::{widgets::HoverArea, utils::Size};
    /// # fn demo(ui: &mut yoru::Ui) {
    /// HoverArea::new(Size::Px(200.0), Size::Px(80.0))
    ///     .on_enter(|_| println!("in"))
    ///     .build(ui, |_| {});
    /// # }
    /// ```
    pub fn on_enter<F: FnMut(&mut Ui) + 'static>(mut self, f: F) -> Self {
        self.on_enter = Some(Box::new(f));
        self
    }

    /// ```
    /// # use yoru::{widgets::HoverArea, utils::Size};
    /// # fn demo(ui: &mut yoru::Ui) {
    /// HoverArea::new(Size::Px(200.0), Size::Px(80.0))
    ///     .on_leave(|_| println!("out"))
    ///     .build(ui, |_| {});
    /// # }
    /// ```
    pub fn on_leave<F: FnMut(&mut Ui) + 'static>(mut self, f: F) -> Self {
        self.on_leave = Some(Box::new(f));
        self
    }

    /// ```
    /// # use yoru::{widgets::HoverArea, utils::Size};
    /// # fn demo(ui: &mut yoru::Ui) {
    /// HoverArea::new(Size::Px(200.0), Size::Px(80.0))
    ///     .on_move(|_, pointer| println!("{:?}", pointer.normalized().get()))
    ///     .build(ui, |_| {});
    /// # }
    /// ```
    pub fn on_move<F: FnMut(&mut Ui, &Pointer) + 'static>(mut self, f: F) -> Self {
        self.on_move = Some(Box::new(f));
        self
    }

    pub fn build(self, ui: &mut Ui, children: impl FnOnce(&mut Ui)) -> HoverAreaHandle {
        let HoverArea {
            width,
            height,
            at,
            visible,
            round_clip,
            style,
            backdrop,
            mut on_enter,
            mut on_leave,
            mut on_move,
            cursor,
            on_mouse,
            focus_on_click,
            stay_focused_on_escape,
            on_key,
        } = self;

        let frame = Frame::new(width, height, style.background)
            .radius(style.radius)
            .border(style.border_width, style.border_color)
            .clip(true)
            .round_clip(round_clip)
            .visible(visible)
            .at(at);
        let area = ui.frame(glass(frame, backdrop));
        if let Some(cursor) = cursor {
            let _ = area.set_cursor(ui, cursor);
        }
        if let Some(mut frame) = area.get_mut(ui) {
            if on_mouse.is_some() {
                frame.handlers.get_or_insert_default().input.mouse = on_mouse;
            }
            frame.focus_on_click = focus_on_click;
            frame.escape = !stay_focused_on_escape;
            if on_key.is_some() {
                frame.handlers.get_or_insert_default().input.key = on_key;
            }
        }
        area.add(ui, children);

        let look = Rc::new(Look {
            style: Cell::new(style),
            hovered: Cell::new(false),
            marker: Cell::new(None),
        });
        look.marker(ui, area);
        let handle = HoverAreaHandle {
            root: area,
            look: look.clone(),
        };

        let Some(mut frame) = area.get_mut(ui) else {
            return handle;
        };

        let own = look.clone();
        frame.set_on_hover(move |ui, (mut s, _)| {
            own.hovered.set(true);
            let style = own.style.get();
            s.color = style.highlight;
            if let Some(mut m) = own.marker.get().and_then(|m| m.get_mut(ui)) {
                m.visible = style.show_marker;
            }
            if let Some(f) = on_enter.as_mut() {
                f(ui);
            }
        });
        let own = look.clone();
        frame.set_on_leave(move |ui, (mut s, _)| {
            own.hovered.set(false);
            s.color = own.style.get().background;
            if let Some(mut m) = own.marker.get().and_then(|m| m.get_mut(ui)) {
                m.visible = false;
            }
            if let Some(f) = on_leave.as_mut() {
                f(ui);
            }
        });
        frame.set_on_move(move |ui, _, pointer| {
            let half = look.style.get().marker_size / 2.0;
            if let Some(mut m) = look.marker.get().and_then(|m| m.get_mut(ui)) {
                m.geometry.offset = Vec2::new(pointer.local.x() - half, pointer.local.y() - half);
            }
            if let Some(f) = on_move.as_mut() {
                f(ui, pointer);
            }
        });

        handle
    }
}
