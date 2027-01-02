//! `WindowId` and `WindowOptions`, for opening and addressing windows.

use std::sync::atomic::{AtomicU32, Ordering};

use winit::{
    icon::{Icon, RgbaIcon},
    window::WindowLevel,
};

use crate::{Ui, dnd::DragOut, renderer::render_tree::RenderTree, utils::Font, utils::Vec2};

/// Names a window of the app.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Default)]
pub struct WindowId(u32);

impl WindowId {
    /// The window `App` starts with. Closing it quits the app.
    pub const MAIN: Self = Self(0);

    pub fn next() -> Self {
        static NEXT: AtomicU32 = AtomicU32::new(1);
        Self(NEXT.fetch_add(1, Ordering::Relaxed))
    }

    /// Where the window's node generations start, so ids from another window do not match.
    pub fn generations(self) -> u32 {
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
    pub max_size: Option<Vec2>,
    pub resizable: bool,
    /// Whether it has the title bar and borders of the desktop.
    pub decorations: bool,
    /// Whether what is behind the window can show, see [`transparent`](Self::transparent).
    pub transparent: bool,
    pub blur: bool,
    /// The top left corner on the screen. `None` leaves it to the desktop.
    pub position: Option<Vec2>,
    pub maximized: bool,
    /// Borderless, on the current monitor.
    pub fullscreen: bool,
    pub level: WindowLevel,
    pub icon: Option<Icon>,
}

impl Default for WindowOptions {
    fn default() -> Self {
        Self {
            title: String::new(),
            size: None,
            min_size: None,
            max_size: None,
            resizable: true,
            decorations: true,
            transparent: false,
            blur: false,
            position: None,
            maximized: false,
            fullscreen: false,
            level: WindowLevel::Normal,
            icon: None,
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

    pub fn max_size(mut self, width: f32, height: f32) -> Self {
        self.max_size = Some(Vec2::new(width, height));
        self
    }

    /// Without them the app draws its own title bar, and moves the window with `Ui::drag_window`.
    pub fn decorations(mut self, decorations: bool) -> Self {
        self.decorations = decorations;
        self
    }

    /// Shows what is behind the window where `WindowColor::Background` is see-through, which it is
    /// altogether while no color is given for it. A theme with a white window has to be given a
    /// see-through one.
    ///
    /// Not everywhere: it takes a compositor, and a GPU backend that can present with alpha, which
    /// DirectX on Windows cannot. The window stays opaque where it cannot be done.
    ///
    /// ```
    /// # use yoru::{WindowOptions, utils::{Color, WindowColor}};
    /// # fn demo(ui: &mut yoru::Ui) {
    /// ui.open_window(WindowOptions::new("Panel").transparent(true).decorations(false), |ui| {
    ///     let _ = ui.set_color(WindowColor::Background, Color::rgba(0, 0, 0, 120));
    /// });
    /// # }
    /// ```
    pub fn transparent(mut self, transparent: bool) -> Self {
        self.transparent = transparent;
        self
    }

    /// Asks the compositor to blur what is behind a `transparent` window, which only some do.
    pub fn blur(mut self, blur: bool) -> Self {
        self.blur = blur;
        self
    }

    /// Where its top left corner goes on the screen. Wayland does not let a window choose.
    pub fn position(mut self, x: f32, y: f32) -> Self {
        self.position = Some(Vec2::new(x, y));
        self
    }

    pub fn maximized(mut self, maximized: bool) -> Self {
        self.maximized = maximized;
        self
    }

    pub fn fullscreen(mut self, fullscreen: bool) -> Self {
        self.fullscreen = fullscreen;
        self
    }

    /// Keeps it over or under the other windows. Wayland has no way to ask for that.
    pub fn level(mut self, level: WindowLevel) -> Self {
        self.level = level;
        self
    }

    /// `width` by `height` RGBA pixels. Ignored if `rgba` does not hold that many. Wayland and
    /// macOS take the icon from the app's `.desktop` file or bundle instead.
    pub fn icon(mut self, rgba: Vec<u8>, width: u32, height: u32) -> Self {
        self.icon = RgbaIcon::new(rgba, width, height).ok().map(Icon::from);
        self
    }
}

/// What a window asks of the app, which owns all of them.
pub enum Request {
    Open(Box<RenderTree>, WindowOptions),
    Run(WindowId, Box<dyn FnOnce(&mut Ui)>),
    Close(WindowId),
    /// Drags out to other apps, which takes the event loop.
    Drag(DragOut),
    /// The window asks for the debug overlay on or off, which only a `DebugApp` has.
    Overlay(bool),
    Font(Vec<u8>),
    DefaultFont(Font),
    /// Shows or hides the window.
    Visible(bool),
    /// Puts an icon in the tray, or takes the one there away.
    #[cfg(feature = "tray")]
    Tray(Option<Box<crate::tray::TraySpec>>),
}
