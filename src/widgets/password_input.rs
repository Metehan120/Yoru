use crate::{
    Ui,
    utils::Cursor,
    widgets::{TextInput, TextInputHandle, TextInputStyle, common::Placement},
};

/// A single line field for a password: it shows dots, cannot be copied from, and tells the input
/// method that it is a password.
///
/// The handle is that of a `TextInput`, so `set_secret(ui, false)` can reveal what was typed.
///
/// ```
/// # use yoru::{widgets::PasswordInput};
/// # fn demo(ui: &mut yoru::Ui) {
/// PasswordInput::new(240.0)
///     .placeholder("Password")
///     .on_submit(|_, password| println!("{} characters", password.chars().count()))
///     .build(ui);
/// # }
/// ```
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

    backdrop_builder!("the field", placement.backdrop);

    pub fn style(mut self, style: TextInputStyle) -> Self {
        self.input = self.input.style(style);
        self
    }

    /// Called with the whole password after each edit.
    ///
    /// ```
    /// # use yoru::{widgets::{PasswordInput, Text}};
    /// # fn demo(ui: &mut yoru::Ui) {
    /// let hint = Text::new("").build(ui);
    /// PasswordInput::new(240.0)
    ///     .on_change(move |ui, password| {
    ///         let short = password.chars().count() < 8;
    ///         Text::set_text(ui, hint, if short { "too short" } else { "ok" });
    ///     })
    ///     .build(ui);
    /// # }
    /// ```
    pub fn on_change<F: FnMut(&mut Ui, &str) + 'static>(mut self, f: F) -> Self {
        self.input = self.input.on_change(f);
        self
    }

    /// Called with the password on Enter.
    ///
    /// ```
    /// # use yoru::{widgets::PasswordInput};
    /// # fn demo(ui: &mut yoru::Ui) {
    /// PasswordInput::new(240.0)
    ///     .clear_on_submit(true)
    ///     .on_submit(|_, password| println!("got {} bytes", password.len()))
    ///     .build(ui);
    /// # }
    /// ```
    pub fn on_submit<F: FnMut(&mut Ui, &str) + 'static>(mut self, f: F) -> Self {
        self.input = self.input.on_submit(f);
        self
    }

    pub fn build(self, ui: &mut Ui) -> TextInputHandle {
        self.input.placed(self.placement).build(ui)
    }
}
