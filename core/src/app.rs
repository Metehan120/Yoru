//! `App`, which owns the windows and runs the event loop. It turns winit's events into the tree's
//! input, draws a frame when something asked for one, and sleeps otherwise.

use crate::{
    dnd::DragOut,
    gpu::{Gpu, Shared},
    gpu_config::WgpuConfig,
    raw_elements::{FileDrop, MouseKind, TextEvent, TouchpadKind},
    renderer::{render_tree::RenderTree, tasks::TaskId},
    ui::Ui,
    utils::{Font, Vec2},
    window::{Request, WindowId, WindowOptions},
};
use std::{
    cell::RefCell,
    error::Error,
    path::PathBuf,
    rc::Rc,
    sync::{
        Arc,
        mpsc::{Receiver, Sender, channel},
    },
    time::Instant,
};

use winit::{
    application::ApplicationHandler,
    data_transfer::TypeHint,
    dpi::LogicalSize,
    error::EventLoopError,
    event::{
        ButtonSource, ElementState, Ime, MouseButton, MouseScrollDelta, ScrollSource, TouchPhase,
        WindowEvent,
    },
    event_loop::{ActiveEventLoop, ControlFlow, DndAction, DragIcon, EventLoop, EventLoopProxy},
    keyboard::{Key, NamedKey},
    window::{Window, WindowAttributes},
};

/// The event loop, which winit only creates on the main thread unless told otherwise.
fn event_loop<const ANY_THREAD: bool>() -> Result<EventLoop, EventLoopError> {
    let mut builder = EventLoop::builder();
    if ANY_THREAD {
        allow_any_thread(&mut builder);
    }
    builder.build()
}

#[cfg(target_os = "linux")]
fn allow_any_thread(builder: &mut winit::event_loop::EventLoopBuilder) {
    // one setting for X11 and Wayland
    use winit::platform::wayland::EventLoopBuilderExtWayland;
    builder.with_any_thread(true);
}

#[cfg(windows)]
fn allow_any_thread(builder: &mut winit::event_loop::EventLoopBuilder) {
    use winit::platform::windows::EventLoopBuilderExtWindows;
    builder.with_any_thread(true);
}

/// macOS has no such setting: its loop is the main thread's.
#[cfg(not(any(target_os = "linux", windows)))]
fn allow_any_thread(_: &mut winit::event_loop::EventLoopBuilder) {}

#[cfg(all(
    feature = "accessibility",
    any(target_os = "linux", windows, target_os = "macos")
))]
use crate::screen_reader;

/// Pixels per line of a wheel that scrolls in lines.
const LINE_SCROLL: f32 = 40.0;

/// Asks for a frame from anywhere, including other threads. To get a result back from a thread,
/// see [`Ui::on_message`], which runs a handler on the UI thread for each message sent to it.
#[derive(Clone)]
pub struct Waker {
    proxy: Option<EventLoopProxy>,
    /// The tasks to wake, read by the event loop when it wakes up.
    ready: Sender<TaskId>,
}

impl Default for Waker {
    /// One that wakes nothing, for a tree without an app.
    fn default() -> Self {
        Self {
            proxy: None,
            ready: channel().0,
        }
    }
}

impl Waker {
    /// One without an event loop, and what it wakes.
    #[cfg(any(test, feature = "headless"))]
    pub fn detached() -> (Self, Receiver<TaskId>) {
        let (ready, woken) = channel();
        (Self { proxy: None, ready }, woken)
    }

    /// Does nothing once the app has quit.
    pub fn request_redraw(&self) {
        if let Some(proxy) = &self.proxy {
            proxy.wake_up();
        }
    }

    /// Wakes the app and makes `task`, made by `Ui::on_message`, run on the UI thread. Does
    /// nothing once the app has quit.
    pub fn wake_task(&self, task: TaskId) {
        if self.ready.send(task).is_ok() {
            self.request_redraw();
        }
    }
}

/// Sends messages to the handler of `Ui::on_message` from anywhere, including other threads. The
/// handler runs on the UI thread, in the order the messages were sent.
pub struct Mailbox<M> {
    messages: Sender<M>,
    waker: Waker,
    task: TaskId,
}

impl<M> Clone for Mailbox<M> {
    fn clone(&self) -> Self {
        Self {
            messages: self.messages.clone(),
            waker: self.waker.clone(),
            task: self.task,
        }
    }
}

impl<M> Mailbox<M> {
    pub(crate) fn new(messages: Sender<M>, waker: Waker, task: TaskId) -> Self {
        Self {
            messages,
            waker,
            task,
        }
    }

    /// Queues `message` and wakes the window. Gives the message back if the handler is gone, which
    /// is a sign for a thread to stop.
    pub fn send(&self, message: M) -> Result<(), M> {
        self.messages.send(message).map_err(|error| error.0)?;
        self.waker.wake_task(self.task);
        Ok(())
    }

