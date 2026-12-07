use std::{
    cell::RefCell,
    rc::Rc,
    sync::Arc,
    time::{Duration, Instant},
};

use unicode_segmentation::UnicodeSegmentation;
use winit::keyboard::{Key, NamedKey};

use crate::{
    TaskId, Ui, clipboard,
    elements::{DragPhase, NodeId, TextEvent, frame::Frame, text},
    utils::{
        Color, Cursor, Font, Size, TextAlign, TextLayout, Vec2, block_at, extend_words, word_at,
    },
};

const TEXT_BOX: f32 = 8192.0;
const MASK: char = '\u{2022}';

type Callback = Box<dyn FnMut(&mut Ui, &str)>;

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
        Self {
            background: Color::hex(0x22242C),
            text: Color::hex(0xFFFFFF),
            placeholder: Color::hex(0x9A9DAA),
            caret: Color::hex(0xFFFFFF),
            selection: Color::rgba(124, 92, 255, 110),
            focus: Color::hex(0x7C5CFF),
            border_color: Color::hex(0x22242C),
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

type Shared = Rc<RefCell<Option<Callback>>>;

#[derive(Clone)]
pub struct TextInputHandle {
    pub root: NodeId,
    ids: Ids,
    state: Rc<RefCell<State>>,
    on_change: Shared,
    on_submit: Shared,
}

impl From<TextInputHandle> for NodeId {
    fn from(handle: TextInputHandle) -> NodeId {
        handle.root
    }
}

impl TextInputHandle {
    pub fn focus(&self, ui: &mut Ui) -> bool {
        ui.focus(self.root)
    }

    pub fn text(&self) -> String {
        self.state.borrow().text.clone()
    }

    pub fn set_text(&self, ui: &mut Ui, text: &str) {
        let mut s = self.state.borrow_mut();
        s.text = clean(text, s.multiline);
        s.caret = s.text.len();
        s.anchor = None;
        s.follow = true;
        refresh(ui, &mut s, self.ids);
    }

    pub fn is_secret(&self) -> bool {
        self.state.borrow().secret
    }

    pub fn set_secret(&self, ui: &mut Ui, secret: bool) {
        let mut s = self.state.borrow_mut();
        s.secret = secret;
        s.follow = true;
        if s.focused {
            ui.set_ime_password(secret);
        }
        refresh(ui, &mut s, self.ids);
    }

    pub fn set_placeholder(&self, ui: &mut Ui, text: &str) {
        if let Some(l) = ui.text_mut(self.ids.hint) {
            l.text = text.to_string().into();
        }
    }

    pub fn set_style(&self, ui: &mut Ui, style: TextInputStyle) {
        let mut s = self.state.borrow_mut();
        s.style = style;
        restyle(ui, &mut s, self.ids);
    }

    pub fn set_width(&self, ui: &mut Ui, width: f32) {
        let mut s = self.state.borrow_mut();
        s.width = width;
        restyle(ui, &mut s, self.ids);
    }

    pub fn set_at(&self, ui: &mut Ui, offset: Vec2) {
        if let Some(f) = ui.frame_mut(self.root) {
            f.geometry.offset = offset;
        }
    }

    pub fn change_cursor(&self, ui: &mut Ui, cursor: Cursor) {
        ui.change_cursor(self.root, cursor);
    }

    pub fn set_visible(&self, ui: &mut Ui, visible: bool) {
        if let Some(f) = ui.frame_mut(self.root) {
            f.visible = visible;
        }
    }

    pub fn set_on_change<F: FnMut(&mut Ui, &str) + 'static>(&self, f: F) {
        *self.on_change.borrow_mut() = Some(Box::new(f));
    }

    pub fn set_on_submit<F: FnMut(&mut Ui, &str) + 'static>(&self, f: F) {
        *self.on_submit.borrow_mut() = Some(Box::new(f));
    }
}

fn call(slot: &Shared, ui: &mut Ui, text: &str) {
    let callback = slot.borrow_mut().take();
    if let Some(mut f) = callback {
        f(ui, text);
        slot.borrow_mut().get_or_insert(f);
    }
}

