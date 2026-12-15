//! The text being edited: what is typed, where the caret is and what is selected. Positions are
//! byte indices.

use std::borrow::Cow;

use crate::unicode_segmentation::UnicodeSegmentation;

use crate::utils::{block_at, extend_words, word_at};

const MASK: char = '\u{2022}';

#[derive(Default)]
pub(super) struct Editor {
    pub text: String,
    pub caret: usize,
    pub anchor: Option<usize>,
    /// Being composed by the input method, shown at the caret.
    pub preedit: String,
    pub multiline: bool,
    pub secret: bool,
    /// What a double or triple click started on.
    word: (usize, usize),
}

impl Editor {
    pub fn new(multiline: bool, secret: bool) -> Self {
        Self {
            multiline,
            secret,
            ..Self::default()
        }
    }

    /// Without the characters this field cannot hold.
    fn clean(&self, text: &str) -> String {
        text.replace("\r\n", "\n")
            .chars()
            .filter(|&c| !c.is_control() || (self.multiline && c == '\n'))
            .collect()
    }

    pub fn set_text(&mut self, text: &str) {
        self.text = self.clean(text);
        self.caret = self.text.len();
        self.anchor = None;
    }

    /// Empties the field and returns what was in it.
    pub fn take(&mut self) -> String {
        self.caret = 0;
        self.anchor = None;
        std::mem::take(&mut self.text)
    }

    pub fn selection(&self) -> Option<(usize, usize)> {
        let anchor = self.anchor?;
        (anchor != self.caret).then(|| (anchor.min(self.caret), anchor.max(self.caret)))
    }

    pub fn select_all(&mut self) {
        self.anchor = Some(0);
        self.caret = self.text.len();
    }

    pub fn delete_selection(&mut self) -> bool {
        let selection = self.selection();
        self.anchor = None;
        let Some((from, to)) = selection else {
            return false;
        };
        self.text.replace_range(from..to, "");
        self.caret = from;
        true
    }

    /// Replaces the selection with what can be typed of `text`. Returns false if nothing can.
    pub fn insert(&mut self, text: &str) -> bool {
        let text = self.clean(text);
        if text.is_empty() {
            return false;
        }
        self.delete_selection();
        self.text.insert_str(self.caret, &text);
        self.caret += text.len();
        true
    }

    pub fn backspace(&mut self, word: bool) -> bool {
        if self.delete_selection() {
            return true;
        }
        let from = self.before(word);
        let changed = from < self.caret;
        if changed {
            self.text.replace_range(from..self.caret, "");
            self.caret = from;
        }
        changed
    }

    pub fn delete(&mut self, word: bool) -> bool {
        if self.delete_selection() {
            return true;
        }
        let to = self.after(word);
        let changed = to > self.caret;
        if changed {
            self.text.replace_range(self.caret..to, "");
        }
        changed
    }

    /// One character or word back. A secret field does not give away where its words are.
    pub fn before(&self, word: bool) -> usize {
        let head = &self.text[..self.caret];
        if !word {
            return head
                .graphemes(true)
                .next_back()
                .map_or(self.caret, |g| self.caret - g.len());
        }
        if self.secret {
            return 0;
        }
        head.trim_end()
            .char_indices()
            .rev()
            .find(|(_, c)| c.is_whitespace())
            .map_or(0, |(i, c)| i + c.len_utf8())
    }

    /// One character or word forward.
    pub fn after(&self, word: bool) -> usize {
        let tail = &self.text[self.caret..];
        if !word {
            return tail
                .graphemes(true)
                .next()
                .map_or(self.caret, |g| self.caret + g.len());
        }
        if self.secret {
            return self.text.len();
        }
        let rest = tail.trim_start();
        let word = rest.find(char::is_whitespace).unwrap_or(rest.len());
        self.caret + tail.len() - rest.len() + word
    }

    /// Moves the caret, growing the selection when `extend`.
    pub fn move_to(&mut self, to: usize, extend: bool) {
        self.anchor = extend.then(|| self.anchor.unwrap_or(self.caret));
        self.caret = to;
    }

    /// The mouse selecting at `at`: by character, by word after a double click, or by block after
    /// a triple click. Returns the click count that was applied.
    pub fn select_at(&mut self, at: usize, clicks: u8, start: bool) -> u8 {
        let clicks = if clicks == 2 && self.secret {
            3
        } else {
            clicks
        };
        let range = match clicks {
            2 => word_at(&self.text, at),
            3 if self.secret => (0, self.text.len()),
            3 => block_at(&self.text, at),
            _ => {
                if start {
                    self.anchor = Some(at);
                }
                self.caret = at;
                return clicks;
            }
        };
        if start {
            self.word = range;
        }
        let (anchor, caret) = extend_words(self.word, range);
        self.anchor = Some(anchor);
        self.caret = caret;
        clicks
    }

    /// The text with the composition in it.
    pub fn composed(&self) -> Cow<'_, str> {
        if self.preedit.is_empty() {
            Cow::Borrowed(&self.text)
        } else {
            let (head, tail) = self.text.split_at(self.caret);
            Cow::Owned([head, &self.preedit, tail].concat())
        }
    }

    fn mask(&self, c: char) -> char {
        if self.secret && c != '\n' { MASK } else { c }
    }

    /// What is drawn for `text`.
    pub fn masked<'a>(&self, text: &'a str) -> Cow<'a, str> {
        if self.secret {
            Cow::Owned(text.chars().map(|c| self.mask(c)).collect())
        } else {
            Cow::Borrowed(text)
        }
    }

    /// An index in `text` as an index in its masked form.
    pub fn to_view(&self, text: &str, at: usize) -> usize {
        text[..at].chars().map(|c| self.mask(c).len_utf8()).sum()
    }

    pub fn from_view(&self, text: &str, at: usize) -> usize {
        let mut seen = 0;
        for (i, c) in text.char_indices() {
            if seen >= at {
                return i;
            }
            seen += self.mask(c).len_utf8();
        }
        text.len()
    }
}