    /// The task of the handler, for `Ui::cancel`.
    pub fn task(&self) -> TaskId {
        self.task
    }
}

struct Screen {
    /// Before `tree`, so it is dropped while the window it is hooked into is still there.
    #[cfg(all(
        feature = "accessibility",
        any(target_os = "linux", windows, target_os = "macos")
    ))]
    reader: Option<screen_reader::Adapter>,
    tree: Box<RenderTree>,
    /// Whether the debug overlay is on, which only a `DebugApp` ever sets.
    overlay: bool,
    options: WindowOptions,
    cursor: Vec2,
    /// The files of the drag over the window, read when it entered.
    dragged: Vec<PathBuf>,
}

impl Screen {
    fn new(tree: Box<RenderTree>, options: WindowOptions) -> Self {
        Self {
            tree,
            overlay: false,
            options,
            cursor: Vec2::ZERO,
            dragged: Vec::new(),
            #[cfg(all(
                feature = "accessibility",
                any(target_os = "linux", windows, target_os = "macos")
            ))]
            reader: None,
        }
    }

    fn request_redraw(&self) {
        if let Some(window) = &self.tree.window.handle {
            window.request_redraw();
        }
    }

    #[cfg(all(
        feature = "accessibility",
        any(target_os = "linux", windows, target_os = "macos")
    ))]
    fn is(&self, id: winit::window::WindowId) -> bool {
        self.tree
            .window
            .handle
            .as_ref()
            .is_some_and(|w| w.id() == id)
    }

    /// Gives a screen reader what was just drawn, if one is listening.
    #[cfg(all(
        feature = "accessibility",
        any(target_os = "linux", windows, target_os = "macos")
    ))]
    fn tell_reader(&mut self) {
        if let Some(reader) = &mut self.reader {
            reader.update(&self.tree);
        }
    }

    /// Hands a drag over to the desktop, which takes the pointer with it.
    fn start_drag(&mut self, el: &dyn ActiveEventLoop, mut drag: DragOut) {
        let on_end = drag.on_end.take();
        let icon = drag.icon.take().map(DragIcon::from);
        // let go of before it could start
        let held = self.tree.input.held.contains(&MouseButton::Left);
        let started = self
            .tree
            .window
            .handle
            .as_ref()
            .filter(|_| held)
            .and_then(|w| {
                el.start_drag(w.id(), drag.send_data(), &[DndAction::Copy], icon)
                    .ok()
            });
        match started {
            Some(id) => {
                self.tree.outgoing = on_end.map(|f| (id, f));
                // the release goes to the desktop
                self.tree.drop_mouse();
            }
            None => {
                if let Some(f) = on_end {
                    f(&mut self.tree.ui(), false);
                }
            }
        }
        self.request_redraw();
    }

    /// Closes the OS window and keeps the UI, until `open` makes another.
    fn hide(&mut self) {
        let Some(window) = self.tree.window.handle.clone() else {
            return;
        };
        // how it is now, for when it is back
        let scale = window.scale_factor();
        let size = window.surface_size().to_logical::<f32>(scale);
        self.options.title = window.title();
        self.options.maximized = window.is_maximized();
        if !self.options.maximized && size.width > 0.0 && size.height > 0.0 {
            self.options.size = Some(Vec2::new(size.width, size.height));
        }
        if let Ok(at) = window.outer_position() {
            let at = at.to_logical::<f32>(scale);
            self.options.position = Some(Vec2::new(at.x, at.y));
        }
        #[cfg(all(
            feature = "accessibility",
            any(target_os = "linux", windows, target_os = "macos")
        ))]
        {
            self.reader = None;
        }
        self.cursor = Vec2::splat(-1.0);
        self.tree.close_window_surface();
    }

    /// Creates the OS window, if there is none yet.
    fn open(
        &mut self,
        el: &dyn ActiveEventLoop,
        wgpu: &WgpuConfig,
        shared: Option<&Shared>,
        app_id: &str,
        #[cfg(all(
            feature = "accessibility",
            any(target_os = "linux", windows, target_os = "macos")
        ))]
        hub: &screen_reader::Hub,
    ) -> Result<(), Box<dyn Error>> {
        if self.tree.window.handle.is_some() {
            return Ok(());
        }

        let options = &self.options;
        let logical = |size: Vec2| LogicalSize::new(size.x(), size.y());
        let mut attributes = WindowAttributes::default()
            .with_title(options.title.clone())
            .with_resizable(options.resizable)
            .with_decorations(options.decorations)
            .with_transparent(options.transparent)
            .with_blur(options.blur)
            .with_maximized(options.maximized)
            .with_window_level(options.level)
            .with_window_icon(options.icon.clone())
            .with_fullscreen(
                options
                    .fullscreen
                    .then_some(winit::monitor::Fullscreen::Borderless(None)),
            );
        if let Some(size) = options.max_size {
            attributes = attributes.with_max_surface_size(logical(size));
        }
        if let Some(at) = options.position {
            let at = winit::dpi::LogicalPosition::new(at.x(), at.y());
            attributes = attributes.with_position(at);
        }
        self.tree.window.transparent = options.transparent;
        // always given, so the size `Ui::window_size` reported before the window existed holds
        attributes = attributes.with_surface_size(logical(options.asked_size()));
        if let Some(size) = options.min_size {
            attributes = attributes.with_min_surface_size(logical(size));
        }
        // what the desktop groups windows by, and matches a `.desktop` file against
        #[cfg(not(target_os = "linux"))]
        let _ = app_id;
        #[cfg(target_os = "linux")]
        {
            use winit::platform::{
                wayland::{ActiveEventLoopExtWayland, WindowAttributesWayland},
                x11::WindowAttributesX11,
            };
            attributes = if el.is_wayland() {
                attributes.with_platform_attributes(Box::new(
                    WindowAttributesWayland::default().with_name(app_id, app_id),
                ))
            } else {
                attributes.with_platform_attributes(Box::new(
                    WindowAttributesX11::default().with_name(app_id, app_id),
                ))
            };
        }
        // the adapter of Windows has to be there before the window is first shown
        #[cfg(all(windows, feature = "accessibility"))]
        {
            attributes = attributes.with_visible(false);
        }
        let window: Arc<dyn Window> = Arc::from(el.create_window(attributes)?);
        #[cfg(all(
            feature = "accessibility",
            any(target_os = "linux", windows, target_os = "macos")
        ))]
        {
            self.reader = screen_reader::Adapter::new(&*window, hub, window.id());
        }
        #[cfg(all(windows, feature = "accessibility"))]
        window.set_visible(true);
        window.request_redraw();

        self.tree.run(window, wgpu, shared)
    }
}

