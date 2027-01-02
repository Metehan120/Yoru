//! The input on screen: its nodes, scrolling and caret.

use std::{sync::Arc, time::Instant};

use crate::winit::keyboard::{Key, NamedKey};

use super::{TextInputStyle, editor::Editor, shortcut};
use crate::{
    FrameHandle, TaskId, TextHandle, Ui,
    input::KeyEvent,
    raw_elements::{Drag, DragPhase, TextEvent, frame, text},
    utils::{Color, Size, TextAlign, TextLayout, Vec2},
    widgets::common::{LINE_HEIGHT, Placement, line_height, part},
};

/// How wide a single line is laid out, so that it never wraps.
const UNWRAPPED: f32 = 8192.0;

#[derive(Clone, Copy)]
struct Ids {
    root: FrameHandle,
    clip: FrameHandle,
    text: TextHandle,
    hint: TextHandle,
    caret: FrameHandle,
}

/// The keys a Mac has instead of Home and End: Command with left and right goes to the ends of the
/// line, and with up and down to those of the text. Returns the key to handle, and whether Command
/// still counts for it.
pub(super) fn mac_key(key: &Key, command: bool) -> (Key, bool) {
    match key {
        Key::Named(NamedKey::ArrowLeft) if command => (Key::Named(NamedKey::Home), false),
        Key::Named(NamedKey::ArrowRight) if command => (Key::Named(NamedKey::End), false),
        Key::Named(NamedKey::ArrowUp) if command => (Key::Named(NamedKey::Home), true),
        Key::Named(NamedKey::ArrowDown) if command => (Key::Named(NamedKey::End), true),
        _ => (key.clone(), command),
    }
}

/// What a key press asked for.
pub(super) struct KeyOutcome {
    pub edited: bool,
    pub submit: bool,
}

pub(super) struct Field {
    pub editor: Editor,
    pub style: TextInputStyle,
    pub width: f32,
    /// Kept free at the right.
    pub trailing: f32,
    /// Keep the caret in view at the next refresh.
    pub follow: bool,
    pub blinking: Option<TaskId>,
    ids: Ids,
    layout: TextLayout,
    scroll: Vec2,
    /// Moves a single line to where its alignment puts it.
    shift: f32,
    focused: bool,
    caret_shown: bool,
    typed: Instant,
}

impl Field {
    pub fn build(
        ui: &mut Ui,
        placement: Placement,
        width: f32,
        style: TextInputStyle,
        placeholder: String,
        editor: Editor,
    ) -> Self {
        let frame = placement
            .frame(Size::Px(width), Size::Px(style.height), style.background)
            .radius(style.radius)
            .border(style.border_width, style.border_color);
        let root = ui.frame(frame);

        let mut parts = None;
        root.add(ui, |ui| {
            let clip = ui.frame(part(Color::TRANSPARENT).clip(true));
            clip.add(ui, |ui| {
                let label = |text: String, color: Color| {
                    text::RawText::new(text, Size::Px(0.0), Size::Px(0.0), style.font_size, color)
                };
                let hint = ui.text(label(placeholder, style.placeholder));
                let text = ui.text(label(String::new(), style.text));
                let caret = ui.frame(part(style.caret).visible(false));
                parts = Some((clip, text, hint, caret));
            });
        });
        let (clip, text, hint, caret) = parts.expect("child_of runs its closure");

        let mut field = Self {
            editor,
            style,
            width,
            trailing: 0.0,
            follow: false,
            blinking: None,
            ids: Ids {
                root: root,
                clip,
                text,
                hint,
                caret,
            },
            layout: TextLayout::default(),
            scroll: Vec2::ZERO,
            shift: 0.0,
            focused: false,
            caret_shown: false,
            typed: Instant::now(),
        };
        field.apply_style(ui);
        field
    }

    pub fn root(&self) -> FrameHandle {
        self.ids.root
    }

    /// The width text is shown in.
    fn view(&self) -> f32 {
        self.width - 2.0 * self.style.padding - self.trailing
    }

    /// The room above and below multi-line text.
    fn inset(&self) -> f32 {
        self.style.padding * 0.5
    }

    fn visible_height(&self) -> f32 {
        (self.style.height - 2.0 * self.inset()).max(0.0)
    }

