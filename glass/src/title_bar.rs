use crate::{GlassButton, GlassButtonHandle, GlassStyle, colors, panel::flatten, popup};
use std::{cell::RefCell, rc::Rc};
use yoru::__private::Motion;
use yoru::widgets::Widget;
use yoru_core::{
    FrameHandle, TextHandle, Ui,
    layout::{Align, Justify, StackLayout},
    raw_elements::frame::Frame,
    utils::{Color, Size, Vec2},
};

const HEIGHT: f32 = 44.0;
const BUTTON: f32 = 30.0;
const ICON: f32 = 10.0;

/// Changes a built `GlassTitleBar`.
#[derive(Clone)]
pub struct GlassTitleBarHandle {
    /// The frame of the whole widget.
    pub root: FrameHandle,
    label: TextHandle,
    buttons: Rc<[GlassButtonHandle]>,
}

impl GlassTitleBarHandle {
    /// The text in the bar. `Ui::set_title` names the window for the desktop.
    pub fn set_text(&self, ui: &mut Ui, title: &str) {
        if let Some(mut element) = self.label.get_mut(ui) {
            element.text = title.to_string().into();
        }
    }

    /// The look of the bar and its title. The buttons have their own, see `set_button_style`.
    pub fn set_style(&self, ui: &mut Ui, style: GlassStyle) {
        style.restyle(ui, self.root);
        if let Some(mut label) = self.label.get_mut(ui) {
            label.style.color = style.text_or(Widget::Text);
        }
    }

    /// The look of the buttons and what is drawn on them.
    pub fn set_button_style(&self, ui: &mut Ui, style: GlassStyle) {
        for button in self.buttons.iter() {
            button.set_style(ui, style);
            let color = style.text_or(Widget::Button);
            for &part in ui.children(button.root.id).to_vec().iter() {
                if let Some(mut part) = ui.frame_mut(part) {
                    // a stroke is filled, the square is only its border
                    if part.style.border > 0.0 {
                        part.style.border_color = color;
                    } else {
                        part.style.color = color;
                    }
                }
            }
        }
    }

    /// The buttons from the left, those that are there.
    pub fn buttons(&self) -> &[GlassButtonHandle] {
        &self.buttons
    }
}

/// A title bar for a window without `decorations`: the title, and buttons to minimize, maximize
/// and close. Dragging it moves the window, and a double click maximizes it. It is as wide as what
/// it is in.
///
/// It does not resize the window from its edges.
///
/// ```
/// # use yoru_glass::GlassTitleBar;
/// # fn demo(ui: &mut yoru_core::Ui) {
/// GlassTitleBar::new("Player").build(ui);
/// # }
/// ```
pub struct GlassTitleBar {
    motion: Motion,
    title: String,
    minimize: bool,
    maximize: bool,
    style: Option<GlassStyle>,
    button_style: Option<GlassStyle>,
    on_close: Option<Box<dyn FnMut(&mut Ui)>>,
}

impl GlassTitleBar {
    /// A bar that says `title`, with buttons to minimize, maximize and close the window.
    pub fn new(title: impl Into<String>) -> Self {
        Self {
            title: title.into(),
            minimize: true,
            maximize: true,
            style: None,
            button_style: None,
            on_close: None,
            motion: Motion::default(),
        }
    }

    animated_builder!();

    style_builder!(
        /// The look of the bar and its title.
    );

    /// The look of the buttons.
    pub fn button_style(mut self, style: GlassStyle) -> Self {
        self.button_style = Some(style);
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

    /// Adds the title bar to `ui`. It fills the width of its parent.
    pub fn build(self, ui: &mut Ui) -> GlassTitleBarHandle {
        let style = self.style.unwrap_or_else(|| GlassStyle {
            radius: 14,
            shadow_blur: 12.0,
            ..GlassStyle::of(Widget::Text)
        });
        let root = ui.frame(style.frame(Size::Fill, Size::Px(HEIGHT)));
        colors::ringed(ui, root.into());

        let maximize = self.maximize;
        let button_style = self.button_style;
        let (mut label, mut buttons) = (None, Vec::new());
        root.add(ui, |ui| {
            // the buttons are over its end
            let mut title = popup::label(Widget::Text, self.title, 320.0, HEIGHT);
            title.style.color = style.text_or(Widget::Text);
            label = Some(ui.text(title));
            let mut row = StackLayout::horizontal(Size::Fill, Size::Fill)
                .gap(6.0)
                .padding(7.0);
            row.align = Align::Center;
            row.justify = Justify::End;
            ui.stack(row, |ui| {
                let motion = self.motion;
                let button = |ui: &mut Ui| {
                    GlassButton::new("", BUTTON, BUTTON)
                        .motion(motion)
                        .build(ui)
                };
                if self.minimize {
                    let minimize = button(ui);
                    icon(ui, minimize.root, Vec2::new(ICON, 1.5), 0.0, 0.0);
                    minimize.set_on_click(ui, |ui| ui.set_minimized(true));
                    buttons.push(minimize);
                }
                if maximize {
                    let max = button(ui);
                    icon(ui, max.root, Vec2::splat(ICON), 0.0, 1.5);
                    max.set_on_click(ui, |ui| {
                        let maximized = ui.is_maximized();
                        ui.set_maximized(!maximized);
                    });
                    buttons.push(max);
                }
                let close = button(ui);
                for degrees in [45.0, -45.0] {
                    icon(ui, close.root, Vec2::new(ICON + 2.0, 1.5), degrees, 0.0);
                }
                let on_close = Rc::new(RefCell::new(self.on_close));
                close.set_on_click(ui, move |ui| match on_close.borrow_mut().as_mut() {
                    Some(f) => f(ui),
                    None => ui.close(),
                });
                buttons.push(close);
            });
        });
        flatten(ui, root.into());

        if let Some(mut element) = root.get_mut(ui) {
            element.set_on_click(move |ui, _| {
                if maximize && ui.clicks() == 2 {
                    let maximized = ui.is_maximized();
                    ui.set_maximized(!maximized);
                } else {
                    let _ = ui.drag_window();
                }
            });
        }
        // Tab is for what is in the window
        let _ = root.set_tab_stop(ui, false);
        let handle = GlassTitleBarHandle {
            root: root,
            label: label.expect("child_of runs its closure"),
            buttons: buttons.into(),
        };
        if let Some(style) = button_style {
            handle.set_button_style(ui, style);
        }
        handle
    }
}

handle_methods!(GlassTitleBarHandle);

/// A stroke, or with a `border` a square, in the middle of a button.
fn icon(ui: &mut Ui, button: FrameHandle, size: Vec2, degrees: f32, border: f32) {
    let color = colors::text(Widget::Button);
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