fn restyle(ui: &mut Ui, s: &mut State, ids: Ids) {
    let style = s.style;
    s.view = s.width - 2.0 * style.padding;

    if let Some(f) = ui.frame_mut(ids.root) {
        f.style.color = style.background;
        f.style.radius = (style.radius as f32).into();
        f.geometry.width = Size::Px(s.width);
        f.geometry.height = Size::Px(style.height);
        if s.focused {
            f.style.border = style.focus_width;
            f.style.border_color = style.focus;
        } else {
            f.style.border = style.border_width;
            f.style.border_color = style.border_color;
        }
    }
    if let Some(f) = ui.frame_mut(ids.clip) {
        f.geometry.width = Size::Px(s.view);
        f.geometry.height = Size::Px(style.height);
        f.geometry.offset = Vec2::new(style.padding, 0.0);
    }
    if let Some(l) = ui.text_mut(ids.hint) {
        l.style.color = style.placeholder;
        l.style.font_size = style.font_size;
        l.style.font = style.font;
    }
    if let Some(l) = ui.text_mut(ids.text) {
        l.style.color = style.text;
        l.style.font_size = style.font_size;
        l.style.font = style.font;
    }
    if let Some(c) = ui.frame_mut(ids.caret) {
        c.style.color = style.caret;
        c.geometry.width = Size::Px(style.caret_width);
        c.geometry.height = Size::Px(style.caret_height);
    }
    refresh(ui, s, ids);
}

pub struct TextInput {
    cursor: Cursor,
    width: f32,
    placeholder: String,
    at: Vec2,
    visible: bool,
    clear_on_submit: bool,
    multiline: bool,
    secret: bool,
    style: TextInputStyle,
    on_change: Option<Callback>,
    on_submit: Option<Callback>,
}

struct State {
    style: TextInputStyle,
    width: f32,
    view: f32,
    multiline: bool,
    secret: bool,
    text: String,
    caret: usize,
    anchor: Option<usize>,
    word: (usize, usize),
    preedit: String,
    layout: TextLayout,
    scroll: f32,
    scroll_y: f32,
    follow: bool,
    shift: f32,
    focused: bool,
    shown: bool,
    typed: Instant,
    blinking: Option<TaskId>,
}

#[derive(Clone, Copy)]
struct Ids {
    root: NodeId,
    clip: NodeId,
    text: NodeId,
    hint: NodeId,
    caret: NodeId,
}

impl TextInput {
    pub fn new(width: f32) -> Self {
        Self {
            width,
            placeholder: String::new(),
            at: Vec2::ZERO,
            cursor: Cursor::Select,
            visible: true,
            clear_on_submit: false,
            multiline: false,
            secret: false,
            style: TextInputStyle::default(),
            on_change: None,
            on_submit: None,
        }
    }

    pub fn placeholder(mut self, placeholder: &str) -> Self {
        self.placeholder = placeholder.to_string();
        self
    }

    pub fn at(mut self, offset: Vec2) -> Self {
        self.at = offset;
        self
    }

    pub fn change_cursor(mut self, cursor: Cursor) -> Self {
        self.cursor = cursor;
        self
    }

    pub fn visible(mut self, visible: bool) -> Self {
        self.visible = visible;
        self
    }

    pub fn clear_on_submit(mut self, clear: bool) -> Self {
        self.clear_on_submit = clear;
        self
    }

    pub fn secret(mut self, secret: bool) -> Self {
        self.secret = secret;
        self
    }

    pub fn multiline(mut self, multiline: bool) -> Self {
        self.multiline = multiline;
        self
    }

    pub fn style(mut self, style: TextInputStyle) -> Self {
        self.style = style;
        self
    }

