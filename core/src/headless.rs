//! A UI without a window, which is drawn into an image instead. For screenshots: of tests, of
//! docs, and of whoever writes UI code without a screen to look at.

use crate::{
    app::Waker,
    gpu::Gpu,
    input::{ElementState, Key, KeyEvent, ModifiersState, MouseButton, NamedKey},
    raw_elements::MouseKind,
    renderer::{render_tree::RenderTree, tasks::TaskId},
    ui::Ui,
    utils::{Vec2, WindowColor},
};
use std::{
    error::Error,
    fs::File,
    io::BufWriter,
    path::Path,
    sync::mpsc::Receiver,
    time::{Duration, Instant},
};
use winit::keyboard::{KeyLocation, NativeKeyCode, PhysicalKey};

/// How far `advance` goes at a time, a frame of a 60 Hz display.
const FRAME: Duration = Duration::from_millis(16);

/// A window's worth of UI that is never shown. It needs a GPU, and no display.
///
/// ```no_run
/// # use yoru::{Headless, widgets::Text};
/// let mut app = Headless::new(800.0, 600.0, 1.0)?;
/// app.setup(|ui| {
///     Text::new("Hello").build(ui);
/// });
/// app.screenshot()?.save_png("hello.png")?;
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
///
/// It is used like a window: the pointer and the keys do what they would, and time passes only
/// with `advance`, so what is animated is where that says. Positions are in logical pixels.
///
/// ```no_run
/// # use std::time::Duration;
/// # use yoru::{Headless, input::{Key, NamedKey}};
/// # let mut app = Headless::new(800.0, 600.0, 1.0)?;
/// app.click(120.0, 40.0);
/// app.type_text("hello");
/// app.key(Key::Named(NamedKey::Tab));
/// app.advance(Duration::from_millis(300));
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
///
/// With the feature `thread-pool` an image may not be uploaded yet.
pub struct Headless {
    tree: Box<RenderTree>,
    /// The tasks a `Waker` or a `Mailbox` woke.
    ready: Receiver<TaskId>,
    pointer: Vec2,
}

impl Headless {
    /// `width` by `height` in logical pixels, drawn with `scale` physical pixels for each.
    pub fn new(width: f32, height: f32, scale: f32) -> Result<Self, Box<dyn Error>> {
        let physical = [width, height].map(|side| (side * scale).round().max(1.0) as u32);
        let mut tree = Box::new(RenderTree::new());
        tree.gpu = Some(Gpu::offscreen(physical[0], physical[1], scale)?);
        tree.window.physical = physical;
        tree.window.asked = Vec2::new(width, height);
        tree.rescale(scale);
        tree.apply_fonts();
        let (waker, ready) = Waker::detached();
        tree.waker = waker;
        tree.clock.held = Some(Instant::now());
        Ok(Self {
            tree,
            ready,
            pointer: Vec2::splat(-1.0),
        })
    }

    /// The same as `App::waker`, for code that asks for one. There is no window to ask a frame of,
    /// but a task it wakes runs with the next call.
    pub fn waker(&self) -> Waker {
        self.tree.waker.clone()
    }

    /// Builds the UI, like `App::setup`.
    pub fn setup(&mut self, f: impl FnOnce(&mut Ui)) {
        f(&mut self.tree.ui());
    }

    pub fn move_to(&mut self, x: f32, y: f32) {
        self.settle();
        self.pointer = Vec2::new(x, y);
        self.tree.pointer_moved(self.pointer);
    }

    /// Moves there, then presses and releases the left button.
    pub fn click(&mut self, x: f32, y: f32) {
        self.move_to(x, y);
        self.mouse_down(MouseButton::Left);
        self.mouse_up(MouseButton::Left);
    }

    /// Where the pointer is, see `move_to`.
    pub fn mouse_down(&mut self, button: MouseButton) {
        self.settle();
        self.tree.button(button, true, self.pointer);
    }

    pub fn mouse_up(&mut self, button: MouseButton) {
        self.settle();
        self.tree.button(button, false, self.pointer);
    }

    /// The wheel where the pointer is, without gliding. Positive `dy` goes down.
    pub fn scroll(&mut self, dx: f32, dy: f32) {
        self.settle();
        let wheel = Vec2::new(dx, dy);
        self.tree.mouse(MouseKind::Wheel { dx, dy }, self.pointer);
        if self.tree.scroll(self.pointer, wheel) {
            self.tree.hover(self.pointer);
        }
    }

