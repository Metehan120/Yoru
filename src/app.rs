use crate::{gpu_config::WgpuConfig, renderer::render_tree::RenderTree, ui::Ui};
use std::{error::Error, sync::Arc};
use winit::{
    application::ApplicationHandler,
    event::{ElementState, MouseButton, MouseScrollDelta, WindowEvent},
    event_loop::{ActiveEventLoop, ControlFlow, EventLoop, EventLoopProxy},
    window::{Window, WindowId},
};

#[derive(Clone)]
pub struct Waker(EventLoopProxy<()>);

impl Waker {
    pub fn request_redraw(&self) {
        let _ = self.0.send_event(());
    }
}

pub struct App {
    window: Option<Arc<Window>>,
    renderer: RenderTree,
    cursor: [f32; 2],
    title: String,
    el: Option<EventLoop<()>>,
    proxy: EventLoopProxy<()>,
    wgpu: WgpuConfig,
}

impl App {
    pub fn new() -> Self {
        let el = EventLoop::new().unwrap();
        let proxy = el.create_proxy();

        Self {
            window: None,
            renderer: RenderTree::new(),
            cursor: [0.0, 0.0],
            title: "".to_string(),
            el: Some(el),
            proxy,
            wgpu: WgpuConfig::LOW_LATENCY,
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
        let el = self.el.take().ok_or("run() called twice")?;
        el.set_control_flow(ControlFlow::Wait);
        el.run_app(self)?;
        Ok(())
    }
}

impl ApplicationHandler for App {
    fn resumed(&mut self, el: &ActiveEventLoop) {
        if self.window.is_some() {
            return;
        }

        let attributes = Window::default_attributes().with_title(self.title.clone());
        let window = Arc::new(
            el.create_window(attributes)
                .unwrap_or_else(|e| panic!("{e}")),
        );
        window.request_redraw();

        self.renderer.run(window.clone(), &self.wgpu);
        self.window = Some(window);
    }

    fn user_event(&mut self, _: &ActiveEventLoop, _: ()) {
        self.request_redraw();
    }

    fn window_event(&mut self, el: &ActiveEventLoop, _: WindowId, event: WindowEvent) {
        let (Some(window), screen) = (&self.window, &mut self.renderer) else {
            return;
        };

        match event {
            WindowEvent::CloseRequested => el.exit(),
            WindowEvent::Resized(size) => {
                screen.resize(size.width, size.height);
                window.request_redraw();
            }
            WindowEvent::RedrawRequested => {
                if !screen.draw() {
                    window.request_redraw();
                }
            }
            WindowEvent::KeyboardInput { event, .. } => {
                if event.state == ElementState::Pressed && screen.key(&event) {
                    window.request_redraw();
                }
            }
            WindowEvent::CursorMoved { position, .. } => {
                self.cursor = [position.x as f32, position.y as f32];
                if screen.drag(self.cursor) || screen.hover(self.cursor) {
                    window.request_redraw();
                }
            }
            WindowEvent::CursorLeft { .. } => {
                if screen.hover([-1.0, -1.0]) {
                    window.request_redraw();
                }
            }
            WindowEvent::MouseInput {
                state: ElementState::Pressed,
                button: MouseButton::Left,
                ..
            } => {
                if screen.press(self.cursor) {
                    window.request_redraw();
                } else if screen.click(self.cursor) {
                    window.request_redraw();
                }
            }
            WindowEvent::MouseInput {
                state: ElementState::Released,
                button: MouseButton::Left,
                ..
            } => screen.release(),
            WindowEvent::MouseWheel { delta, .. } => {
                let dy = match delta {
                    MouseScrollDelta::LineDelta(_, y) => -y * 40.0,
                    MouseScrollDelta::PixelDelta(p) => -p.y as f32,
                };
                if screen.scroll(self.cursor, dy) {
                    screen.hover(self.cursor);
                    window.request_redraw();
                }
            }

            _ => {}
        }
    }
}
