//! Keyboard shortcuts of the whole window, see `Ui::on_shortcut`.

use std::fmt;

use winit::keyboard::{Key, ModifiersState, NamedKey};

/// A key with the modifiers held for it.
///
/// ```
/// # use yoru_core::input::{NamedKey, Shortcut};
/// let save = Shortcut::cmd('s');
/// let redo = Shortcut::cmd('z').shift();
/// let refresh = Shortcut::named(NamedKey::F5);
/// ```
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Shortcut {
    key: Pressed,
    command: bool,
    shift: bool,
    alt: bool,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Pressed {
    Character(char),
    Named(NamedKey),
}

impl Shortcut {
    const fn of(key: Pressed, command: bool) -> Self {
        Self {
            key,
            command,
            shift: false,
            alt: false,
        }
    }

    /// With Ctrl, or Command on macOS. The case of `key` does not matter.
    pub fn cmd(key: char) -> Self {
        Self::of(Pressed::Character(key.to_ascii_lowercase()), true)
    }

    /// A character alone. It does nothing while a field to type in has the focus.
    pub fn character(key: char) -> Self {
        Self::of(Pressed::Character(key.to_ascii_lowercase()), false)
    }

    /// A key such as F5 or Delete.
    pub const fn named(key: NamedKey) -> Self {
        Self::of(Pressed::Named(key), false)
    }

    /// With Ctrl, or Command on macOS, too.
    pub const fn with_cmd(mut self) -> Self {
        self.command = true;
        self
    }

    pub const fn shift(mut self) -> Self {
        self.shift = true;
        self
    }

    pub const fn alt(mut self) -> Self {
        self.alt = true;
        self
    }

    /// Whether this is what `key` with `modifiers` held is.
    pub fn matches(&self, key: &Key, modifiers: ModifiersState) -> bool {
        let (command, other) = if cfg!(target_os = "macos") {
            (modifiers.meta_key(), modifiers.control_key())
        } else {
            (modifiers.control_key(), modifiers.meta_key())
        };
        if other
            || command != self.command
            || (self.counts_shift() && modifiers.shift_key() != self.shift)
            || modifiers.alt_key() != self.alt
        {
            return false;
        }
        match (self.key, key) {
            (Pressed::Named(named), Key::Named(key)) => named == *key,
            (Pressed::Character(character), Key::Character(key)) => {
                let mut key = key.chars();
                key.next().map(|c| c.to_ascii_lowercase()) == Some(character)
                    && key.next().is_none()
            }
            _ => false,
        }
    }

    /// A sign such as `+` takes Shift on some layouts and not on others, so there it only counts
    /// if it was asked for.
    fn counts_shift(&self) -> bool {
        self.shift || !matches!(self.key, Pressed::Character(c) if !c.is_alphanumeric())
    }

    /// Whether a field to type in has its own use for these keys.
    pub(crate) fn edits_text(&self) -> bool {
        match self.key {
            Pressed::Character(c) if self.command => matches!(c, 'a' | 'c' | 'v' | 'x' | 'y' | 'z'),
            // AltGr and the like write characters too
            Pressed::Character(_) => true,
            Pressed::Named(key) => matches!(
                key,
                NamedKey::ArrowLeft
                    | NamedKey::ArrowRight
                    | NamedKey::ArrowUp
                    | NamedKey::ArrowDown
                    | NamedKey::Home
                    | NamedKey::End
                    | NamedKey::Backspace
                    | NamedKey::Delete
                    | NamedKey::Enter
                    | NamedKey::Tab
            ),
        }
    }
}

/// As a menu shows it: `Ctrl+Shift+Z`, or `⇧⌘Z` on macOS.
impl fmt::Display for Shortcut {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let mac = cfg!(target_os = "macos");
        let modifiers = if mac {
            [(self.alt, "⌥"), (self.shift, "⇧"), (self.command, "⌘")]
        } else {
            [
                (self.command, "Ctrl+"),
                (self.alt, "Alt+"),
                (self.shift, "Shift+"),
            ]
        };
        for (held, name) in modifiers {
            if held {
                f.write_str(name)?;
            }
        }
        match self.key {
            Pressed::Character(' ') => f.write_str("Space"),
            Pressed::Character(c) => write!(f, "{}", c.to_uppercase()),
            Pressed::Named(NamedKey::ArrowLeft) => f.write_str("←"),
            Pressed::Named(NamedKey::ArrowRight) => f.write_str("→"),
            Pressed::Named(NamedKey::ArrowUp) => f.write_str("↑"),
            Pressed::Named(NamedKey::ArrowDown) => f.write_str("↓"),
            Pressed::Named(NamedKey::Delete) => f.write_str("Del"),
            Pressed::Named(NamedKey::Escape) => f.write_str("Esc"),
            Pressed::Named(key) => write!(f, "{key:?}"),
        }
    }
}
