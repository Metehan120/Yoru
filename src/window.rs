//! `WindowId` and `WindowOptions`, for opening and addressing windows.

use std::sync::atomic::{AtomicU32, Ordering};

use crate::{Ui, renderer::render_tree::RenderTree, utils::Font, utils::Vec2};

/// Names a window of the app.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Default)]
pub struct WindowId(u32);

impl WindowId {
    /// The window `App` starts with. Closing it quits the app.
    pub const MAIN: Self = Self(0);

    pub(crate) fn next() -> Self {
        static NEXT: AtomicU32 = AtomicU32::new(1);
        Self(NEXT.fetch_add(1, Ordering::Relaxed))
    }

    /// Where the window's node generations start, so ids from another window do not match.
    pub(crate) fn generations(self) -> u32 {
        self.0 << 24
    }
}

/// How a new window looks. Sizes are in logical pixels.
#[derive(Clone)]
pub struct WindowOptions {
    pub title: String,
    /// `None` is `WindowOptions::DEFAULT_SIZE`.
    pub size: Option<Vec2>,
    pub min_size: Option<Vec2>,
    pub resizable: bool,
}

impl Default for WindowOptions {
    fn default() -> Self {
        Self {
            title: String::new(),
            size: None,
            min_size: None,
            resizable: true,
        }
    }
}

impl WindowOptions {
    /// The size a window asks for unless given one, and what `Ui::window_size` returns until
    /// the window exists.
    pub const DEFAULT_SIZE: Vec2 = Vec2::new(800.0, 600.0);

    /// The size the window asks for.
    pub fn asked_size(&self) -> Vec2 {
        self.size.unwrap_or(Self::DEFAULT_SIZE)
    }

    pub fn new(title: impl Into<String>) -> Self {
        Self {
            title: title.into(),
            ..Self::default()
        }
    }

    pub fn size(mut self, width: f32, height: f32) -> Self {
        self.size = Some(Vec2::new(width, height));
        self
    }

    pub fn min_size(mut self, width: f32, height: f32) -> Self {
        self.min_size = Some(Vec2::new(width, height));
        self
    }

    pub fn resizable(mut self, resizable: bool) -> Self {
        self.resizable = resizable;
        self
    }
}

/// What a window asks of the app, which owns all of them.
pub(crate) enum Request {
    Open(Box<RenderTree>, WindowOptions),
    Run(WindowId, Box<dyn FnOnce(&mut Ui)>),
    Close(WindowId),
    /// The window asks for the debug overlay on or off, which only a `DebugApp` has.
    Overlay(bool),
    Font(Vec<u8>),
    DefaultFont(Font),
}