    /// Where the text starts, from the left of the clip.
    fn text_x(&self) -> f32 {
        if self.editor.multiline {
            0.0
        } else {
            self.shift - self.scroll.x()
        }
    }

    fn text_y(&self) -> f32 {
        if self.editor.multiline {
            self.inset() - self.scroll.y()
        } else {
            (self.style.height - line_height(self.style.font_size)) / 2.0
        }
    }

    fn layout_of(&self, ui: &mut Ui, text: &str) -> TextLayout {
        let (width, align) = if self.editor.multiline {
            (self.view(), self.style.align)
        } else {
            (UNWRAPPED, TextAlign::Left)
        };
        let (size, font) = (self.style.font_size, self.style.font);
        ui.text_layout(&self.editor.masked(text), size, width, align, font)
            .unwrap_or_default()
    }

    /// Where `step` leads from the caret in the layout of the typed text.
    fn through_layout(&self, ui: &mut Ui, step: impl FnOnce(&TextLayout, usize) -> usize) -> usize {
        let editor = &self.editor;
        let layout = self.layout_of(ui, &editor.text);
        let to = step(&layout, editor.to_view(&editor.text, editor.caret));
        editor.from_view(&editor.text, to)
    }

    fn apply_style(&mut self, ui: &mut Ui) {
        let (style, view, focused) = (self.style, self.view(), self.focused);
        // one line is centered in its box. More of them have to be spaced as `text_layout` spaces
        // them, 1.25, since the caret and clicks are placed by that
        let spacing = if self.editor.multiline {
            1.25
        } else {
            LINE_HEIGHT
        };
        if let Some(mut f) = self.ids.root.get_mut(ui) {
            f.style.color = style.background;
            f.style.radius = style.radius.into();
            f.geometry.set_px(self.width, style.height);
            border(&mut f.style, &style, focused);
        }
        if let Some(mut f) = self.ids.clip.get_mut(ui) {
            f.geometry.set_px(view, style.height);
            f.geometry.offset = Vec2::new(style.padding, 0.0);
        }
        for (id, color) in [
            (self.ids.hint, style.placeholder),
            (self.ids.text, style.text),
        ] {
            if let Some(mut t) = id.get_mut(ui) {
                t.style.color = color;
                t.style.font_size = style.font_size;
                t.style.line_height = spacing;
                t.style.font = style.font;
            }
        }
        if let Some(mut f) = self.ids.caret.get_mut(ui) {
            f.style.color = style.caret;
            f.geometry.set_px(style.caret_width, style.caret_height);
        }
    }

    pub fn restyle(&mut self, ui: &mut Ui) {
        self.apply_style(ui);
        self.refresh(ui);
    }

    pub fn set_secret(&mut self, ui: &mut Ui, secret: bool) {
        self.editor.secret = secret;
        self.follow = true;
        if self.focused {
            ui.set_ime_password(secret);
        }
        self.refresh(ui);
    }

    pub fn set_placeholder(&self, ui: &mut Ui, text: &str) {
        if let Some(mut t) = self.ids.hint.get_mut(ui) {
            t.text = Arc::new(text.to_string());
        }
    }

    /// Empties the field and returns what was in it.
    pub fn clear(&mut self) -> String {
        self.scroll = Vec2::ZERO;
        self.editor.take()
    }

