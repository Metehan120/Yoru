use yoru::widgets::Widget;
use yoru::widgets::{TextInput, TextInputHandle};
use yoru_core::{
    NodeId, Ui,
    input::{KeyEvent, MouseEvent},
    utils::{Cursor, Vec2},
};

use crate::{
    GlassStyle,
    wrapped::{field, field_glass, raise, restyle_field},
};

/// A glass field to type in, such as for a search. It is the `TextInput` of `yoru` on glass, and
/// gives back its handle.
///
/// ```
/// # use yoru_glass::GlassTextInput;
/// # fn demo(ui: &mut yoru_core::Ui) {
/// let search = GlassTextInput::new(240.0).placeholder("Search").build(ui);
/// # }
/// ```
pub struct GlassTextInput {
    multiline: bool,
    input: TextInput,
    style: Option<GlassStyle>,
}

impl GlassTextInput {
    pub fn new(width: f32) -> Self {
        Self {
            input: TextInput::new(width),
            multiline: false,
            style: None,
        }
    }

    /// Gives a built field another look.
    pub fn set_style(ui: &mut Ui, input: &TextInputHandle, style: GlassStyle) {
        restyle_field(ui, Widget::TextInput, input, style);
    }

    style_builder!(
        /// The look of the field.
    );

    pub fn placeholder(mut self, placeholder: &str) -> Self {
        self.input = self.input.placeholder(placeholder);
        self
    }

    pub fn at(mut self, offset: impl Into<Vec2>) -> Self {
        self.input = self.input.at(offset);
        self
    }

    pub fn visible(mut self, visible: bool) -> Self {
        self.input = self.input.visible(visible);
        self
    }

    /// Raw presses, releases, moves and wheel on the field.
    pub fn on_mouse(mut self, f: impl FnMut(&mut Ui, NodeId, &MouseEvent) + 'static) -> Self {
        self.input = self.input.on_mouse(f);
        self
    }

    /// Key events while it has the focus.
    pub fn on_key(mut self, f: impl FnMut(&mut Ui, NodeId, &KeyEvent) + 'static) -> Self {
        self.input = self.input.on_key(f);
        self
    }

    pub fn focus_on_click(mut self, focus: bool) -> Self {
        self.input = self.input.focus_on_click(focus);
        self
    }

    pub fn stay_focused_on_escape(mut self, stay: bool) -> Self {
        self.input = self.input.stay_focused_on_escape(stay);
        self
    }

    pub fn change_cursor(mut self, cursor: Cursor) -> Self {
        self.input = self.input.change_cursor(cursor);
        self
    }

    pub fn on_change(mut self, f: impl FnMut(&mut Ui, &str) + 'static) -> Self {
        self.input = self.input.on_change(f);
        self
    }

    pub fn on_submit(mut self, f: impl FnMut(&mut Ui, &str) + 'static) -> Self {
        self.input = self.input.on_submit(f);
        self
    }

    /// Enter starts a new line, and Ctrl+Enter submits.
    pub fn multiline(mut self, multiline: bool) -> Self {
        self.multiline = multiline;
        self.input = self.input.multiline(multiline);
        self
    }

    pub fn clear_on_submit(mut self, clear: bool) -> Self {
        self.input = self.input.clear_on_submit(clear);
        self
    }

    /// Shows dots instead of the text, which cannot be copied.
    pub fn secret(mut self, secret: bool) -> Self {
        self.input = self.input.secret(secret);
        self
    }

    pub fn build(self, ui: &mut Ui) -> TextInputHandle {
        let glass = self.style.unwrap_or_else(|| {
            let mut glass = field_glass(Widget::TextInput);
            // a pill is for one line
            if self.multiline {
                glass.radius = 16;
            }
            glass
        });
        let handle = self
            .input
            .style(field(Widget::TextInput, &glass))
            .backdrop(glass.backdrop)
            .build(ui);
        crate::colors::ringed(ui, handle.root.id);
        raise(ui, handle.root);
        handle
    }
}
