//! `TextInput`: a field with a caret, selection, undo, clipboard and input method support. `editor` is
//! the text and caret logic, with no UI, and `field` is how it is shown and driven.

mod editor;
mod field;
#[cfg(test)]
mod test;

use crate::UiError;
use std::{cell::RefCell, rc::Rc, time::Duration};

use crate::widgets::theme::{Widget, WidgetColor};
use crate::{
    FrameHandle, Ui, clipboard,
    input::KeyEvent,
    utils::{Color, Cursor, Font, TextAlign},
    widgets::common::{Callback, Placement, Shared},
};
use field::Field;

/// Colors and sizes of a `TextInput`. `focus` and `focus_width` are the border while focused.
#[derive(Clone, Copy)]
pub struct TextInputStyle {
    pub background: Color,
    pub text: Color,
    pub placeholder: Color,
    pub caret: Color,
    pub selection: Color,
    pub focus: Color,
    pub border_color: Color,
    pub border_width: f32,
    pub focus_width: f32,
    pub radius: u32,
    pub height: f32,
    pub padding: f32,
    pub font_size: f32,
    pub font: Font,
    pub caret_width: f32,
    pub caret_height: f32,
    pub align: TextAlign,
    pub blink: Duration,
}

impl Default for TextInputStyle {
    fn default() -> Self {
        Self::of(Widget::TextInput)
    }
}

impl TextInputStyle {
    /// The default with the colors of another widget, which looks like this one.
    pub(crate) fn of(widget: Widget) -> Self {
        Self {
            background: WidgetColor::Surface.of(widget, Color::hex(0x22242C)),
            text: widget.text(),
            placeholder: WidgetColor::Faint.of(widget, Color::hex(0x9A9DAA)),
            caret: widget.text(),
            selection: widget.accent().alpha(90),
            focus: widget.accent(),
            border_color: WidgetColor::Surface.of(widget, Color::hex(0x22242C)),
            border_width: 0.0,
            focus_width: 2.0,
            radius: 8,
            height: 40.0,
            padding: 12.0,
            font_size: 15.0,
            font: Font::Default,
            caret_width: 1.5,
            caret_height: 20.0,
            align: TextAlign::Left,
            blink: Duration::from_millis(530),
        }
    }
}

/// Reads and changes a built `TextInput`.
#[derive(Clone)]
pub struct TextInputHandle {
    pub root: FrameHandle,
    field: Rc<RefCell<Field>>,
    on_change: Callback<str>,
    on_submit: Callback<str>,
    /// For what is built on this. Keys come before the field takes them, and `on_focus` is told
    /// whether it has the focus now.
    pub(super) on_key: Callback<KeyEvent>,
    pub(super) on_focus: Callback<bool>,
}

handle_methods!(TextInputHandle);

impl TextInputHandle {
    /// The same field without its callbacks, for them to hold. With them they would hold
    /// themselves, and never be freed.
    pub(super) fn without_callbacks(&self) -> Self {
        Self {
            root: self.root,
            field: self.field.clone(),
            on_change: Callback::default(),
            on_submit: Callback::default(),
            on_key: Callback::default(),
            on_focus: Callback::default(),
        }
    }

    pub(super) fn width(&self) -> f32 {
        self.field.borrow().width
    }

    /// Keeps room free at the right.
    pub(super) fn set_trailing(&self, ui: &mut Ui, trailing: f32) {
        let mut field = self.field.borrow_mut();
        field.trailing = trailing;
        field.restyle(ui);
    }

    pub fn focus(&self, ui: &mut Ui) -> Result<(), UiError> {
        self.root.focus(ui)
    }

    pub fn text(&self) -> String {
        self.field.borrow().editor.text.clone()
    }

    /// Does not call `on_change`. A new text cannot be undone with Ctrl+Z.
    pub fn set_text(&self, ui: &mut Ui, text: &str) {
        let mut field = self.field.borrow_mut();
        field.editor.set_text(text);
        field.follow = true;
        field.refresh(ui);
    }

    pub fn is_secret(&self) -> bool {
        self.field.borrow().editor.secret
    }

    /// ```
    /// # use yoru::{widgets::{Checkbox, TextInput}};
    /// # fn demo(ui: &mut yoru::Ui) {
    /// let key = TextInput::new(240.0).secret(true).build(ui);
    /// Checkbox::new("Show", 120.0)
    ///     .on_change(move |ui, show| key.set_secret(ui, !show))
    ///     .build(ui);
    /// # }
    /// ```
    pub fn set_secret(&self, ui: &mut Ui, secret: bool) {
        self.field.borrow_mut().set_secret(ui, secret);
    }

    pub fn set_placeholder(&self, ui: &mut Ui, text: &str) {
        self.field.borrow().set_placeholder(ui, text);
    }

    pub fn set_style(&self, ui: &mut Ui, style: TextInputStyle) {
        let mut field = self.field.borrow_mut();
        field.style = style;
        field.restyle(ui);
    }

