use crate::widgets::motion::Motion;
use std::{cell::RefCell, rc::Rc};

use crate::widgets::theme::{Widget, WidgetColor};
use crate::{
    FrameHandle, TextHandle, Ui,
    layout::{Align, Justify, StackLayout},
    raw_elements::{frame::Frame, text},
    utils::{Color, Cursor, Size, Vec2},
    widgets::common::{LINE_HEIGHT, line_height},
};

const BUTTON: f32 = 30.0;
const ICON: f32 = 10.0;

/// Colors and sizes of a `TitleBar`.
#[derive(Clone, Copy)]
pub struct TitleBarStyle {
    pub background: Color,
    /// The title and what is drawn on the buttons.
    pub text: Color,
    /// Behind a button under the mouse.
    pub hover: Color,
    /// The same for the close button.
    pub close_hover: Color,
    pub height: f32,
    pub font_size: f32,
}

impl Default for TitleBarStyle {
    fn default() -> Self {
        Self {
            background: WidgetColor::Surface.of(Widget::Text, Color::hex(0x22242C)),
            text: Widget::Text.text(),
            hover: WidgetColor::Track.of(Widget::Text, Color::hex(0x343744)),
            close_hover: Color::hex(0xE0484D),
            height: 40.0,
            font_size: 15.0,
        }
    }
}

/// Changes a built `TitleBar`.
#[derive(Clone, Copy)]
pub struct TitleBarHandle {
    motion: Motion,
    pub root: FrameHandle,
    label: TextHandle,
    /// Minimize, maximize and close.
    buttons: [Option<FrameHandle>; 3],
}

impl TitleBarHandle {
    /// The text in the bar. `Ui::set_title` names the window for the desktop.
    pub fn set_text(&self, ui: &mut Ui, title: &str) {
        if let Some(mut element) = self.label.get_mut(ui) {
            element.text = title.to_string().into();
        }
    }

    /// The buttons from the left, those that are there.
    pub fn buttons(&self) -> impl Iterator<Item = FrameHandle> {
        self.buttons.into_iter().flatten()
    }

    pub fn set_style(&self, ui: &mut Ui, style: TitleBarStyle) {
        let line = line_height(style.font_size);
        if let Some(mut frame) = self.root.get_mut(ui) {
            frame.geometry.height = Size::Px(style.height);
            frame.style.color = style.background;
        }
        if let Some(mut label) = self.label.get_mut(ui) {
            label.style.color = style.text;
            label.style.font_size = style.font_size;
            label.geometry.height = Size::Px(line);
            label.geometry.offset = Vec2::new(14.0, (style.height - line) / 2.0);
        }
        for (i, button) in self.buttons.into_iter().enumerate() {
            let Some(button) = button else {
                continue;
            };
            let hover = if i == 2 {
                style.close_hover
            } else {
                style.hover
            };
            if let Some(mut frame) = button.get_mut(ui) {
                self.motion
                    .hover(&mut frame, button, Color::TRANSPARENT, hover);
            }
            for icon in button.children(ui).to_vec() {
                if let Some(mut icon) = ui.frame_mut(icon) {
                    // the square of maximize is only its border
                    if icon.style.border > 0.0 {
                        icon.style.border_color = style.text;
                    } else {
                        icon.style.color = style.text;
                    }
                }
            }
        }
    }
}

/// A title bar for a window without `decorations`: the title, and buttons to minimize, maximize
/// and close. Dragging it moves the window, and a double click maximizes it. It is as wide as what
/// it is in.
///
/// It does not resize the window from its edges.
///
/// ```
/// # use yoru::widgets::TitleBar;
/// # fn demo(ui: &mut yoru::Ui) {
/// TitleBar::new("Player").build(ui);
/// # }
/// ```
pub struct TitleBar {
    motion: Motion,
    title: String,
    minimize: bool,
    maximize: bool,
    style: TitleBarStyle,
    on_close: Option<Box<dyn FnMut(&mut Ui)>>,
}

impl TitleBar {
    pub fn new(title: impl Into<String>) -> Self {
        Self {
            title: title.into(),
            motion: Motion::default(),
            minimize: true,
            maximize: true,
            style: TitleBarStyle::default(),
            on_close: None,
        }
    }

    animated_builder!(motion);