    pub fn on_change<F: FnMut(&mut Ui, &str) + 'static>(mut self, f: F) -> Self {
        self.on_change = Some(Box::new(f));
        self
    }

    pub fn on_submit<F: FnMut(&mut Ui, &str) + 'static>(mut self, f: F) -> Self {
        self.on_submit = Some(Box::new(f));
        self
    }

    fn frame(&self) -> Frame {
        Frame::new(
            Size::Px(self.width),
            Size::Px(self.style.height),
            self.style.background,
        )
        .radius(self.style.radius)
        .border(self.style.border_width, self.style.border_color)
        .visible(self.visible)
        .at(self.at)
    }

    pub fn build(self, ui: &mut Ui) -> TextInputHandle {
        let field = ui.frame(self.frame());
        ui.change_cursor(field, self.cursor);
        let TextInput {
            width,
            placeholder,
            clear_on_submit,
            multiline,
            secret,
            style,
            on_change,
            on_submit,
            ..
        } = self;
        let (pad, height, font) = (style.padding, style.height, style.font_size);
        let line = font * 1.6;
        let view = width - 2.0 * pad;

        let mut ids = None;
        ui.child_of(field, |ui| {
            let clip = ui.frame(
                Frame::new(Size::Px(view), Size::Px(height), Color::rgba(0, 0, 0, 0))
                    .at(Vec2::new(pad, 0.0))
                    .clip(true),
            );
            ui.child_of(clip, |ui| {
                let hint = ui.text(
                    text::Text::new(
                        placeholder,
                        Size::Px(view),
                        Size::Px(line),
                        font,
                        style.placeholder,
                    )
                    .font(style.font),
                );
                let text = ui.text(
                    text::Text::new(
                        String::new(),
                        Size::Px(TEXT_BOX),
                        Size::Px(line),
                        font,
                        style.text,
                    )
                    .font(style.font),
                );
                let caret = ui.frame(
                    Frame::new(
                        Size::Px(style.caret_width),
                        Size::Px(style.caret_height),
                        style.caret,
                    )
                    .visible(false),
                );
                ids = Some(Ids {
                    root: field,
                    clip,
                    text,
                    hint,
                    caret,
                });
            });
        });
        let ids = ids.expect("child_of runs its closure");

        let state = Rc::new(RefCell::new(State {
            style,
            width,
            view,
            multiline,
            secret,
            text: String::new(),
            caret: 0,
            anchor: None,
            word: (0, 0),
            preedit: String::new(),
            layout: TextLayout::default(),
            scroll: 0.0,
            scroll_y: 0.0,
            follow: false,
            shift: 0.0,
            focused: false,
            shown: false,
            typed: Instant::now(),
            blinking: None,
        }));

        let on_change: Shared = Rc::new(RefCell::new(on_change));
        let on_submit: Shared = Rc::new(RefCell::new(on_submit));
        let handle = TextInputHandle {
            root: field,
            ids,
            state: state.clone(),
            on_change: on_change.clone(),
            on_submit: on_submit.clone(),
        };

        refresh(ui, &mut state.borrow_mut(), ids);
        let s = state.clone();
        ui.after(field, Duration::ZERO, move |ui, _| {
            refresh(ui, &mut s.borrow_mut(), ids);
        });

        let Some(frame) = ui.frame_mut(field) else {
            return handle;
        };

        let s = state.clone();
        let on_change_text = on_change.clone();
        frame.set_on_key(move |ui, _, event| {
            let cmd = ui.shortcut();
            let word = ui.word_jump();
            let shift = ui.shift();
            let mut s = s.borrow_mut();
            let at = s.caret;
            let mut edited = false;
            let mut submit = false;
            s.follow = true;

            match &event.logical_key {
                Key::Character(c) if cmd => match c.to_lowercase().as_str() {
                    "a" => {
                        s.anchor = Some(0);
                        s.caret = s.text.len();
                    }
                    "c" | "x" => {
                        if let Some((from, to)) = selection(&s).filter(|_| !s.secret) {
                            clipboard::set(&s.text[from..to]);
                            if c.eq_ignore_ascii_case("x") {
                                delete_selection(&mut s);
                                edited = true;
                            }
                        }
                    }
                    "v" => {
                        if let Some(pasted) = clipboard::get() {
                            let pasted = clean(&pasted, s.multiline);
                            if !pasted.is_empty() {
                                insert(&mut s, &pasted);
                                edited = true;
                            }
                        }
                    }
                    _ => {}
                },
                Key::Named(NamedKey::Backspace) => {
                    if delete_selection(&mut s) {
                        edited = true;
                    } else {
                        let from = if word {
                            word_start(&s, at)
                        } else {
                            prev_char(&s.text, at)
                        };
                        if from < at {
                            s.text.replace_range(from..at, "");
                            s.caret = from;
                            edited = true;
                        }
                    }
                }
                Key::Named(NamedKey::Delete) => {
                    if delete_selection(&mut s) {
                        edited = true;
                    } else {
                        let to = if word {
                            word_end(&s, at)
                        } else {
                            next_char(&s.text, at)
                        };
                        if to > at {
                            s.text.replace_range(at..to, "");
                            edited = true;
                        }
                    }
                }
                Key::Named(key @ (NamedKey::ArrowUp | NamedKey::ArrowDown)) if s.multiline => {
                    let text = s.text.clone();
                    let down = *key == NamedKey::ArrowDown;
                    let to = layout_of(ui, &s, &text).step(to_view(&s, &text, at), down);
                    let to = from_view(&s, &text, to);
                    s.anchor = if shift { s.anchor.or(Some(at)) } else { None };
                    s.caret = to;
                }
                Key::Named(
                    key @ (NamedKey::ArrowLeft
                    | NamedKey::ArrowRight
                    | NamedKey::Home
                    | NamedKey::End),
                ) => {
                    let range = selection(&s).filter(|_| !shift);
                    let rtl = s.layout.is_rtl(to_view(&s, &s.text, at));
                    let forward = (*key == NamedKey::ArrowRight) != rtl;
                    let to = match key {
                        NamedKey::ArrowLeft | NamedKey::ArrowRight if forward => match range {
                            Some((_, to)) => to,
                            None if word => word_end(&s, at),
                            None => next_char(&s.text, at),
                        },
                        NamedKey::ArrowLeft | NamedKey::ArrowRight => match range {
                            Some((from, _)) => from,
                            None if word => word_start(&s, at),
                            None => prev_char(&s.text, at),
                        },
                        NamedKey::Home if s.multiline && !cmd => {
                            let text = s.text.clone();
                            let view = to_view(&s, &text, at);
                            from_view(&s, &text, layout_of(ui, &s, &text).line_bounds(view).0)
                        }
                        NamedKey::End if s.multiline && !cmd => {
                            let text = s.text.clone();
                            let view = to_view(&s, &text, at);
                            from_view(&s, &text, layout_of(ui, &s, &text).line_bounds(view).1)
                        }
                        NamedKey::Home => 0,
                        _ => s.text.len(),
                    };
                    s.anchor = if shift { s.anchor.or(Some(at)) } else { None };
                    s.caret = to;
                }
                Key::Named(NamedKey::Enter) => {
                    if s.multiline && !cmd {
                        insert(&mut s, "\n");
                        edited = true;
                    } else {
                        submit = true;
                    }
                }
                _ => {
                    if let Some(t) = event.text.as_ref().filter(|_| !cmd) {
                        let typed = clean(t, s.multiline);
                        if !typed.is_empty() {
                            insert(&mut s, &typed);
                            edited = true;
                        }
                    }
                }
            }

            let submitted = (submit && clear_on_submit).then(|| std::mem::take(&mut s.text));
            if submitted.is_some() {
                s.caret = 0;
                s.anchor = None;
                s.scroll = 0.0;
                s.scroll_y = 0.0;
            }
            refresh(ui, &mut s, ids);
            let text = submitted.unwrap_or_else(|| s.text.clone());
            drop(s);

            if edited {
                call(&on_change, ui, &text);
            }
            if submit {
                call(&on_submit, ui, &text);
            }
        });

        let s = state.clone();
        frame.set_on_text(move |ui, event| {
            let mut s = s.borrow_mut();
            let mut edited = false;
            s.follow = true;
            match event {
                TextEvent::Preedit(text) => s.preedit = text.clone(),
                TextEvent::Commit(text) => {
                    s.preedit.clear();
                    let typed = clean(text, s.multiline);
                    if !typed.is_empty() {
                        insert(&mut s, &typed);
                        edited = true;
                    }
                }
            }
            refresh(ui, &mut s, ids);
            let text = s.text.clone();
            drop(s);
            if edited {
                call(&on_change_text, ui, &text);
            }
        });

        let s = state.clone();
        frame.set_on_drag(move |ui, (_, geometry), drag| {
            if drag.phase == DragPhase::End {
                return;
            }
            let start = drag.phase == DragPhase::Start;
            let mut s = s.borrow_mut();
            s.follow = true;
            let x = drag.cursor.x() - geometry.pos.x() - s.style.padding - x_base(&s);
            let y = drag.cursor.y() - geometry.pos.y() - content_y(&s);
            let text = s.text.clone();
            let at = from_view(&s, &text, layout_of(ui, &s, &text).index_at(x, y));
            let clicks = match ui.clicks() {
                2 if s.secret => 3,
                clicks => clicks,
            };
            match clicks {
                2 | 3 => {
                    let range = match clicks {
                        2 => word_at(&text, at),
                        _ if s.secret => (0, text.len()),
                        _ => block_at(&text, at),
                    };
                    if start {
                        s.word = range;
                    }
                    if clicks == 3 {
                        s.follow = false;
                    }
                    let (anchor, caret) = extend_words(s.word, range);
                    s.anchor = Some(anchor);
                    s.caret = caret;
                }
                _ => {
                    if start {
                        s.anchor = Some(at);
                    }
                    s.caret = at;
                }
            }
            refresh(ui, &mut s, ids);
        });

        if multiline {
            let s = state.clone();
            frame.set_on_wheel(move |ui, dy| {
                let mut s = s.borrow_mut();
                let text = shown(&s);
                let layout = layout_of(ui, &s, &text);
                let visible = (s.style.height - 2.0 * inset(&s)).max(0.0);
                let max = (layout.height() - visible).max(0.0);
                let scroll = (s.scroll_y + dy).clamp(0.0, max);
                if scroll == s.scroll_y {
                    return false;
                }
                s.scroll_y = scroll;
                refresh(ui, &mut s, ids);
                true
            });
        }

        let s = state.clone();
        frame.set_on_focus(move |ui, (style, _)| {
            let mut field_state = s.borrow_mut();
            style.border = field_state.style.focus_width;
            style.border_color = field_state.style.focus;
            field_state.focused = true;
            ui.set_ime_password(field_state.secret);
            field_state.typed = Instant::now();

            if let Some(task) = field_state.blinking.take() {
                ui.cancel(task);
            }
            let s = s.clone();
            field_state.blinking = Some(ui.every(field, field_state.style.blink, move |ui, _| {
                blink(ui, &mut s.borrow_mut(), ids);
            }));
        });

        let s = state.clone();
        frame.set_on_blur(move |ui, (style, _)| {
            let mut s = s.borrow_mut();
            style.border = s.style.border_width;
            style.border_color = s.style.border_color;
            s.focused = false;
            ui.set_ime_password(false);
            if let Some(task) = s.blinking.take() {
                ui.cancel(task);
            }
        });

        let s = state.clone();
        ui.on_update(field, move |ui, _| blink(ui, &mut s.borrow_mut(), ids));
        handle
    }
}