    pub fn set_width(&self, ui: &mut Ui, width: f32) {
        let mut field = self.field.borrow_mut();
        field.width = width;
        field.restyle(ui);
    }

    pub fn change_cursor(&self, ui: &mut Ui, cursor: Cursor) {
        let _ = self.root.set_cursor(ui, cursor);
    }

    /// ```
    /// # use yoru::{widgets::{Text, TextInput}};
    /// # fn demo(ui: &mut yoru::Ui) {
    /// let search = TextInput::new(240.0).build(ui);
    /// let hint = Text::new("").build(ui);
    /// search.set_on_change(move |ui, text| hint.set_text(ui, &format!("looking for {text}")));
    /// # }
    /// ```
    pub fn set_on_change<F: FnMut(&mut Ui, &str) + 'static>(&self, f: F) {
        self.on_change.set(f);
    }

    /// The field got the focus, with `true`, or lost it:
    ///
    /// ```
    /// # use yoru::{widgets::TextInput};
    /// # fn demo(ui: &mut yoru::Ui) {
    /// let age = TextInput::new(80.0).build(ui);
    /// let typed = age.clone();
    /// age.set_on_focus(move |ui, focused| {
    ///     if !focused && typed.text().parse::<u8>().is_err() {
    ///         typed.set_text(ui, "");
    ///     }
    /// });
    /// # }
    /// ```
    pub fn set_on_focus<F: FnMut(&mut Ui, bool) + 'static>(&self, mut f: F) {
        self.on_focus.set(move |ui, &focused| f(ui, focused));
    }

    /// Enter was pressed:
    ///
    /// ```
    /// # use yoru::{widgets::TextInput};
    /// # fn demo(ui: &mut yoru::Ui) {
    /// let command = TextInput::new(240.0).build(ui);
    /// command.set_on_submit(|_, text| println!("run {text}"));
    /// # }
    /// ```
    pub fn set_on_submit<F: FnMut(&mut Ui, &str) + 'static>(&self, f: F) {
        self.on_submit.set(f);
    }
}

/// A text field with selection, undo, clipboard and input method support.
///
/// ```
/// # use yoru::{widgets::TextInput};
/// # fn demo(ui: &mut yoru::Ui) {
/// let name = TextInput::new(240.0)
///     .placeholder("Name")
///     .clear_on_submit(true)
///     .on_submit(|_, text| println!("hello {text}"))
///     .build(ui);
///
/// name.set_text(ui, "yoru");
/// assert_eq!(name.text(), "yoru");
/// # }
/// ```
pub struct TextInput {
    width: f32,
    placeholder: String,
    placement: Placement,
    clear_on_submit: bool,
    multiline: bool,
    secret: bool,
    style: TextInputStyle,
    on_change: Callback<str>,
    on_submit: Callback<str>,
}

impl TextInput {
    pub fn new(width: f32) -> Self {
        Self {
            width,
            placeholder: String::new(),
            placement: Placement::new(Some(Cursor::Select)),
            clear_on_submit: false,
            multiline: false,
            secret: false,
            style: TextInputStyle::default(),
            on_change: Callback::default(),
            on_submit: Callback::default(),
        }
    }

    placement_builders!();

    pub(super) fn placed(mut self, placement: Placement) -> Self {
        self.placement = placement;
        self
    }

    pub fn placeholder(mut self, placeholder: &str) -> Self {
        self.placeholder = placeholder.to_string();
        self
    }

    pub fn clear_on_submit(mut self, clear: bool) -> Self {
        self.clear_on_submit = clear;
        self
    }

    /// Shows dots instead of the text, which cannot be copied.
    pub fn secret(mut self, secret: bool) -> Self {
        self.secret = secret;
        self
    }

    /// Enter starts a new line, and Ctrl+Enter submits.
    ///
    /// ```
    /// # use yoru::{widgets::TextInput};
    /// # fn demo(ui: &mut yoru::Ui) {
    /// TextInput::new(320.0)
    ///     .multiline(true)
    ///     .on_change(|_, text| println!("{} lines", text.lines().count()))
    ///     .build(ui);
    /// # }
    /// ```
    pub fn multiline(mut self, multiline: bool) -> Self {
        self.multiline = multiline;
        self
    }

    backdrop_builder!("the field", placement.backdrop);

    pub fn style(mut self, style: TextInputStyle) -> Self {
        self.style = style;
        self
    }

