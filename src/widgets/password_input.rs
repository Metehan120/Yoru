use crate::{
    Ui,
    utils::Cursor,
    widgets::{TextInput, TextInputHandle, TextInputStyle, common::Placement},
};

/// A single line field for a password: it shows dots, cannot be copied from, and tells the input
/// method that it is a password.
///
/// The handle is that of a `TextInput`, so `set_secret(ui, false)` can reveal what was typed.
pub struct PasswordInput {
    input: TextInput,
    placement: Placement,
}

impl PasswordInput {
    pub fn new(width: f32) -> Self {
        Self {
            input: TextInput::new(width).secret(true),
            placement: Placement::new(Some(Cursor::Select)),
        }
    }

    placement_builders!();

    pub fn placeholder(mut self, placeholder: &str) -> Self {
        self.input = self.input.placeholder(placeholder);
        self
    }

    pub fn clear_on_submit(mut self, clear: bool) -> Self {
        self.input = self.input.clear_on_submit(clear);
        self
    }

    pub fn style(mut self, style: TextInputStyle) -> Self {
        self.input = self.input.style(style);
        self
    }

    /// Called with the whole password after each edit.
    pub fn on_change<F: FnMut(&mut Ui, &str) + 'static>(mut self, f: F) -> Self {
        self.input = self.input.on_change(f);
        self
    }

    /// Called with the password on Enter.
    pub fn on_submit<F: FnMut(&mut Ui, &str) + 'static>(mut self, f: F) -> Self {
        self.input = self.input.on_submit(f);
        self
    }

    pub fn build(self, ui: &mut Ui) -> TextInputHandle {
        self.input.placed(self.placement).build(ui)
    }
}