    /// The modifiers held from now on, for shortcuts and Shift+Tab.
    pub fn set_modifiers(&mut self, modifiers: ModifiersState) {
        self.tree.input.modifiers = modifiers;
    }

    /// Presses and releases a key.
    pub fn key(&mut self, key: Key) {
        let text = match &key {
            Key::Character(text) => Some(text.clone()),
            Key::Named(NamedKey::Enter) => Some("\r".into()),
            Key::Named(NamedKey::Tab) => Some("\t".into()),
            _ => None,
        };
        let mut event = KeyEvent {
            physical_key: PhysicalKey::Unidentified(NativeKeyCode::Unidentified),
            key_without_modifiers: key.clone(),
            logical_key: key,
            text_with_all_modifiers: text.clone(),
            text,
            location: KeyLocation::Standard,
            state: ElementState::Pressed,
            repeat: false,
        };
        self.settle();
        self.tree.keyboard(&event);
        event.state = ElementState::Released;
        self.settle();
        self.tree.keyboard(&event);
    }

    /// A key for each character, to whatever has the focus.
    pub fn type_text(&mut self, text: &str) {
        for character in text.chars() {
            self.key(Key::Character(character.to_string().into()));
        }
    }

    /// Lets time pass, a frame at a time, for animations and timers.
    pub fn advance(&mut self, time: Duration) {
        // so what was just started counts from now
        self.settle();
        let mut left = time;
        while !left.is_zero() {
            let step = left.min(FRAME);
            left -= step;
            let now = self.tree.clock.now() + step;
            self.tree.clock.held = Some(now);
            self.tree.glide(now);
            self.settle();
        }
    }

    /// Runs what is due and lays out, as the window does between events.
    fn settle(&mut self) {
        let now = self.tree.clock.now();
        while let Ok(task) = self.ready.try_recv() {
            self.tree.tasks.wake(task, now);
        }
        self.tree.run_tasks(now);
        self.tree.follow_global_colors();
        // what a layout hook moves is laid out on the next pass
        for _ in 0..4 {
            self.tree.prepare();
            if !self.tree.nodes.is_dirty() {
                break;
            }
        }
    }

    /// `Ui::debug_tree`, laid out.
    pub fn debug_tree(&mut self) -> String {
        self.settle();
        self.tree.debug_tree()
    }

    /// `Ui::debug_at`, laid out: what is at a position and who gets the input there.
    pub fn debug_at(&mut self, x: f32, y: f32) -> String {
        self.settle();
        self.tree.debug_at(Vec2::new(x, y))
    }

    /// Lays out and draws a frame.
    pub fn screenshot(&mut self) -> Result<Screenshot, Box<dyn Error>> {
        self.settle();

        let [width, height] = self.tree.window.physical;
        let scene = &mut self.tree.scene;
        let background = scene.colors.set_to(WindowColor::Background as u32);
        let gpu = self.tree.gpu.as_mut().ok_or("no GPU")?;
        gpu.set_clear(background);
        let rgba = gpu.capture(&scene.layers, &scene.transforms, &scene.stops)?;
        Ok(Screenshot {
            width,
            height,
            rgba,
        })
    }
}

/// The pixels of a frame, see `Headless::screenshot`.
pub struct Screenshot {
    /// In physical pixels.
    pub width: u32,
    pub height: u32,
    /// Four bytes a pixel, row by row from the top, in sRGB.
    pub rgba: Vec<u8>,
}

impl Screenshot {
    /// The pixel at `x`, `y`, or `None` outside.
    pub fn pixel(&self, x: u32, y: u32) -> Option<[u8; 4]> {
        if x >= self.width || y >= self.height {
            return None;
        }
        let at = (y as usize * self.width as usize + x as usize) * 4;
        self.rgba.get(at..at + 4)?.try_into().ok()
    }

    pub fn save_png(&self, path: impl AsRef<Path>) -> Result<(), Box<dyn Error>> {
        let file = BufWriter::new(File::create(path)?);
        let mut encoder = png::Encoder::new(file, self.width, self.height);
        encoder.set_color(png::ColorType::Rgba);
        encoder.set_depth(png::BitDepth::Eight);
        encoder.write_header()?.write_image_data(&self.rgba)?;
        Ok(())
    }
}
