use crate::{
    elements::{FileDrop, MouseKind},
    gpu_config::WgpuConfig,
    renderer::render_tree::RenderTree,
    ui::Ui,
};
use std::{error::Error, sync::Arc, time::Instant};
use winit::{
    application::ApplicationHandler,
    dpi::LogicalSize,
    error::EventLoopError,
    event::{ElementState, MouseButton, MouseScrollDelta, WindowEvent},
    event_loop::{ActiveEventLoop, ControlFlow, EventLoop, EventLoopProxy},
    window::{Window, WindowId},
};

#[derive(Clone)]
pub struct Waker(Option<EventLoopProxy<()>>);

impl Waker {
    pub fn request_redraw(&self) {
        if let Some(proxy) = &self.0 {
            let _ = proxy.send_event(());
        }
    }
}

pub struct App {
    window: Option<Arc<Window>>,
    renderer: RenderTree,
    cursor: [f32; 2],
    title: String,
    size: Option<LogicalSize<f32>>,
    min_size: Option<LogicalSize<f32>>,
    resizable: bool,
    el: Option<Result<EventLoop<()>, EventLoopError>>,
    proxy: Option<EventLoopProxy<()>>,
    wgpu: WgpuConfig,
    error: Option<Box<dyn Error>>,
}

impl App {
    pub fn new() -> Self {
        // a failure is kept for `run` to return, so building the app cannot fail
        let el = EventLoop::new();
        let proxy = el.as_ref().ok().map(EventLoop::create_proxy);

        Self {
            window: None,
            renderer: RenderTree::new(),
            cursor: [0.0, 0.0],
            title: "".to_string(),
            size: None,
            min_size: None,
            resizable: true,
            el: Some(el),
            proxy,
            wgpu: WgpuConfig::LOW_LATENCY,
            error: None,
        }
    }

    pub fn with_wgpu_config(mut self, wgpu: WgpuConfig) -> Self {
        self.wgpu = wgpu;
        self
    }

    pub fn set_app_title(mut self, title: String) -> Self {
        self.title = title;
        self
    }

    pub fn set_window_size(mut self, width: f32, height: f32) -> Self {
        self.size = Some(LogicalSize::new(width, height));
        self
    }

    pub fn set_min_window_size(mut self, width: f32, height: f32) -> Self {
        self.min_size = Some(LogicalSize::new(width, height));
        self
    }

    pub fn set_resizable(mut self, resizable: bool) -> Self {
        self.resizable = resizable;
        self
    }

    pub fn request_redraw(&mut self) {
        let Some(window) = &self.window else {
            return;
        };
        window.request_redraw();
    }

    pub fn setup<F: FnOnce(&mut Ui)>(&mut self, f: F) {
        f(&mut Ui {
            tree: &mut self.renderer,
            parent: None,
        });
    }

    pub fn waker(&self) -> Waker {
        Waker(self.proxy.clone())
    }

    pub fn run(&mut self) -> Result<(), Box<dyn Error>> {
        let el = self.el.take().ok_or("run() called twice")??;
        el.set_control_flow(ControlFlow::Wait);
        el.run_app(self)?;
        match self.error.take() {
            Some(error) => Err(error),
            None => Ok(()),
        }
    }

    fn open(&mut self, el: &ActiveEventLoop) -> Result<(), Box<dyn Error>> {
        if self.window.is_some() {
            return Ok(());
        }

        let mut attributes = Window::default_attributes()
            .with_title(self.title.clone())
            .with_resizable(self.resizable);
        if let Some(size) = self.size {
            attributes = attributes.with_inner_size(size);
        }
        if let Some(size) = self.min_size {
            attributes = attributes.with_min_inner_size(size);
        }
        let window = Arc::new(el.create_window(attributes)?);
        window.request_redraw();

        self.renderer.run(window.clone(), &self.wgpu)?;
        self.window = Some(window);
        Ok(())
    }
}

impl ApplicationHandler for App {
    fn resumed(&mut self, el: &ActiveEventLoop) {
        if let Err(error) = self.open(el) {
            self.error = Some(error);
            el.exit();
        }
    }

    fn user_event(&mut self, _: &ActiveEventLoop, _: ()) {
        self.request_redraw();
    }

    fn about_to_wait(&mut self, el: &ActiveEventLoop) {
        let screen = &mut self.renderer;
        if screen.run_tasks(Instant::now()) && screen.is_dirty() {
            self.request_redraw();
        }
        if self.renderer.quit {
            el.exit();
        }
        el.set_control_flow(match self.renderer.next_deadline() {
            Some(at) => ControlFlow::WaitUntil(at),
            None => ControlFlow::Wait,
        });
    }

