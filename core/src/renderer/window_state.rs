//! What the tree knows of its window: size, scale, the mouse cursor and the input method.

use std::sync::Arc;

use winit::{
    dpi::{LogicalPosition, LogicalSize},
    monitor::Fullscreen,
    window::{
        ImeCapabilities, ImeEnableRequest, ImeHint, ImePurpose, ImeRequest, ImeRequestData, Theme,
        Window, WindowLevel,
    },
};

use crate::{
    utils::{Cursor, Vec2},
    window::WindowOptions,
};

pub struct WindowState {
    /// Kept for the input method and the mouse cursor.
    pub handle: Option<Arc<dyn Window>>,
    /// There has been a window. It may be gone again, as when hidden to the tray.
    pub opened: bool,
    /// Whether the system is light or dark, where it tells.
    pub theme: Option<Theme>,
    /// Fully covered by other windows. macOS gives no frame to draw then.
    pub occluded: bool,
    /// Asked to be hidden, see `Ui::set_window_visible`.
    pub hidden: bool,
    /// Closing it only hides it, see `Ui::set_run_in_background`.
    pub run_in_background: bool,
    /// The same, asked for with `Tray::run_in_background`, which goes away with the icon.
    #[cfg(feature = "tray")]
    pub tray_background: bool,
    /// Asked to show what is behind it, see `WindowOptions::transparent`.
    pub transparent: bool,
    /// In physical pixels. Everything else is in logical ones, see `size`.
    pub physical: [u32; 2],
    /// The logical size asked for, which `size` is until the window exists, and then the last
    /// size it had, for while it is minimized.
    pub asked: Vec2,
    /// Physical pixels per logical pixel: `user_scale` if there is one, else `display_scale`.
    pub scale: f32,
    /// What the display asks for, followed when the window moves to another display.
    pub display_scale: f32,
    /// Set with `Ui::set_scale_factor`, and kept over changes of the display.
    pub user_scale: Option<f32>,
    /// Asked for with `Ui::set_cursor`, shown where nothing under the mouse has its own.
    pub cursor: Cursor,
    /// The cursor of what is under the mouse, which wins over `cursor`.
    pub hover_cursor: Option<Cursor>,
    shown_cursor: Cursor,
    ime: Ime,
    pub wanted: Wanted,
}

/// What `Ui` asked of the window, kept so that a window that opens later gets it too. `None` was
/// never asked, and is left as the window was opened.
#[derive(Default)]
pub struct Wanted {
    pub title: Option<String>,
    pub fullscreen: Option<bool>,
    pub maximized: Option<bool>,
    pub resizable: Option<bool>,
    pub decorations: Option<bool>,
    pub level: Option<WindowLevel>,
    pub min_size: Option<Option<Vec2>>,
    pub max_size: Option<Option<Vec2>>,
}

impl Wanted {
    fn apply(&self, window: &dyn Window) {
        let logical = |size: Vec2| LogicalSize::new(size.x(), size.y()).into();
        if let Some(title) = &self.title {
            window.set_title(title);
        }
        if let Some(on) = self.fullscreen {
            window.set_fullscreen(on.then_some(Fullscreen::Borderless(None)));
        }
        if let Some(on) = self.maximized {
            window.set_maximized(on);
        }
        if let Some(on) = self.resizable {
            window.set_resizable(on);
        }
        if let Some(on) = self.decorations {
            window.set_decorations(on);
        }
        if let Some(level) = self.level {
            window.set_window_level(level);
        }
        if let Some(size) = self.min_size {
            window.set_min_surface_size(size.map(logical));
        }
        if let Some(size) = self.max_size {
            window.set_max_surface_size(size.map(logical));
        }
    }

    /// Takes what the user may have changed, before the window is let go.
    fn follow(&mut self, window: &dyn Window) {
        if let Some(on) = &mut self.fullscreen {
            *on = window.fullscreen().is_some();
        }
        if let Some(on) = &mut self.maximized {
            *on = window.is_maximized();
        }
    }
}

