//! Connects a window to the screen reader of the system, with AccessKit. Nothing is built until
//! one is listening.

use std::sync::{
    Arc,
    atomic::{AtomicBool, Ordering},
    mpsc::{Receiver, Sender, channel},
};

use accesskit::{ActionHandler, ActionRequest, ActivationHandler, TreeUpdate};
use winit::{
    event_loop::EventLoopProxy,
    window::{Window, WindowId},
};

use crate::renderer::{input::access::Told, render_tree::RenderTree};

/// Where the adapters of all windows report to, from whatever thread they are called on.
pub(crate) struct Hub {
    send: Sender<(WindowId, Option<ActionRequest>)>,
    /// What a screen reader did. `None` is that it started to listen.
    pub asked: Receiver<(WindowId, Option<ActionRequest>)>,
    proxy: Option<EventLoopProxy>,
}

impl Hub {
    pub fn new(proxy: Option<EventLoopProxy>) -> Self {
        let (send, asked) = channel();
        Self { send, asked, proxy }
    }
}

#[derive(Clone)]
struct Handler {
    window: WindowId,
    send: Sender<(WindowId, Option<ActionRequest>)>,
    proxy: Option<EventLoopProxy>,
    /// The next update has to be the whole tree.
    fresh: Arc<AtomicBool>,
}

impl Handler {
    fn report(&self, asked: Option<ActionRequest>) {
        if self.send.send((self.window, asked)).is_ok()
            && let Some(proxy) = &self.proxy
        {
            proxy.wake_up();
        }
    }
}

impl ActivationHandler for Handler {
    fn request_initial_tree(&mut self) -> Option<TreeUpdate> {
        // the tree is on the UI thread, which sends it once it has drawn
        self.fresh.store(true, Ordering::Release);
        self.report(None);
        None
    }
}

impl ActionHandler for Handler {
    fn do_action(&mut self, request: ActionRequest) {
        self.report(Some(request));
    }
}

pub(crate) struct Adapter {
    system: system::Adapter,
    fresh: Arc<AtomicBool>,
    told: Told,
}

impl Adapter {
    /// On Windows the window must not have been shown yet.
    pub fn new(window: &dyn Window, hub: &Hub, id: WindowId) -> Option<Self> {
        let fresh = Arc::new(AtomicBool::new(false));
        let handler = Handler {
            window: id,
            send: hub.send.clone(),
            proxy: hub.proxy.clone(),
            fresh: fresh.clone(),
        };
        Some(Self {
            system: system::Adapter::new(window, handler)?,
            fresh,
            told: Told::new(),
        })
    }

    pub fn update(&mut self, tree: &RenderTree) {
        let (fresh, told) = (&self.fresh, &mut self.told);
        self.system.update(|| {
            if fresh.swap(false, Ordering::AcqRel) {
                told.clear();
            }
            tree.access_update(told)
        });
    }

    pub fn focused(&mut self, focused: bool) {
        self.system.focused(focused);
    }
}

#[cfg(target_os = "linux")]
mod system {
    use super::*;

    impl accesskit::DeactivationHandler for Handler {
        fn deactivate_accessibility(&mut self) {}
    }

    pub(super) struct Adapter(accesskit_unix::Adapter);

    impl Adapter {
        pub fn new(_: &dyn Window, handler: Handler) -> Option<Self> {
            Some(Self(accesskit_unix::Adapter::new(
                handler.clone(),
                handler.clone(),
                handler,
            )))
        }

        pub fn update(&mut self, tree: impl FnOnce() -> TreeUpdate) {
            self.0.update_if_active(tree);
        }

        pub fn focused(&mut self, focused: bool) {
            self.0.update_window_focus_state(focused);
        }
    }
}

#[cfg(windows)]
mod system {
    use super::*;
    use windows::Win32::Foundation::HWND;
    use winit::raw_window_handle::{HasWindowHandle, RawWindowHandle};

    pub(super) struct Adapter(accesskit_windows::SubclassingAdapter);

    impl Adapter {
        pub fn new(window: &dyn Window, handler: Handler) -> Option<Self> {
            let RawWindowHandle::Win32(handle) = window.window_handle().ok()?.as_raw() else {
                return None;
            };
            let handle = HWND(handle.hwnd.get() as *mut _);
            Some(Self(accesskit_windows::SubclassingAdapter::new(
                handle,
                handler.clone(),
                handler,
            )))
        }

        pub fn update(&mut self, tree: impl FnOnce() -> TreeUpdate) {
            if let Some(events) = self.0.update_if_active(tree) {
                events.raise();
            }
        }

        // the subclass sees the focus by itself
        pub fn focused(&mut self, _: bool) {}
    }
}

#[cfg(target_os = "macos")]
mod system {
    use super::*;
    use winit::raw_window_handle::{HasWindowHandle, RawWindowHandle};

    pub(super) struct Adapter(accesskit_macos::SubclassingAdapter);

    impl Adapter {
        pub fn new(window: &dyn Window, handler: Handler) -> Option<Self> {
            let RawWindowHandle::AppKit(handle) = window.window_handle().ok()?.as_raw() else {
                return None;
            };
            // SAFETY: the handle gives the view of `window`, which is alive here, and the adapter
            // retains it. Windows are only made on the main thread
            let adapter = unsafe {
                accesskit_macos::SubclassingAdapter::new(
                    handle.ns_view.as_ptr(),
                    handler.clone(),
                    handler,
                )
            };
            Some(Self(adapter))
        }

        pub fn update(&mut self, tree: impl FnOnce() -> TreeUpdate) {
            if let Some(events) = self.0.update_if_active(tree) {
                events.raise();
            }
        }

        pub fn focused(&mut self, focused: bool) {
            if let Some(events) = self.0.update_view_focus_state(focused) {
                events.raise();
            }
        }
    }
}
