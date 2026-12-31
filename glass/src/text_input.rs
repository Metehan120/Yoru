use yoru::widgets::Widget;
use yoru::widgets::{TextInput, TextInputHandle};
use yoru_core::{Ui, utils::Vec2};

use crate::{
    GlassStyle,
    wrapped::{field, raise},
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
    input: TextInput,
    at: Vec2,
}

impl GlassTextInput {
    pub fn new(width: f32) -> Self {
        let glass = GlassStyle::default();
        Self {
            input: TextInput::new(width)
                .style(field(Widget::TextInput))
                .backdrop(glass.backdrop),
            at: Vec2::ZERO,
        }
    }

    pub fn placeholder(mut self, placeholder: &str) -> Self {
        self.input = self.input.placeholder(placeholder);
        self
    }

    pub fn at(mut self, offset: impl Into<Vec2>) -> Self {
        self.at = offset.into();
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

    pub fn build(self, ui: &mut Ui) -> TextInputHandle {
        let handle = self.input.at(self.at).build(ui);
        crate::colors::ringed(ui, handle.root);
        raise(ui, handle.root);
        handle
    }
}