    pub fn style(mut self, style: TitleBarStyle) -> Self {
        self.style = style;
        self
    }

    /// Whether there is a button to minimize with.
    pub fn minimize(mut self, button: bool) -> Self {
        self.minimize = button;
        self
    }

    /// Whether it can be maximized, with a button or a double click.
    pub fn maximize(mut self, button: bool) -> Self {
        self.maximize = button;
        self
    }

    /// What the close button does, in place of closing the window.
    pub fn on_close(mut self, f: impl FnMut(&mut Ui) + 'static) -> Self {
        self.on_close = Some(Box::new(f));
        self
    }

    pub fn build(self, ui: &mut Ui) -> TitleBarHandle {
        let (style, motion) = (self.style, self.motion);
        let root = ui.frame(Frame::new(
            Size::Fill,
            Size::Px(style.height),
            style.background,
        ));

        let maximize = self.maximize;
        let (mut label, mut buttons) = (None, [None; 3]);
        root.add(ui, |ui| {
            let mut title = text::RawText::new(
                self.title,
                Size::Fill,
                Size::Px(line_height(style.font_size)),
                style.font_size,
                style.text,
            );
            title.style.line_height = LINE_HEIGHT;
            label = Some(ui.text(title));

            let mut row = StackLayout::horizontal(Size::Fill, Size::Fill)
                .gap(4.0)
                .padding(5.0);
            row.align = Align::Center;
            row.justify = Justify::End;
            ui.stack(row, |ui| {
                if self.minimize {
                    let minimize = button(ui);
                    icon(ui, minimize, Vec2::new(ICON, 1.5), 0.0, 0.0, style.text);
                    on_click(ui, minimize, |ui| ui.set_minimized(true));
                    buttons[0] = Some(minimize);
                }
                if maximize {
                    let max = button(ui);
                    icon(ui, max, Vec2::splat(ICON), 0.0, 1.5, style.text);
                    on_click(ui, max, |ui| {
                        let maximized = ui.is_maximized();
                        ui.set_maximized(!maximized);
                    });
                    buttons[1] = Some(max);
                }
                let close = button(ui);
                for degrees in [45.0, -45.0] {
                    let size = Vec2::new(ICON + 2.0, 1.5);
                    icon(ui, close, size, degrees, 0.0, style.text);
                }
                let own = Rc::new(RefCell::new(self.on_close));
                on_click(ui, close, move |ui| match own.borrow_mut().as_mut() {
                    Some(f) => f(ui),
                    None => ui.close(),
                });
                buttons[2] = Some(close);
            });
        });

        on_click(ui, root, move |ui| {
            if maximize && ui.clicks() == 2 {
                let maximized = ui.is_maximized();
                ui.set_maximized(!maximized);
            } else {
                let _ = ui.drag_window();
            }
        });
        // Tab is for what is in the window
        let _ = root.set_tab_stop(ui, false);
        let handle = TitleBarHandle {
            root: root,
            label: label.expect("child_of runs its closure"),
            buttons,
            motion,
        };
        handle.set_style(ui, style);
        handle
    }
}

handle_methods!(TitleBarHandle);

fn button(ui: &mut Ui) -> FrameHandle {
    let mut frame = Frame::new(Size::Px(BUTTON), Size::Px(BUTTON), Color::TRANSPARENT).radius(8);
    frame.cursor = Some(Cursor::Click);
    ui.frame(frame)
}

fn on_click(ui: &mut Ui, id: FrameHandle, mut f: impl FnMut(&mut Ui) + 'static) {
    if let Some(mut element) = id.get_mut(ui) {
        element.set_on_click(move |ui, _| f(ui));
    }
}

/// A stroke, or with a `border` a square, in the middle of a button.
fn icon(ui: &mut Ui, button: FrameHandle, size: Vec2, degrees: f32, border: f32, color: Color) {
    let fill = if border > 0.0 {
        Color::TRANSPARENT
    } else {
        color
    };
    let mut frame = Frame::new(Size::Px(size.x()), Size::Px(size.y()), fill)
        .border(border, color)
        .at((Vec2::splat(BUTTON) - size) * 0.5);
    frame.geometry.rotation = degrees;
    button.add(ui, |ui| {
        ui.frame(frame);
    });
}