/// The event loop and its windows. Configure it, build the main window in `setup`, then `run`.
///
/// ```no_run
/// use yoru::{App, widgets::Text};
///
/// let mut app = App::new()
///     .set_app_title("Hello")
///     .set_window_size(800.0, 600.0);
/// app.setup(|ui| {
///     Text::new("Hello").build(ui);
/// });
/// app.run().unwrap();
/// ```
pub struct App<const DEBUG: bool = false> {
    /// The main window is first and stays until the app quits.
    screens: Vec<Screen>,
    app_id: Option<String>,
    /// Loaded fonts, for windows opened later.
    fonts: Vec<Vec<u8>>,
    default_font: Option<Font>,
    el: Option<Result<EventLoop, EventLoopError>>,
    proxy: Option<EventLoopProxy>,
    /// The tasks that `Waker::wake_task` asked for.
    ready: Receiver<TaskId>,
    waker: Waker,
    wgpu: WgpuConfig,
    error: Option<Box<dyn Error>>,
    /// The icon in the tray, and the window that asked for it.
    #[cfg(feature = "tray")]
    tray: Option<(WindowId, tray_icon::TrayIcon)>,
    #[cfg(all(
        feature = "accessibility",
        any(target_os = "linux", windows, target_os = "macos")
    ))]
    hub: screen_reader::Hub,
}

/// An `App` with the debug overlay, which F12 or `Ui::set_debug_overlay` turns on. Whether it is
/// there is decided when the app is compiled, by the `DEBUG` of `App<DEBUG>`: an `App` has none
/// of its code, and a `DebugApp` is otherwise the same.
///
/// ```no_run
/// use yoru::{DebugApp, widgets::Text};
///
/// let mut app = DebugApp::debug();
/// app.setup(|ui| {
///     Text::new("press F12").build(ui);
/// });
/// app.run().unwrap();
/// ```
pub type DebugApp = App<true>;

impl Default for App {
    fn default() -> Self {
        Self::new()
    }
}

impl App {
    pub fn new() -> Self {
        Self::build::<false>()
    }

    /// `App::new` for a thread that is not the main one, which winit refuses otherwise. For tests,
    /// which `cargo test` runs on worker threads: `setup` can build the tree, and `Ui::debug_tree`
    /// and `Ui::debug_at` can read it: what each node is, asked for and listens to. Nothing is
    /// drawn without a window, so no layout runs, and every box is at 0, 0 with no size. It needs
    /// a display to connect to, and `run` does not work off the main thread on macOS.
    ///
    /// ```no_run
    /// # use yoru::{App, widgets::Text};
    /// let mut app = App::new_any_thread();
    /// app.setup(|ui| {
    ///     Text::new("hello").build(ui);
    ///     assert!(ui.debug_tree().contains("hello"));
    /// });
    /// ```
    pub fn new_any_thread() -> Self {
        Self::build::<true>()
    }