    pub fn key(&mut self, ui: &mut Ui, event: &KeyEvent) -> KeyOutcome {
        let (command, word, shift) = (ui.shortcut(), ui.word_jump(), ui.shift());
        let multiline = self.editor.multiline;
        let mut outcome = KeyOutcome {
            edited: false,
            submit: false,
        };
        self.follow = true;

        let (key, command) = if cfg!(target_os = "macos") {
            mac_key(&event.logical_key, command)
        } else {
            (event.logical_key.clone(), command)
        };
        match &key {
            Key::Character(c) if command => {
                outcome.edited = shortcut(&mut self.editor, &c.to_lowercase(), shift);
            }
            Key::Named(NamedKey::Backspace) => outcome.edited = self.editor.backspace(word),
            Key::Named(NamedKey::Delete) => outcome.edited = self.editor.delete(word),
            Key::Named(key @ (NamedKey::ArrowUp | NamedKey::ArrowDown)) if multiline => {
                let down = *key == NamedKey::ArrowDown;
                let to = self.through_layout(ui, |layout, at| layout.step(at, down));
                self.editor.move_to(to, shift);
            }
            Key::Named(key @ (NamedKey::ArrowLeft | NamedKey::ArrowRight)) => {
                let editor = &self.editor;
                let rtl = self
                    .layout
                    .is_rtl(editor.to_view(&editor.text, editor.caret));
                let forward = (*key == NamedKey::ArrowRight) != rtl;
                let to = match editor.selection().filter(|_| !shift) {
                    Some((from, to)) => {
                        if forward {
                            to
                        } else {
                            from
                        }
                    }
                    None if forward => editor.after(word),
                    None => editor.before(word),
                };
                self.editor.move_to(to, shift);
            }
            Key::Named(key @ (NamedKey::Home | NamedKey::End)) => {
                let home = *key == NamedKey::Home;
                let to = if multiline && !command {
                    self.through_layout(ui, |layout, at| {
                        let (start, end) = layout.line_bounds(at);
                        if home { start } else { end }
                    })
                } else if home {
                    0
                } else {
                    self.editor.text.len()
                };
                self.editor.move_to(to, shift);
            }
            Key::Named(NamedKey::Enter) => {
                if multiline && !command {
                    outcome.edited = self.editor.insert("\n");
                } else {
                    outcome.submit = true;
                }
            }
            _ => {
                if let Some(typed) = event.text.as_ref().filter(|_| !command) {
                    outcome.edited = self.editor.insert(typed);
                }
            }
        }
        outcome
    }

    /// Input method text. Returns true if the typed text changed.
    pub fn compose(&mut self, event: &TextEvent) -> bool {
        self.follow = true;
        match event {
            TextEvent::Preedit(text) => {
                self.editor.preedit = text.clone();
                false
            }
            TextEvent::Commit(text) => {
                self.editor.preedit.clear();
                self.editor.insert(text)
            }
        }
    }

    pub fn drag(&mut self, ui: &mut Ui, origin: Vec2, drag: &Drag) {
        if drag.phase == DragPhase::End {
            return;
        }
        self.follow = true;
        let at = drag.cursor - origin;
        let x = at.x() - self.style.padding - self.text_x();
        let y = at.y() - self.text_y();
        let layout = self.layout_of(ui, &self.editor.text);
        let index = self
            .editor
            .from_view(&self.editor.text, layout.index_at(x, y));
        let start = drag.phase == DragPhase::Start;
        // selecting a whole block must not scroll away from where it was clicked
        if self.editor.select_at(index, ui.clicks(), start) == 3 {
            self.follow = false;
        }
        self.refresh(ui);
    }

    pub fn wheel(&mut self, ui: &mut Ui, dy: f32) -> bool {
        let layout = self.layout_of(ui, &self.editor.composed());
        let max = (layout.height() - self.visible_height()).max(0.0);
        let scroll = (self.scroll.y() + dy).clamp(0.0, max);
        if scroll == self.scroll.y() {
            return false;
        }
        self.scroll = Vec2::new(self.scroll.x(), scroll);
        self.refresh(ui);
        true
    }

    /// Returns how often the caret should blink.
    pub fn focus(&mut self, ui: &mut Ui, style: &mut frame::Style) -> std::time::Duration {
        self.focused = true;
        border(style, &self.style, true);
        ui.set_ime_password(self.editor.secret);
        self.typed = Instant::now();
        if let Some(task) = self.blinking.take() {
            let _ = ui.cancel(task);
        }
        self.style.blink
    }

    pub fn blur(&mut self, ui: &mut Ui, style: &mut frame::Style) {
        self.focused = false;
        border(style, &self.style, false);
        ui.set_ime_password(false);
        if let Some(task) = self.blinking.take() {
            let _ = ui.cancel(task);
        }
    }

    pub fn blink(&mut self, ui: &mut Ui) {
        let phase = self.typed.elapsed().as_millis() / self.style.blink.as_millis().max(1);
        let on = self.focused && phase % 2 == 0;
        if on != self.caret_shown {
            self.caret_shown = on;
            if let Some(mut element) = self.ids.caret.get_mut(ui) {
                element.visible = on;
            }
        }
    }

