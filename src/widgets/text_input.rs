use std::{
    cell::RefCell,
    rc::Rc,
    sync::{
        Arc,
        atomic::{AtomicUsize, Ordering},
    },
    time::{Duration, Instant},
};

use winit::keyboard::{Key, NamedKey};

use crate::{
    Ui, Waker, clipboard,
    elements::{DragPhase, NodeId, TextEvent, frame::Frame, text::Label},
    utils::{Color, Size, TextAlign, Vec2},
};

const TEXT_BOX: f32 = 8192.0;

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
    pub fn text(&self) -> String {
        self.state.borrow().text.clone()
    }

    pub fn set_text(&self, ui: &mut Ui, text: &str) {
        let mut s = self.state.borrow_mut();
        s.text = text.chars().filter(|c| !c.is_control()).collect();
        s.caret = s.text.len();
        s.anchor = None;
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
        restyle(ui, &mut s, self.root, self.ids);
    }

    pub fn set_width(&self, ui: &mut Ui, width: f32) {
        let mut s = self.state.borrow_mut();
        s.width = width;
        restyle(ui, &mut s, self.root, self.ids);
    }

    pub fn set_at(&self, ui: &mut Ui, offset: Vec2) {
        if let Some(f) = ui.frame_mut(self.root) {
            f.geometry.offset = offset;
        }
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

fn restyle(ui: &mut Ui, s: &mut State, root: NodeId, ids: Ids) {
    let style = s.style;
    let line = style.font_size * 1.6;
    let at = Vec2::new(0.0, (style.height - line) / 2.0);
    s.view = s.width - 2.0 * style.padding;

    if let Some(f) = ui.frame_mut(root) {
        f.style.color = style.background;
        f.style.radius = style.radius as f32;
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
        l.align = style.align;
        l.geometry.height = Size::Px(line);
        l.geometry.offset = at;
    }
    if let Some(l) = ui.text_mut(ids.text) {
        l.style.color = style.text;
        l.style.font_size = style.font_size;
        l.geometry.height = Size::Px(line);
    }
    if let Some(c) = ui.frame_mut(ids.sel) {
        c.style.color = style.selection;
        c.geometry.height = Size::Px(style.caret_height);
    }
    if let Some(c) = ui.frame_mut(ids.caret) {
        c.style.color = style.caret;
        c.geometry.width = Size::Px(style.caret_width);
        c.geometry.height = Size::Px(style.caret_height);
    }
    refresh(ui, s, ids);
}

pub struct TextInput {
    width: f32,
    placeholder: String,
    at: Vec2,
    visible: bool,
    clear_on_submit: bool,
    style: TextInputStyle,
    on_change: Option<Callback>,
    on_submit: Option<Callback>,
}

struct State {
    style: TextInputStyle,
    width: f32,
    view: f32,
    text: String,
    caret: usize,
    anchor: Option<usize>,
    preedit: String,
    scroll: f32,
    shift: f32,
    focused: bool,
    shown: bool,
    typed: Instant,
}

#[derive(Clone, Copy)]
struct Ids {
    root: NodeId,
    clip: NodeId,
    sel: NodeId,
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
            visible: true,
            clear_on_submit: false,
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

    pub fn visible(mut self, visible: bool) -> Self {
        self.visible = visible;
        self
    }

    pub fn clear_on_submit(mut self, clear: bool) -> Self {
        self.clear_on_submit = clear;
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

    pub fn build(self, ui: &mut Ui, waker: &Waker) -> TextInputHandle {
        let field = ui.frame(self.frame());
        let TextInput {
            width,
            placeholder,
            clear_on_submit,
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
                let at = Vec2::new(0.0, (height - line) / 2.0);
                let sel = ui.frame(
                    Frame::new(Size::Px(0.0), Size::Px(style.caret_height), style.selection)
                        .at(Vec2::new(0.0, (height - style.caret_height) / 2.0))
                        .visible(false),
                );
                let hint = ui.text_label(
                    Label::new(
                        placeholder,
                        Size::Fill,
                        Size::Px(line),
                        font,
                        style.placeholder,
                    )
                    .align(style.align)
                    .at(at),
                );
                let text = ui.text_label(
                    Label::new(
                        String::new(),
                        Size::Px(TEXT_BOX),
                        Size::Px(line),
                        font,
                        style.text,
                    )
                    .at(at),
                );
                let caret = ui.frame(
                    Frame::new(
                        Size::Px(style.caret_width),
                        Size::Px(style.caret_height),
                        style.caret,
                    )
                    .at(Vec2::new(0.0, (height - style.caret_height) / 2.0))
                    .visible(false),
                );
                ids = Some(Ids {
                    root: field,
                    clip,
                    sel,
                    text,
                    hint,
                    caret,
                });
            });
        });
        let ids = ids.unwrap();

        let state = Rc::new(RefCell::new(State {
            style,
            width,
            view,
            text: String::new(),
            caret: 0,
            anchor: None,
            preedit: String::new(),
            scroll: 0.0,
            shift: 0.0,
            focused: false,
            shown: false,
            typed: Instant::now(),
        }));
        let epoch = Arc::new(AtomicUsize::new(0));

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

            match &event.logical_key {
                Key::Character(c) if cmd => match c.to_lowercase().as_str() {
                    "a" => {
                        s.anchor = Some(0);
                        s.caret = s.text.len();
                    }
                    "c" | "x" => {
                        if let Some((from, to)) = selection(&s) {
                            clipboard::set(&s.text[from..to]);
                            if c.eq_ignore_ascii_case("x") {
                                delete_selection(&mut s);
                                edited = true;
                            }
                        }
                    }
                    "v" => {
                        if let Some(pasted) = clipboard::get() {
                            let pasted: String =
                                pasted.chars().filter(|c| !c.is_control()).collect();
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
                            prev_word(&s.text, at)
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
                            next_word(&s.text, at)
                        } else {
                            next_char(&s.text, at)
                        };
                        if to > at {
                            s.text.replace_range(at..to, "");
                            edited = true;
                        }
                    }
                }
                Key::Named(
                    key @ (NamedKey::ArrowLeft
                    | NamedKey::ArrowRight
                    | NamedKey::Home
                    | NamedKey::End),
                ) => {
                    let range = selection(&s).filter(|_| !shift);
                    let to = match key {
                        NamedKey::ArrowLeft => match range {
                            Some((from, _)) => from,
                            None if word => prev_word(&s.text, at),
                            None => prev_char(&s.text, at),
                        },
                        NamedKey::ArrowRight => match range {
                            Some((_, to)) => to,
                            None if word => next_word(&s.text, at),
                            None => next_char(&s.text, at),
                        },
                        NamedKey::Home => 0,
                        _ => s.text.len(),
                    };
                    s.anchor = if shift { s.anchor.or(Some(at)) } else { None };
                    s.caret = to;
                }
                Key::Named(NamedKey::Enter) => submit = true,
                _ => {
                    if let Some(t) = event.text.as_ref().filter(|_| !cmd) {
                        let typed: String = t.chars().filter(|c| !c.is_control()).collect();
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
            match event {
                TextEvent::Preedit(text) => s.preedit = text.clone(),
                TextEvent::Commit(text) => {
                    s.preedit.clear();
                    let typed: String = text.chars().filter(|c| !c.is_control()).collect();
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
            let x = drag.cursor.x() - geometry.pos.x() - s.style.padding + s.scroll - s.shift;
            let font = s.style.font_size;
            if let Some(at) = ui.text_index_at(&s.text, font, x) {
                if start {
                    s.anchor = Some(at);
                }
                s.caret = at;
            }
            refresh(ui, &mut s, ids);
        });

        let (s, e, w) = (state.clone(), epoch.clone(), waker.clone());
        frame.set_on_focus(move |_, (style, _)| {
            let mut s = s.borrow_mut();
            style.border = s.style.focus_width;
            style.border_color = s.style.focus;
            let blink = s.style.blink;
            s.focused = true;
            s.typed = Instant::now();

            let mine = e.fetch_add(1, Ordering::SeqCst) + 1;
            let (e, w) = (e.clone(), w.clone());
            std::thread::spawn(move || {
                loop {
                    std::thread::sleep(blink);
                    if e.load(Ordering::SeqCst) != mine {
                        break;
                    }
                    w.request_redraw();
                }
            });
        });

        let (s, e) = (state.clone(), epoch);
        frame.set_on_blur(move |_, (style, _)| {
            let mut s = s.borrow_mut();
            style.border = s.style.border_width;
            style.border_color = s.style.border_color;
            s.focused = false;
            e.fetch_add(1, Ordering::SeqCst);
        });

        let blinking = state.clone();
        ui.on_update(field, move |ui, _| {
            let mut s = blinking.borrow_mut();
            let phase = s.typed.elapsed().as_millis() / s.style.blink.as_millis().max(1);
            let on = s.focused && phase % 2 == 0;
            if on != s.shown {
                s.shown = on;
                if let Some(c) = ui.frame_mut(ids.caret) {
                    c.visible = on;
                }
            }
        });
        handle
    }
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
    let font = s.style.font_size;
    let (caret_w, caret_h) = (s.style.caret_width, s.style.caret_height);

    // text being composed by an input method is shown at the caret, but is not part of the text yet
    let shown = if s.preedit.is_empty() {
        s.text.clone()
    } else {
        format!("{}{}{}", &s.text[..s.caret], s.preedit, &s.text[s.caret..])
    };
    let width = ui.text_width(&shown, font).unwrap_or(0.0);
    let at = ui
        .text_width(&shown[..s.caret + s.preedit.len()], font)
        .unwrap_or(0.0);

    let view = s.view;
    let max = (width - view + caret_w).max(0.0);
    if at < s.scroll {
        s.scroll = at;
    }
    if at - s.scroll > view - caret_w {
        s.scroll = at - view + caret_w;
    }
    s.scroll = s.scroll.clamp(0.0, max);
    let factor = match s.style.align {
        TextAlign::Left => 0.0,
        TextAlign::Center => 0.5,
        TextAlign::Right => 1.0,
    };
    s.shift = (view - width - caret_w).max(0.0) * factor;

    let y = (s.style.height - font * 1.6) / 2.0;
    if let Some(l) = ui.text_mut(ids.text) {
        if l.text.as_str() != shown {
            l.text = Arc::new(shown.clone());
        }
        l.geometry.offset = Vec2::new(s.shift - s.scroll, y);
    }
    if let Some(l) = ui.text_mut(ids.hint) {
        l.visible = shown.is_empty();
    }

    let range = selection(s).filter(|_| s.preedit.is_empty());
    let bounds = range.map(|(from, to)| {
        let a = ui.text_width(&s.text[..from], font).unwrap_or(0.0);
        let b = ui.text_width(&s.text[..to], font).unwrap_or(0.0);
        (a, b)
    });
    if let Some(f) = ui.frame_mut(ids.sel) {
        f.visible = bounds.is_some();
        if let Some((a, b)) = bounds {
            f.geometry.offset = Vec2::new(s.shift - s.scroll + a, (s.style.height - caret_h) / 2.0);
            f.geometry.width = Size::Px(b - a);
        }
    }

    let caret_x = s.shift + at - s.scroll;
    if let Some(c) = ui.frame_mut(ids.caret) {
        c.geometry.offset = Vec2::new(caret_x, (s.style.height - caret_h) / 2.0);
    }
    if let Some(origin) = ui.position_of(ids.root) {
        ui.set_ime_area(
            Vec2::new(
                origin.x() + s.style.padding + caret_x,
                origin.y() + (s.style.height - caret_h) / 2.0,
            ),
            Vec2::new(caret_w, caret_h),
        );
    }
    s.typed = Instant::now();
}

fn prev_char(text: &str, at: usize) -> usize {
    text[..at]
        .chars()
        .next_back()
        .map_or(at, |c| at - c.len_utf8())
}

fn next_char(text: &str, at: usize) -> usize {
    text[at..].chars().next().map_or(at, |c| at + c.len_utf8())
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