    /// This app as a `DebugApp`, with everything set on it so far: the title, window size, fonts
    /// and what `setup` built.
    ///
    /// ```no_run
    /// use yoru::{App, widgets::Text};
    ///
    /// let mut app = App::new().set_app_title("Notes");
    /// app.setup(|ui| {
    ///     Text::new("hello").build(ui);
    /// });
    /// let mut app = app.get_as_debug_overlay();
    /// app.run().unwrap();
    /// ```
    pub fn get_as_debug_overlay(self) -> DebugApp {
        App {
            screens: self.screens,
            #[cfg(feature = "tray")]
            tray: self.tray,
            app_id: self.app_id,
            fonts: self.fonts,
            default_font: self.default_font,
            el: self.el,
            proxy: self.proxy,
            ready: self.ready,
            waker: self.waker,
            wgpu: self.wgpu,
            error: self.error,
            #[cfg(all(
                feature = "accessibility",
                any(target_os = "linux", windows, target_os = "macos")
            ))]
            hub: self.hub,
        }
    }
}

impl DebugApp {
    pub fn debug() -> Self {
        Self::build::<false>()
    }

    /// `debug` for a thread that is not the main one, see `App::new_any_thread`.
    pub fn debug_any_thread() -> Self {
        Self::build::<true>()
    }
}