    fn window_event(&mut self, el: &ActiveEventLoop, _: WindowId, event: WindowEvent) {
        let (Some(window), screen) = (&self.window, &mut self.renderer) else {
            return;
        };

        match event {
            WindowEvent::CloseRequested => {
                if screen.close_requested() {
                    el.exit();
                } else if screen.is_dirty() {
                    window.request_redraw();
                }
            }
            WindowEvent::Resized(size) => {
                screen.resize(size.width, size.height);
                window.request_redraw();
            }
            WindowEvent::ScaleFactorChanged { scale_factor, .. } => {
                screen.rescale(scale_factor as f32);
                window.request_redraw();
            }
            WindowEvent::RedrawRequested => {
                if !screen.draw() {
                    window.request_redraw();
                }
                screen.update_cursor(self.cursor);
            }
            WindowEvent::ModifiersChanged(modifiers) => screen.modifiers = modifiers.state(),
            WindowEvent::Ime(ime) => {
                use crate::elements::TextEvent;
                use winit::event::Ime;
                let event = match ime {
                    Ime::Commit(text) => TextEvent::Commit(text),
                    Ime::Preedit(text, _) => TextEvent::Preedit(text),
                    Ime::Disabled => TextEvent::Preedit(String::new()),
                    Ime::Enabled => return,
                };
                if screen.text(&event) {
                    window.request_redraw();
                }
            }
            WindowEvent::KeyboardInput { event, .. } => {
                let focused = screen.focused;
                let seen = screen.global_key(&event);
                // a global handler that moved focus used up the press, or the key that opened
                // a text box would be typed into it
                let handled = event.state == ElementState::Pressed
                    && screen.focused == focused
                    && screen.key(&event);
                if seen || handled {
                    window.request_redraw();
                }
            }
            WindowEvent::CursorMoved { position, .. } => {
                let position = position.to_logical::<f32>(screen.scale.into());
                self.cursor = [position.x, position.y];
                let raw = screen.mouse(MouseKind::Move, self.cursor);
                if screen.drag(self.cursor) || screen.hover(self.cursor) || raw {
                    window.request_redraw();
                }
                screen.update_cursor(self.cursor);
            }
            WindowEvent::CursorLeft { .. } => {
                self.cursor = [-1.0, -1.0];
                if screen.hover(self.cursor) {
                    window.request_redraw();
                }
                screen.update_cursor(self.cursor);
            }
            WindowEvent::MouseInput { state, button, .. } => {
                let pressed = state == ElementState::Pressed;
                let kind = if pressed {
                    MouseKind::Press(button)
                } else {
                    MouseKind::Release(button)
                };
                let mut changed = screen.mouse(kind, self.cursor);
                if button == MouseButton::Left {
                    changed |= if pressed {
                        screen.press(self.cursor)
                    } else {
                        screen.release()
                    };
                }
                if changed {
                    window.request_redraw();
                }
                screen.update_cursor(self.cursor);
            }
            WindowEvent::Focused(focused) => {
                if !focused {
                    screen.drop_mouse();
                }
                if screen.window_focus(focused) {
                    window.request_redraw();
                }
            }
            WindowEvent::DroppedFile(path) => {
                if screen.file_drop(FileDrop::Drop(path)) {
                    window.request_redraw();
                }
            }
            WindowEvent::HoveredFile(path) => {
                if screen.file_drop(FileDrop::Hover(path)) {
                    window.request_redraw();
                }
            }
            WindowEvent::HoveredFileCancelled => {
                if screen.file_drop(FileDrop::Cancel) {
                    window.request_redraw();
                }
            }
            WindowEvent::MouseWheel { delta, .. } => {
                let (dx, dy) = match delta {
                    MouseScrollDelta::LineDelta(x, y) => (-x * 40.0, -y * 40.0),
                    MouseScrollDelta::PixelDelta(p) => {
                        let p = p.to_logical::<f32>(screen.scale.into());
                        (-p.x, -p.y)
                    }
                };
                let raw = screen.mouse(MouseKind::Wheel { dx, dy }, self.cursor);
                let scrolled = screen.scroll(self.cursor, dy);
                if scrolled {
                    screen.hover(self.cursor);
                }
                if scrolled || raw {
                    window.request_redraw();
                }
            }

            _ => {}
        }
    }
}