    /// Scrolls so the caret is in view if `follow`, and keeps the scroll inside the text.
    fn settle_scroll(&mut self, layout: &TextLayout, caret_x: f32, line_top: f32, line: f32) {
        let follow = std::mem::take(&mut self.follow);
        let keep = |scroll: f32, start: f32, end: f32, room: f32, max: f32| {
            let mut scroll = scroll;
            if follow {
                scroll = scroll.min(start);
                if end > scroll + room {
                    scroll = end - room;
                }
            }
            scroll.clamp(0.0, max)
        };
        if self.editor.multiline {
            let room = self.visible_height();
            let max = (layout.height() - room).max(0.0);
            let y = keep(self.scroll.y(), line_top, line_top + line, room, max);
            self.scroll = Vec2::new(0.0, y);
            self.shift = 0.0;
        } else {
            let (view, caret) = (self.view(), self.style.caret_width);
            let left = layout.left();
            let width = layout.width() - left;
            let max = (width - view + caret).max(0.0);
            let at = caret_x - left;
            let x = keep(self.scroll.x(), at, at, view - caret, max);
            self.scroll = Vec2::new(x, 0.0);
            let align = match self.style.align {
                TextAlign::Left if layout.is_rtl(0) => 1.0,
                TextAlign::Left | TextAlign::Justify => 0.0,
                TextAlign::Center => 0.5,
                TextAlign::Right => 1.0,
            };
            self.shift = (view - width - caret).max(0.0) * align - left;
        }
    }

    /// Brings the nodes up to date with the editor.
    pub fn refresh(&mut self, ui: &mut Ui) {
        let style = self.style;
        let line = line_height(style.font_size);
        let composed = self.editor.composed();
        let layout = self.layout_of(ui, &composed);
        let caret = self.editor.caret + self.editor.preedit.len();
        let (caret_x, line_top, line_h) = layout.caret(self.editor.to_view(&composed, caret));
        self.settle_scroll(&layout, caret_x, line_top, line_h);
        // borrowed again, as settling needed all of `self`
        let composed = self.editor.composed();

        let (x, y) = (self.text_x(), self.text_y());
        let (view, editor) = (self.view(), &self.editor);
        let multi = editor.multiline;

        if let Some(mut t) = self.ids.text.get_mut(ui) {
            let shown = editor.masked(&composed);
            if t.text.as_str() != shown {
                t.text = Arc::new(shown.into_owned());
            }
            t.align = if multi { style.align } else { TextAlign::Left };
            let height = if multi { layout.height() + line } else { line };
            t.geometry
                .set_px(if multi { view } else { UNWRAPPED }, height);
            t.geometry.offset = Vec2::new(x, y);
            t.selection = editor
                .anchor
                .filter(|_| editor.preedit.is_empty())
                .map(|a| {
                    (
                        editor.to_view(&composed, a),
                        editor.to_view(&composed, editor.caret),
                    )
                });
            t.selection_color = style.selection;
        }
        if let Some(mut t) = self.ids.hint.get_mut(ui) {
            t.visible = composed.is_empty();
            t.align = style.align;
            t.geometry
                .set_px(view, if multi { style.height } else { line });
            t.geometry.offset = Vec2::new(0.0, y);
        }
        let caret_y = if multi {
            y + line_top + (line_h - style.caret_height) / 2.0
        } else {
            (style.height - style.caret_height) / 2.0
        };
        if let Some(mut f) = self.ids.caret.get_mut(ui) {
            f.geometry.offset = Vec2::new(x + caret_x, caret_y);
        }
        if let Some(origin) = self.ids.root.position(ui).filter(|_| self.focused) {
            ui.set_ime_area(
                origin + Vec2::new(style.padding + x + caret_x, y + line_top),
                Vec2::new(style.caret_width, line_h.max(style.caret_height)),
            );
        }
        self.typed = Instant::now();
        self.layout = layout;
    }
}

fn border(frame: &mut frame::Style, style: &TextInputStyle, focused: bool) {
    (frame.border, frame.border_color) = if focused {
        (style.focus_width, style.focus)
    } else {
        (style.border_width, style.border_color)
    };
}