fn blink(ui: &mut Ui, s: &mut State, ids: Ids) {
    let phase = s.typed.elapsed().as_millis() / s.style.blink.as_millis().max(1);
    let on = s.focused && phase % 2 == 0;
    if on != s.shown {
        s.shown = on;
        if let Some(c) = ui.frame_mut(ids.caret) {
            c.visible = on;
        }
    }
}

fn inset(s: &State) -> f32 {
    s.style.padding * 0.5
}

fn shown(s: &State) -> String {
    if s.preedit.is_empty() {
        s.text.clone()
    } else {
        format!("{}{}{}", &s.text[..s.caret], s.preedit, &s.text[s.caret..])
    }
}

fn x_base(s: &State) -> f32 {
    if s.multiline { 0.0 } else { s.shift - s.scroll }
}

fn content_y(s: &State) -> f32 {
    if s.multiline {
        inset(s) - s.scroll_y
    } else {
        (s.style.height - s.style.font_size * 1.6) / 2.0
    }
}

fn mask(s: &State, c: char) -> char {
    if s.secret && c != '\n' { MASK } else { c }
}

fn displayed(s: &State, text: &str) -> String {
    text.chars().map(|c| mask(s, c)).collect()
}

fn to_view(s: &State, text: &str, at: usize) -> usize {
    text[..at].chars().map(|c| mask(s, c).len_utf8()).sum()
}

