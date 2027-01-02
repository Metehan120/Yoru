//! An icon in the system tray, see `Ui::set_tray`.

use std::{
    error::Error,
    sync::{Arc, Mutex, Once},
};

use tray_icon::{
    MouseButton, MouseButtonState, TrayIcon, TrayIconBuilder, TrayIconEvent,
    menu::{Menu, MenuEvent, MenuItem, PredefinedMenuItem},
};

use crate::{Ui, app::Mailbox};

/// What the id of an item in the menu starts with, before its number.
const ITEM: &str = "yoru-tray-";

type OnClick = Box<dyn FnMut(&mut Ui)>;
type OnSelect = Box<dyn FnMut(&mut Ui, usize)>;
type OnError = Box<dyn FnMut(&mut Ui, &str)>;

pub(crate) enum Entry {
    Item { label: String, enabled: bool },
    Separator,
}

/// An icon beside the clock, with a menu. Give it to `Ui::set_tray`.
///
/// ```no_run
/// # use yoru_core::Tray;
/// # fn demo(ui: &mut yoru_core::Ui) -> Result<(), yoru_core::UiError> {
/// let orange = [255, 180, 84, 255].repeat(32 * 32);
/// ui.set_tray(
///     Tray::new(orange, 32, 32)
///         .tooltip("Player")
///         .item("Show")
///         .separator()
///         .item("Quit")
///         // closing the window leaves the app in the tray
///         .run_in_background()
///         .on_select(|ui, item| match item {
///             0 => ui.set_window_visible(true),
///             _ => ui.close(),
///         }),
/// )?;
/// # Ok(())
/// # }
/// ```
///
/// On Linux it is a StatusNotifierItem, which KDE, COSMIC and most panels show, and GNOME only with
/// an extension. Where nothing shows it, a hidden window can not be brought back, so keep that in
/// mind before hiding it.
pub struct Tray {
    pub(crate) rgba: Vec<u8>,
    pub(crate) width: u32,
    pub(crate) height: u32,
    pub(crate) tooltip: Option<String>,
    pub(crate) entries: Vec<Entry>,
    pub(crate) on_click: Option<OnClick>,
    pub(crate) on_select: Option<OnSelect>,
    pub(crate) on_error: Option<OnError>,
    pub(crate) background: bool,
}

impl Tray {
    /// `width` by `height` RGBA pixels, 32 by 32 is a good size.
    pub fn new(rgba: Vec<u8>, width: u32, height: u32) -> Self {
        Self {
            rgba,
            width,
            height,
            tooltip: None,
            entries: Vec::new(),
            on_click: None,
            on_select: None,
            on_error: None,
            background: false,
        }
    }

    /// Closing the window hides it and the app keeps running, until `Ui::close`. So have items to
    /// show it and to quit. This is the window that set the icon, and its `on_close` handlers are
    /// still asked first. If the icon could not be made, closing is as it was.
    pub fn run_in_background(mut self) -> Self {
        self.background = true;
        self
    }

    /// Shown where the pointer rests on the icon.
    pub fn tooltip(mut self, text: impl Into<String>) -> Self {
        self.tooltip = Some(text.into());
        self
    }

    pub fn item(mut self, label: impl Into<String>) -> Self {
        self.entries.push(Entry::Item {
            label: label.into(),
            enabled: true,
        });
        self
    }

    /// One that can not be picked.
    pub fn disabled_item(mut self, label: impl Into<String>) -> Self {
        self.entries.push(Entry::Item {
            label: label.into(),
            enabled: false,
        });
        self
    }

    pub fn separator(mut self) -> Self {
        self.entries.push(Entry::Separator);
        self
    }

    /// A left click on the icon. Not every Linux panel reports one, some open the menu instead, so
    /// have an item in the menu for the same.
    pub fn on_click(mut self, f: impl FnMut(&mut Ui) + 'static) -> Self {
        self.on_click = Some(Box::new(f));
        self
    }

    /// Called with the number of the item picked, counting from 0 without the separators.
    pub fn on_select(mut self, f: impl FnMut(&mut Ui, usize) + 'static) -> Self {
        self.on_select = Some(Box::new(f));
        self
    }

    /// Called with the system's reason if it would not take the icon. That is only known once the
    /// app runs, after `set_tray` returned. Without this it is written to standard error.
    pub fn on_error(mut self, f: impl FnMut(&mut Ui, &str) + 'static) -> Self {
        self.on_error = Some(Box::new(f));
        self
    }
}

/// What the user did with the icon.
pub(crate) enum TrayEvent {
    Click,
    Item(usize),
    /// The icon could not be made.
    Refused(String),
}

/// What the app builds the icon from, on the thread of its event loop.
pub struct TraySpec {
    pub(crate) icon: tray_icon::Icon,
    pub(crate) tooltip: Option<String>,
    pub(crate) entries: Vec<Entry>,
    pub(crate) events: Mailbox<TrayEvent>,
    pub(crate) background: bool,
}

/// The handlers of `tray-icon` can be set once in a process, so they send to whoever is here.
static EVENTS: Mutex<Option<Mailbox<TrayEvent>>> = Mutex::new(None);

fn send(event: TrayEvent) {
    if let Ok(to) = EVENTS.lock()
        && let Some(to) = &*to
    {
        // the window that asked for the icon is gone
        let _ = to.send(event);
    }
}

fn listen() {
    static ONCE: Once = Once::new();
    ONCE.call_once(|| {
        TrayIconEvent::set_event_handler(Some(|event| {
            if let TrayIconEvent::Click {
                button: MouseButton::Left,
                button_state: MouseButtonState::Up,
                ..
            } = event
            {
                send(TrayEvent::Click);
            }
        }));
        MenuEvent::set_event_handler(Some(Arc::new(|event: MenuEvent| {
            let item = event.id.0.strip_prefix(ITEM).and_then(|n| n.parse().ok());
            if let Some(item) = item {
                send(TrayEvent::Item(item));
            }
        })));
    });
}

impl TraySpec {
    /// Shows the icon, for as long as what is returned lives.
    pub(crate) fn show(self) -> Result<TrayIcon, Box<dyn Error>> {
        listen();
        if let Ok(mut to) = EVENTS.lock() {
            *to = Some(self.events);
        }
        let menu = Menu::new();
        let mut number = 0;
        for entry in self.entries {
            match entry {
                Entry::Item { label, enabled } => {
                    let id = format!("{ITEM}{number}");
                    menu.append(&MenuItem::with_id(id, label, enabled, None))?;
                    number += 1;
                }
                Entry::Separator => menu.append(&PredefinedMenuItem::separator())?,
            }
        }
        let mut tray = TrayIconBuilder::new()
            .with_icon(self.icon)
            .with_menu(Box::new(menu));
        if let Some(text) = self.tooltip {
            tray = tray.with_tooltip(text);
        }
        // a left click is the app's, where it can be told from the one for the menu
        tray = tray.with_menu_on_left_click(false);
        Ok(tray.build()?)
    }
}