impl<const DEBUG: bool> App<DEBUG> {
    fn build<const ANY_THREAD: bool>() -> Self {
        // a failure is kept for `run` to return
        let el = event_loop::<ANY_THREAD>();
        let proxy = el.as_ref().ok().map(EventLoop::create_proxy);
        let (ready_tx, ready) = channel();
        let waker = Waker {
            proxy: proxy.clone(),
            ready: ready_tx,
        };
        let mut main = Screen::new(Box::default(), WindowOptions::default());
        main.tree.waker = waker.clone();

        Self {
            #[cfg(all(
                feature = "accessibility",
                any(target_os = "linux", windows, target_os = "macos")
            ))]
            hub: screen_reader::Hub::new(proxy.clone()),
            screens: vec![main],
            #[cfg(feature = "tray")]
            tray: None,
            app_id: None,
            fonts: Vec::new(),
            default_font: None,
            el: Some(el),
            proxy,
            ready,
            waker,
            wgpu: WgpuConfig::LOW_LATENCY,
            error: None,
        }
    }

    /// Present mode, frame latency and memory use. `LOW_LATENCY` unless set.
    pub fn with_wgpu_config(mut self, wgpu: WgpuConfig) -> Self {
        self.wgpu = wgpu;
        self
    }

    /// The title of the main window.
    pub fn set_app_title(mut self, title: impl Into<String>) -> Self {
        self.screens[0].options.title = title.into();
        self
    }

    /// Names the app to the desktop, for its taskbar entry. The title unless set. A `.desktop`
    /// file of the same name gives it an icon.
    pub fn set_app_id(mut self, id: impl Into<String>) -> Self {
        self.app_id = Some(id.into());
        self
    }

    fn app_id(&self) -> String {
        let title = &self.screens[0].options.title;
        self.app_id.clone().unwrap_or_else(|| title.clone())
    }

    pub fn set_window_size(mut self, width: f32, height: f32) -> Self {
        self.screens[0].options.size = Some(Vec2::new(width, height));
        self.screens[0].tree.window.asked = Vec2::new(width, height);
        self
    }

    pub fn set_min_window_size(mut self, width: f32, height: f32) -> Self {
        self.screens[0].options.min_size = Some(Vec2::new(width, height));
        self
    }

    pub fn set_resizable(mut self, resizable: bool) -> Self {
        self.screens[0].options.resizable = resizable;
        self
    }

    /// All that the main window is opened with, in place of what was set before. An empty title
    /// keeps the one there was.
    pub fn set_window_options(mut self, mut options: WindowOptions) -> Self {
        let main = &mut self.screens[0];
        if options.title.is_empty() {
            options.title = std::mem::take(&mut main.options.title);
        }
        main.tree.window.asked = options.asked_size();
        main.options = options;
        self
    }

    /// Asks for a frame of every window.
    pub fn request_redraw(&mut self) {
        self.screens.iter().for_each(Screen::request_redraw);
    }

    /// Builds the main window.
    pub fn setup<F>(&mut self, f: F)
    where
        F: FnOnce(&mut Ui),
    {
        f(&mut self.screens[0].tree.ui());
    }

    /// [`App::setup`] with state for the handlers to share. For state the window can keep, see
    /// [`Ui::add_state`], which needs no `Rc`. `state` is moved into an
    /// `Rc<RefCell<T>>` and handed to `f`; clone it once for each handler that needs it. It lives as
    /// long as the last handler holding it.
    ///
    /// Release a borrow before calling anything that runs a handler borrowing the same state, or the
    /// `RefCell` panics.
    ///
    /// ```no_run
    /// use yoru::{App, widgets::Button};
    ///
    /// let mut app = App::new();
    /// app.setup_with(0, |ui, count| {
    ///     Button::new("Count", 120.0, 40.0)
    ///         .on_click(move |_| *count.borrow_mut() += 1)
    ///         .build(ui);
    /// });
    /// app.run().unwrap();
    /// ```
    pub fn setup_with<T, F>(&mut self, state: T, f: F)
    where
        F: FnOnce(&mut Ui, Rc<RefCell<T>>),
    {
        f(&mut self.screens[0].tree.ui(), Rc::new(RefCell::new(state)));
    }

    /// For threads that have something to show. When what they have is a result for a handler to
    /// apply, [`Ui::on_message`] sends it and wakes the window in one call.
    ///
    /// ```no_run
    /// # use std::{sync::mpsc, thread};
    /// # use yoru::{App, widgets::Text};
    /// let mut app = App::new();
    /// let waker = app.waker();
    /// let (send, receive) = mpsc::channel::<String>();
    /// thread::spawn(move || {
    ///     send.send("done".to_string()).ok();
    ///     waker.request_redraw();
    /// });
    ///
    /// app.setup(|ui| {
    ///     let status = Text::new("working").build(ui);
    ///     ui.add_on_draw(move |ui| {
    ///         if let Ok(message) = receive.try_recv() {
    ///             status.set_text(ui, &message);
    ///         }
    ///     });
    /// });
    /// ```
    pub fn waker(&self) -> Waker {
        self.waker.clone()
    }

    /// Runs until the main window closes. A missing display or GPU is returned as an error. It can only
    /// be called once.
    pub fn run(&mut self) -> Result<(), Box<dyn Error>> {
        let el = self.el.take().ok_or("run() called twice")??;
        el.set_control_flow(ControlFlow::Wait);
        let mut el = el;
        el.run_on_demand_ext()
            .ok_or("this platform cannot run the loop on demand")?
            .run_app_on_demand(self)?;
        #[cfg(feature = "tray")]
        {
            self.tray = None;
        }
        #[cfg(feature = "profile")]
        crate::renderer::profile::print();
        match self.error.take() {
            Some(error) => Err(error),
            None => Ok(()),
        }
    }

    fn open(&mut self, el: &dyn ActiveEventLoop, mut screen: Screen) -> Result<(), Box<dyn Error>> {
        let shared = self.screens.first().and_then(|main| main.tree.gpu.as_ref());
        let shared = shared.map(Gpu::shared);
        let app_id = self.app_id();
        screen.open(
            el,
            &self.wgpu,
            shared.as_ref(),
            &app_id,
            #[cfg(all(
                feature = "accessibility",
                any(target_os = "linux", windows, target_os = "macos")
            ))]
            &self.hub,
        )?;
        self.screens.push(screen);
        Ok(())
    }

    fn fail(&mut self, el: &dyn ActiveEventLoop, error: Box<dyn Error>) {
        self.error = Some(error);
        el.exit();
    }

    /// Does what the windows asked for. What that asks for in turn waits for the next pass.
    fn serve(&mut self, el: &dyn ActiveEventLoop) {
        let requests: Vec<(WindowId, Request)> = self
            .screens
            .iter_mut()
            .flat_map(|screen| {
                let from = screen.tree.id;
                screen.tree.requests.drain(..).map(move |r| (from, r))
            })
            .collect();

        for (from, request) in requests {
            match request {
                Request::Open(mut tree, options) => {
                    // a message sent before now woke nobody, as the window was not in `screens`
                    tree.tasks.wake_all(Instant::now());
                    tree.new_fonts.extend(self.fonts.iter().cloned());
                    tree.new_default_font = tree.new_default_font.or(self.default_font);
                    if let Err(error) = self.open(el, Screen::new(tree, options)) {
                        return self.fail(el, error);
                    }
                }
                Request::Run(id, f) => {
                    if let Some(screen) = self.screens.iter_mut().find(|s| s.tree.id == id) {
                        f(&mut screen.tree.ui());
                        if screen.tree.nodes.is_dirty() {
                            screen.request_redraw();
                        }
                    }
                }
                Request::Overlay(on) => {
                    let screen = self.screens.iter_mut().find(|s| s.tree.id == from);
                    if let Some(screen) = screen.filter(|s| DEBUG && s.overlay != on) {
                        screen.overlay = on;
                        screen.tree.scene.fresh = true;
                        screen.request_redraw();
                    }
                }
                Request::Drag(drag) => {
                    if let Some(screen) = self.screens.iter_mut().find(|s| s.tree.id == from) {
                        screen.start_drag(el, drag);
                    }
                }
                Request::Visible(visible) => {
                    let app_id = self.app_id();
                    let Some(screen) = self.screens.iter_mut().find(|s| s.tree.id == from) else {
                        continue;
                    };
                    if !visible {
                        screen.hide();
                    } else if let Some(window) = &screen.tree.window.handle {
                        window.set_minimized(false);
                        window.focus_window();
                    } else {
                        let opened = screen.open(
                            el,
                            &self.wgpu,
                            None,
                            &app_id,
                            #[cfg(all(
                                feature = "accessibility",
                                any(target_os = "linux", windows, target_os = "macos")
                            ))]
                            &self.hub,
                        );
                        if let Err(error) = opened {
                            return self.fail(el, error);
                        }
                    }
                }
                #[cfg(feature = "tray")]
                Request::Tray(spec) => {
                    // the old one first, or both would show for a moment
                    self.tray = None;
                    for screen in &mut self.screens {
                        screen.tree.window.tray_background = false;
                    }
                    if let Some(spec) = spec {
                        let background = spec.background;
                        let events = spec.events.clone();
                        match spec.show() {
                            Ok(icon) => {
                                self.tray = Some((from, icon));
                                // only with an icon there to bring the window back
                                let owner = self.screens.iter_mut().find(|s| s.tree.id == from);
                                if let Some(screen) = owner {
                                    screen.tree.window.tray_background = background;
                                }
                            }
                            Err(error) => {
                                // the window that asked is gone if this is not taken
                                let _ =
                                    events.send(crate::tray::TrayEvent::Refused(error.to_string()));
                            }
                        }
                    }
                }
                Request::Close(id) => {
                    if let Some(screen) = self.screens.iter_mut().find(|s| s.tree.id == id) {
                        screen.tree.quit = true;
                    }
                }
                Request::Font(data) => {
                    for screen in self.screens.iter_mut().filter(|s| s.tree.id != from) {
                        screen.tree.new_fonts.push(data.clone());
                        screen.tree.apply_fonts();
                        screen.request_redraw();
                    }
                    self.fonts.push(data);
                }
                Request::DefaultFont(font) => {
                    for screen in self.screens.iter_mut().filter(|s| s.tree.id != from) {
                        screen.tree.new_default_font = Some(font);
                        screen.tree.apply_fonts();
                        screen.request_redraw();
                    }
                    self.default_font = Some(font);
                }
            }
        }
    }
}