/// What the input method was told, kept so it can be enabled with the latest of it.
struct Ime {
    enabled: bool,
    purpose: ImePurpose,
    area: (Vec2, Vec2),
}

impl Default for WindowState {
    fn default() -> Self {
        Self {
            handle: None,
            opened: false,
            theme: None,
            occluded: false,
            hidden: false,
            run_in_background: false,
            #[cfg(feature = "tray")]
            tray_background: false,
            transparent: false,
            physical: [0, 0],
            asked: WindowOptions::DEFAULT_SIZE,
            scale: 1.0,
            display_scale: 1.0,
            user_scale: None,
            cursor: Cursor::Normal,
            hover_cursor: None,
            shown_cursor: Cursor::Normal,
            wanted: Wanted::default(),
            ime: Ime {
                enabled: false,
                purpose: ImePurpose::Normal,
                area: (Vec2::ZERO, Vec2::new(1.0, 1.0)),
            },
        }
    }
}

impl WindowState {
    pub fn size(&self) -> Vec2 {
        if self.physical.contains(&0) {
            return self.asked;
        }
        Vec2::new(self.physical[0] as f32, self.physical[1] as f32) / self.scale
    }

    fn ime_data(&self) -> ImeRequestData {
        let (pos, size) = self.ime.area;
        ImeRequestData::default()
            .with_hint_and_purpose(ImeHint::NONE, self.ime.purpose)
            .with_cursor_area(
                LogicalPosition::new(pos.x() as f64, pos.y() as f64).into(),
                LogicalSize::new(size.x().max(1.0) as f64, size.y().max(1.0) as f64).into(),
            )
    }

    /// Turns the input method on or off, which is on while a text field has the focus.
    pub fn ime_enabled(&mut self, on: bool) {
        let Some(window) = &self.handle else { return };
        if on == self.ime.enabled {
            return;
        }
        let request = if on {
            let caps = ImeCapabilities::new()
                .with_hint_and_purpose()
                .with_cursor_area();
            match ImeEnableRequest::new(caps, self.ime_data()) {
                Some(enable) => ImeRequest::Enable(enable),
                None => return,
            }
        } else {
            ImeRequest::Disable
        };
        if window.request_ime_update(request).is_ok() {
            self.ime.enabled = on;
        }
    }

    /// Drops the window, and with it its input method and cursor, which the next one has to be
    /// told again.
    pub fn close(&mut self) {
        if let Some(window) = &self.handle {
            self.wanted.follow(&**window);
        }
        self.handle = None;
        self.ime.enabled = false;
        self.shown_cursor = Cursor::Normal;
    }

    /// Where the input method shows its candidates, in logical pixels.
    pub fn ime_area(&mut self, pos: Vec2, size: Vec2) {
        if self.ime.area == (pos, size) {
            return;
        }
        self.ime.area = (pos, size);
        self.ime_update();
    }

    pub fn ime_purpose(&mut self, purpose: ImePurpose) {
        if self.ime.purpose == purpose {
            return;
        }
        self.ime.purpose = purpose;
        self.ime_update();
    }

    fn ime_update(&self) {
        if let (Some(window), true) = (&self.handle, self.ime.enabled) {
            window
                .request_ime_update(ImeRequest::Update(self.ime_data()))
                .ok();
        }
    }

    /// Gives a window that just opened what was asked of it before.
    pub fn apply_wanted(&self) {
        if let Some(window) = &self.handle {
            self.wanted.apply(&**window);
        }
    }

    pub fn apply_cursor(&mut self) {
        let wanted = self.hover_cursor.unwrap_or(self.cursor);
        if wanted == self.shown_cursor {
            return;
        }
        if let Some(window) = &self.handle {
            match wanted.icon() {
                Some(icon) => {
                    if self.shown_cursor == Cursor::Hidden {
                        window.set_cursor_visible(true);
                    }
                    window.set_cursor(winit::cursor::Cursor::Icon(icon));
                }
                None => window.set_cursor_visible(false),
            }
            self.shown_cursor = wanted;
        }
    }
}