fn from_view(s: &State, text: &str, at: usize) -> usize {
    let mut seen = 0;
    for (i, c) in text.char_indices() {
        if seen >= at {
            return i;
        }
        seen += mask(s, c).len_utf8();
    }
    text.len()
}

fn word_start(s: &State, at: usize) -> usize {
    if s.secret { 0 } else { prev_word(&s.text, at) }
}

fn word_end(s: &State, at: usize) -> usize {
    if s.secret {
        s.text.len()
    } else {
        next_word(&s.text, at)
    }
}

fn layout_of(ui: &mut Ui, s: &State, text: &str) -> TextLayout {
    let (width, align) = if s.multiline {
        (s.view, s.style.align)
    } else {
        (TEXT_BOX, TextAlign::Left)
    };
    let (size, font) = (s.style.font_size, s.style.font);
    ui.text_layout(&displayed(s, text), size, width, align, font)
        .unwrap_or_default()
}

fn clean(text: &str, multiline: bool) -> String {
    text.replace("\r\n", "\n")
        .chars()
        .filter(|c| {
            if multiline {
                *c == '\n' || !c.is_control()
            } else {
                !c.is_control()
            }
        })
        .collect()
}

fn selection(s: &State) -> Option<(usize, usize)> {
    let anchor = s.anchor?;
    (anchor != s.caret).then(|| (anchor.min(s.caret), anchor.max(s.caret)))
}

fn delete_selection(s: &mut State) -> bool {
    let Some((from, to)) = selection(s) else {
        s.anchor = None;
        return false;
    };
    s.text.replace_range(from..to, "");
    s.caret = from;
    s.anchor = None;
    true
}