    /// Called with the whole text after each edit.
    ///
    /// Every edit:
    ///
    /// ```
    /// # use yoru::{widgets::{Text, TextInput}};
    /// # fn demo(ui: &mut yoru::Ui) {
    /// let count = Text::new("0").build(ui);
    /// TextInput::new(240.0)
    ///     .on_change(move |ui, text| count.set_text(ui, &text.chars().count().to_string()))
    ///     .build(ui);
    /// # }
    /// ```
    pub fn on_change<F: FnMut(&mut Ui, &str) + 'static>(self, f: F) -> Self {
        self.on_change.set(f);
        self
    }

    /// Called with the text on Enter.
    ///
    /// Enter was pressed:
    ///
    /// ```
    /// # use yoru::{widgets::{ScrollArea, Text, TextInput}, utils::Size};
    /// # fn demo(ui: &mut yoru::Ui) {
    /// let log = ScrollArea::new(Size::Px(240.0), Size::Px(160.0)).build(ui, |_| {});
    /// TextInput::new(240.0)
    ///     .clear_on_submit(true)
    ///     .on_submit(move |ui, text| {
    ///         log.add(ui, |ui| {
    ///             Text::new(text).build(ui);
    ///         });
    ///     })
    ///     .build(ui);
    /// # }
    /// ```
    pub fn on_submit<F: FnMut(&mut Ui, &str) + 'static>(self, f: F) -> Self {
        self.on_submit.set(f);
        self
    }

    pub fn build(self, ui: &mut Ui) -> TextInputHandle {
        // the field takes the placement, and `listen` replaces the key handler it puts on
        let on_key = self.placement.on_key.clone();
        let field = Field::build(
            ui,
            self.placement,
            self.width,
            self.style,
            self.placeholder,
            editor::Editor::new(self.multiline, self.secret),
        );
        let root = field.root();
        let handle = TextInputHandle {
            root,
            field: Rc::new(RefCell::new(field)),
            on_change: self.on_change,
            on_submit: self.on_submit,
            on_key: Callback::default(),
            on_focus: Callback::default(),
        };

        handle.field.borrow_mut().refresh(ui);
        // again once there is a window, whose fonts measure the text
        let field = handle.field.clone();
        root.after(ui, Duration::ZERO, move |ui, _| {
            field.borrow_mut().refresh(ui);
        });
        listen(ui, &handle, self.clear_on_submit, self.multiline, on_key);
        handle
    }
}

fn listen(
    ui: &mut Ui,
    handle: &TextInputHandle,
    clear_on_submit: bool,
    multiline: bool,
    on_key: Option<Shared<KeyEvent>>,
) {
    let root = handle.root;
    let Some(mut frame) = root.get_mut(ui) else {
        return;
    };

    let input = handle.clone();
    frame.focus_on_click = true;
    frame.set_on_key(move |ui, id, event| {
        if let Some(f) = &on_key {
            (f.borrow_mut())(ui, id, event);
        }
        input.on_key.call(ui, event);
        let mut field = input.field.borrow_mut();
        let key = field.key(ui, event);
        let submitted = (key.submit && clear_on_submit).then(|| field.clear());
        field.refresh(ui);
        // copied only for the handlers, so moving the caret copies nothing
        let changed = key.edited || key.submit;
        let text = submitted.or_else(|| changed.then(|| field.editor.text.clone()));
        drop(field);

        let Some(text) = text else {
            return;
        };
        if key.edited {
            input.on_change.call(ui, &text);
        }
        if key.submit {
            input.on_submit.call(ui, &text);
        }
    });

    let input = handle.clone();
    frame.set_on_text(move |ui, event| {
        let mut field = input.field.borrow_mut();
        let edited = field.compose(event);
        field.refresh(ui);
        let text = edited.then(|| field.editor.text.clone());
        drop(field);
        if let Some(text) = text {
            input.on_change.call(ui, &text);
        }
    });

    let field = handle.field.clone();
    frame.set_on_drag(move |ui, (_, geometry), drag| {
        field.borrow_mut().drag(ui, geometry.pos, drag);
    });

    if multiline {
        let field = handle.field.clone();
        frame.set_on_wheel(move |ui, dy| field.borrow_mut().wheel(ui, dy));
    }

    let (field, on_focus) = (handle.field.clone(), handle.on_focus.clone());
    frame.set_on_focus(move |ui, (mut style, _)| {
        let blinking = field.clone();
        let mut field = field.borrow_mut();
        let period = field.focus(ui, &mut style);
        field.blinking = Some(root.every(ui, period, move |ui, _| {
            blinking.borrow_mut().blink(ui);
        }));
        drop(field);
        on_focus.call(ui, &true);
    });

    let (field, on_focus) = (handle.field.clone(), handle.on_focus.clone());
    frame.set_on_blur(move |ui, (mut style, _)| {
        field.borrow_mut().blur(ui, &mut style);
        on_focus.call(ui, &false);
    });

    let field = handle.field.clone();
    root.on_update(ui, move |ui, _| field.borrow_mut().blink(ui));
}

/// Copy, cut, paste, select all, undo and redo. Returns true if the text changed.
fn shortcut(editor: &mut editor::Editor, key: &str, shift: bool) -> bool {
    match key {
        "a" => editor.select_all(),
        "c" | "x" => {
            // a secret cannot be copied out
            if let Some((from, to)) = editor.selection().filter(|_| !editor.secret) {
                clipboard::set(&editor.text[from..to]);
                if key == "x" {
                    return editor.delete_selection();
                }
            }
        }
        "v" => return clipboard::get().is_some_and(|pasted| editor.insert(&pasted)),
        "z" if shift => return editor.redo(),
        "z" => return editor.undo(),
        "y" => return editor.redo(),
        _ => {}
    }
    false
}