impl<const DEBUG: bool> ApplicationHandler for App<DEBUG> {
    fn can_create_surfaces(&mut self, el: &dyn ActiveEventLoop) {
        let app_id = self.app_id();
        let opened = self.screens[0].open(
            el,
            &self.wgpu,
            None,
            &app_id,
            #[cfg(all(
                feature = "accessibility",
                any(target_os = "linux", windows, target_os = "macos")
            ))]
            &self.hub,
        );
        if let Err(error) = opened {
            self.fail(el, error);
        }
    }

    fn proxy_wake_up(&mut self, _: &dyn ActiveEventLoop) {
        // the tasks run in `about_to_wait`, which comes next
        while let Ok(task) = self.ready.try_recv() {
            self.screens
                .iter_mut()
                .any(|s| s.tree.tasks.wake(task, Instant::now()));
        }
        #[cfg(all(
            feature = "accessibility",
            any(target_os = "linux", windows, target_os = "macos")
        ))]
        while let Ok((window, asked)) = self.hub.asked.try_recv() {
            let screen = self.screens.iter_mut().find(|s| s.is(window));
            if let Some((screen, request)) = screen.zip(asked) {
                screen.tree.access_action(&request);
            }
            // every window is drawn below, and the tree is sent after that
        }
        self.request_redraw();
    }

    fn about_to_wait(&mut self, el: &dyn ActiveEventLoop) {
        let now = Instant::now();
        for screen in &mut self.screens {
            let ran = screen.tree.run_tasks(now);
            if screen.tree.follow_global_colors() || ran && screen.tree.nodes.is_dirty() {
                screen.request_redraw();
            }
        }
        self.serve(el);
        for screen in self
            .screens
            .iter()
            .filter(|s| !s.tree.animations.is_empty() || s.tree.input.touchpad.gliding())
            .filter(|s| !s.tree.window.occluded)
        {
            screen.request_redraw();
        }

        if self.screens[0].tree.quit {
            el.exit();
        }
        // a closing window is kept until its last requests are served
        self.screens
            .retain(|s| s.tree.id == WindowId::MAIN || !s.tree.quit || !s.tree.requests.is_empty());
        #[cfg(feature = "tray")]
        if let Some((owner, _)) = &self.tray
            && !self.screens.iter().any(|s| s.tree.id == *owner)
        {
            self.tray = None;
        }

        let pending = self.screens.iter().any(|s| !s.tree.requests.is_empty());
        let next = self
            .screens
            .iter()
            .filter_map(|s| s.tree.tasks.next_deadline());
        el.set_control_flow(match next.min() {
            _ if pending => ControlFlow::Poll,
            Some(at) => ControlFlow::WaitUntil(at),
            None => ControlFlow::Wait,
        });
    }

    fn window_event(
        &mut self,
        el: &dyn ActiveEventLoop,
        id: winit::window::WindowId,
        event: WindowEvent,
    ) {
        #[cfg(all(
            feature = "accessibility",
            any(target_os = "linux", windows, target_os = "macos")
        ))]
        if let WindowEvent::Focused(focused) = event
            && let Some(screen) = self.screens.iter_mut().find(|s| s.is(id))
            && let Some(reader) = &mut screen.reader
        {
            reader.focused(focused);
        }
        #[cfg(all(
            feature = "accessibility",
            any(target_os = "linux", windows, target_os = "macos")
        ))]
        let drawing = matches!(event, WindowEvent::RedrawRequested);
        let found = self.screens.iter_mut().find_map(|s| {
            let window = s.tree.window.handle.clone().filter(|w| w.id() == id)?;
            Some((
                window,
                &mut s.tree,
                &mut s.cursor,
                &mut s.dragged,
                &mut s.overlay,
            ))
        });
        let Some((window, screen, at, dragged, overlay)) = found else {
            return;
        };

        let moving = matches!(
            event,
            WindowEvent::PointerMoved { .. } | WindowEvent::RedrawRequested
        );
        let caught_up = !moving && screen.catch_up();

        let redraw = match event {
            WindowEvent::CloseRequested => {
                screen.close_asked();
                !screen.quit && screen.nodes.is_dirty()
            }
            WindowEvent::SurfaceResized(size) => {
                screen.resize(size.width, size.height);
                true
            }
            WindowEvent::ScaleFactorChanged { scale_factor, .. } => {
                screen.rescale(scale_factor as f32);
                true
            }
            WindowEvent::RedrawRequested => {
                screen.input.frame_due = false;
                screen.catch_up();
                let glided = screen.glide(Instant::now());
                let drawn = screen.draw::<DEBUG>(overlay.then_some(*at));
                if glided {
                    screen.hover(*at);
                }
                screen.update_cursor(*at);
                // a covered window is drawn again once it can be seen
                (!drawn && !screen.window.occluded) || screen.nodes.is_dirty()
            }
            WindowEvent::Occluded(occluded) => {
                screen.window.occluded = occluded;
                screen.input.touchpad.stop();
                !occluded
            }
            WindowEvent::ThemeChanged(theme) => {
                screen.window.theme = Some(theme);
                true
            }
            WindowEvent::ModifiersChanged(modifiers) => {
                screen.input.modifiers = modifiers.state();
                false
            }
            WindowEvent::Ime(ime) => {
                let event = match ime {
                    Ime::Commit(text) => TextEvent::Commit(text),
                    Ime::Preedit(text, _) => TextEvent::Preedit(text),
                    Ime::Disabled => TextEvent::Preedit(String::new()),
                    Ime::Enabled | Ime::DeleteSurrounding { .. } => return,
                };
                screen.text(&event)
            }
            // keys already held when the window gets the focus were pressed for another one
            WindowEvent::KeyboardInput {
                event,
                is_synthetic: true,
                ..
            } if event.state == ElementState::Pressed => false,
            WindowEvent::KeyboardInput { event, .. } => {
                if DEBUG
                    && event.state == ElementState::Pressed
                    && event.logical_key == Key::Named(NamedKey::F12)
                {
                    *overlay = !*overlay;
                    // what was uploaded last time has the overlay in it
                    screen.scene.fresh = true;
                    window.request_redraw();
                }
                screen.keyboard(&event)
            }
            WindowEvent::PointerMoved { position, .. } => {
                let position = position.to_logical::<f32>(screen.window.scale.into());
                *at = Vec2::new(position.x, position.y);
                let changed = screen.pointer_moved(*at);
                // the overlay follows the pointer
                changed || (DEBUG && *overlay)
            }
            WindowEvent::PointerLeft { .. } => {
                *at = Vec2::splat(-1.0);
                let changed = screen.hover(*at);
                screen.update_cursor(*at);
                changed || (DEBUG && *overlay)
            }
            WindowEvent::PointerButton {
                state,
                button: ButtonSource::Mouse(button),
                ..
            } => {
                let pressed = state == ElementState::Pressed;
                let changed = screen.button(button, pressed, *at);
                screen.update_cursor(*at);
                changed
            }
            WindowEvent::Focused(focused) => {
                let dropped = !focused && screen.drop_mouse();
                screen.window_focus(focused) || dropped
            }
            // a drag is accepted if it carries files, whose paths are read as it enters
            WindowEvent::DragEntered { id, .. } => {
                let kind = TypeHint::UriList;
                let files = el.data_transfer(id).is_ok_and(|t| t.has_type(&kind));
                let actions: &[DndAction] = if files { &[DndAction::Copy] } else { &[] };
                el.set_valid_dnd_actions(id, actions).ok();
                if files {
                    el.fetch_data_transfer(id, &kind).ok();
                }
                false
            }
            WindowEvent::DataTransferReceived { value, .. } => {
                let Ok(uris) = value.try_as_uris() else {
                    return;
                };
                *dragged = crate::dnd::paths(&uris);
                let mut changed = false;
                for path in dragged.iter() {
                    changed |= screen.file_drop(FileDrop::Hover(path.clone()));
                }
                changed
            }
            WindowEvent::DragDropped { .. } => {
                let mut changed = false;
                for path in dragged.drain(..) {
                    changed |= screen.file_drop(FileDrop::Drop(path));
                }
                changed
            }
            WindowEvent::DragLeft { .. } => {
                dragged.clear();
                screen.file_drop(FileDrop::Cancel)
            }
            WindowEvent::OutgoingDragDropped { id, .. } => screen.drag_ended(id, true),
            WindowEvent::OutgoingDragCanceled { id } => screen.drag_ended(id, false),
            WindowEvent::MouseWheel {
                delta,
                phase,
                source,
                ..
            } => {
                // a wheel with notches, which jumps unless it is made to glide
                let notched = matches!(delta, MouseScrollDelta::LineDelta(..));
                let (dx, dy) = match delta {
                    MouseScrollDelta::LineDelta(x, y) => (-x * LINE_SCROLL, -y * LINE_SCROLL),
                    MouseScrollDelta::PixelDelta(p) => {
                        let p = p.to_logical::<f32>(screen.window.scale.into());
                        (-p.x, -p.y)
                    }
                    _ => return,
                };
                let mut raw = screen.mouse(MouseKind::Wheel { dx, dy }, *at);
                if source == ScrollSource::Finger {
                    raw |= screen.touchpad(TouchpadKind::Scroll { dx, dy }, phase, *at);
                }
                let smooth = notched && screen.input.smooth_scroll == Some(true);
                let scrolled = if smooth {
                    screen.smooth_scroll(*at, Vec2::new(dx, dy), Instant::now())
                } else {
                    screen.scroll(*at, Vec2::new(dx, dy))
                };
                // macOS goes on scrolling by itself, and Windows does not tell fingers from a wheel
                if source == ScrollSource::Finger && !cfg!(target_os = "macos") {
                    screen.finger_scroll(phase, *at, Vec2::new(dx, dy), Instant::now());
                } else if !smooth {
                    screen.input.touchpad.stop();
                }
                if scrolled {
                    screen.hover(*at);
                }
                scrolled || raw
            }
            // fingers laid on the touchpad stop what is gliding
            WindowEvent::HoldGesture { phase, .. } => {
                if phase == TouchPhase::Started {
                    screen.input.touchpad.stop();
                }
                screen.touchpad(TouchpadKind::Hold, phase, *at)
            }
            WindowEvent::PinchGesture { delta, phase, .. } => match phase {
                TouchPhase::Started => screen.start_pinch(*at),
                TouchPhase::Moved => screen.move_pinch(delta as f32, *at),
                TouchPhase::Ended | TouchPhase::Cancelled => {
                    screen.touchpad(TouchpadKind::Pinch { scale: 1.0 }, phase, *at)
                }
            },
            // winit counts counterclockwise, and says it can be NaN
            WindowEvent::RotationGesture { delta, phase, .. } if delta.is_finite() => {
                screen.touchpad(TouchpadKind::Rotate { degrees: -delta }, phase, *at)
            }
            WindowEvent::PanGesture { delta, phase, .. } => {
                let delta = delta.to_logical::<f32>(screen.window.scale.into());
                let (dx, dy) = (delta.x, delta.y);
                screen.touchpad(TouchpadKind::Pan { dx, dy }, phase, *at)
            }
            WindowEvent::DoubleTapGesture { .. } => {
                screen.touchpad(TouchpadKind::DoubleTap, TouchPhase::Ended, *at)
            }
            _ => false,
        };
        if redraw || caught_up {
            screen.input.frame_due = true;
            window.request_redraw();
        }
        #[cfg(all(
            feature = "accessibility",
            any(target_os = "linux", windows, target_os = "macos")
        ))]
        if drawing && let Some(screen) = self.screens.iter_mut().find(|s| s.is(id)) {
            screen.tell_reader();
        }
    }
}