fn insert(s: &mut State, text: &str) {
    delete_selection(s);
    s.text.insert_str(s.caret, text);
    s.caret += text.len();
}

fn refresh(ui: &mut Ui, s: &mut State, ids: Ids) {
    let style = s.style;
    let line = style.font_size * 1.6;
    let (caret_w, caret_h) = (style.caret_width, style.caret_height);
    let text = shown(s);
    let layout = layout_of(ui, s, &text);

    let (cx, ctop, ch) = layout.caret(to_view(s, &text, s.caret + s.preedit.len()));
    let view = s.view;
    let follow = std::mem::take(&mut s.follow);
    if s.multiline {
        s.shift = 0.0;
        s.scroll = 0.0;
        let visible = (style.height - 2.0 * inset(s)).max(0.0);
        if follow {
            if ctop < s.scroll_y {
                s.scroll_y = ctop;
            }
            if ctop + ch > s.scroll_y + visible {
                s.scroll_y = ctop + ch - visible;
            }
        }
        s.scroll_y = s.scroll_y.clamp(0.0, (layout.height() - visible).max(0.0));
    } else {
        s.scroll_y = 0.0;
        let left = layout.left();
        let width = layout.width() - left;
        let max = (width - view + caret_w).max(0.0);
        if follow {
            if cx - left < s.scroll {
                s.scroll = cx - left;
            }
            if cx - left - s.scroll > view - caret_w {
                s.scroll = cx - left - view + caret_w;
            }
        }
        s.scroll = s.scroll.clamp(0.0, max);
        let factor = match style.align {
            TextAlign::Left if layout.is_rtl(0) => 1.0,
            TextAlign::Left => 0.0,
            TextAlign::Center => 0.5,
            TextAlign::Right => 1.0,
        };
        s.shift = (view - width - caret_w).max(0.0) * factor - left;
    }

    let (x, y) = (x_base(s), content_y(s));
    let multi = s.multiline;

    if let Some(l) = ui.text_mut(ids.text) {
        let visible = displayed(s, &text);
        if l.text.as_str() != visible {
            l.text = Arc::new(visible);
        }
        l.align = if multi { style.align } else { TextAlign::Left };
        l.geometry.width = Size::Px(if multi { view } else { TEXT_BOX });
        l.geometry.height = Size::Px(if multi { layout.height() + line } else { line });
        l.geometry.offset = Vec2::new(x, y);
        l.selection = s
            .anchor
            .filter(|_| s.preedit.is_empty())
            .map(|a| (to_view(s, &text, a), to_view(s, &text, s.caret)));
        l.selection_color = style.selection;
    }
    if let Some(l) = ui.text_mut(ids.hint) {
        l.visible = text.is_empty();
        l.align = style.align;
        l.geometry.width = Size::Px(view);
        l.geometry.height = Size::Px(if multi { style.height } else { line });
        l.geometry.offset = Vec2::new(0.0, y);
    }

    let caret_y = if multi {
        y + ctop + (ch - caret_h) / 2.0
    } else {
        (style.height - caret_h) / 2.0
    };
    if let Some(c) = ui.frame_mut(ids.caret) {
        c.geometry.offset = Vec2::new(x + cx, caret_y);
    }
    if let Some(origin) = ui.position_of(ids.root).filter(|_| s.focused) {
        ui.set_ime_area(
            Vec2::new(origin.x() + style.padding + x + cx, origin.y() + y + ctop),
            Vec2::new(caret_w, ch.max(caret_h)),
        );
    }
    s.typed = Instant::now();
    s.layout = layout;
}

fn prev_char(text: &str, at: usize) -> usize {
    text[..at]
        .graphemes(true)
        .next_back()
        .map_or(at, |g| at - g.len())
}

fn next_char(text: &str, at: usize) -> usize {
    text[at..]
        .graphemes(true)
        .next()
        .map_or(at, |g| at + g.len())
}

fn prev_word(text: &str, at: usize) -> usize {
    text[..at]
        .trim_end()
        .char_indices()
        .rev()
        .find(|(_, c)| c.is_whitespace())
        .map_or(0, |(i, c)| i + c.len_utf8())
}

fn next_word(text: &str, at: usize) -> usize {
    let tail = &text[at..];
    let rest = tail.trim_start();
    let word = rest.find(char::is_whitespace).unwrap_or(rest.len());
    at + tail.len() - rest.len() + word
}
