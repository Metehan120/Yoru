//! A small painting app: a brush, an eraser, colors, a size slider, undo and redo, and saving to
//! PNG. The picture lives in a texture, and a stroke uploads only the part it changed.

mod canvas;

use std::{cell::RefCell, rc::Rc};

use yoru::{
    App, NodeId, Ui,
    input::{DragPhase, ElementState, Key},
    layout::{Align, StackLayout},
    raw_elements::frame::Frame,
    utils::{Color, Cursor, Size, Vec2},
    wgpu,
    widgets::{Button, ButtonHandle, Image, Slider, Text},
};

use canvas::{Canvas, HEIGHT, PAPER, Region, WIDTH};

const BG: Color = Color::hex(0x0F1014);
const PANEL: Color = Color::hex(0x181A20);
const EDGE: Color = Color::hex(0x3D3D3D);
const PICKED: Color = Color::hex(0xFFB454);
const MUTED: Color = Color::hex(0x9A9DAA);

const COLORS: [u32; 8] = [
    0x15130E, 0xE5484D, 0xFF8B3D, 0xF5D90A, 0x46A758, 0x3E82F7, 0x8E4EC6, 0x8D6E63,
];
const SMALLEST: f32 = 1.0;
const LARGEST: f32 = 40.0;

struct Painter {
    canvas: Canvas,
    color: usize,
    eraser: bool,
    radius: f32,
    /// Where the stroke being drawn was last.
    last: Vec2,
    /// What the texture does not show yet.
    stale: Option<Region>,
    texture: Option<(wgpu::Queue, wgpu::Texture)>,
}

impl Painter {
    fn brush(&self) -> [u8; 3] {
        if self.eraser {
            return PAPER;
        }
        let hex = COLORS[self.color];
        [(hex >> 16) as u8, (hex >> 8) as u8, hex as u8]
    }

    /// Sends a part of the picture to the texture and shows it.
    fn upload(&mut self, ui: &mut Ui, view: NodeId, region: Region) {
        let Some((queue, texture)) = &self.texture else {
            self.stale = Some(Region::ALL);
            return;
        };
        let start = ((region.y * WIDTH + region.x) * 4) as usize;
        queue.write_texture(
            wgpu::TexelCopyTextureInfo {
                texture,
                mip_level: 0,
                origin: wgpu::Origin3d {
                    x: region.x,
                    y: region.y,
                    z: 0,
                },
                aspect: wgpu::TextureAspect::All,
            },
            &self.canvas.pixels[start..],
            wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(WIDTH * 4),
                rows_per_image: None,
            },
            wgpu::Extent3d {
                width: region.width,
                height: region.height,
                depth_or_array_layers: 1,
            },
        );
        Image::set_gpu_texture_in_place(ui, view, texture.clone(), WIDTH, HEIGHT);
    }

    /// Makes the texture once there is a window, and so a GPU.
    fn connect(&mut self, ui: &mut Ui, view: NodeId) {
        if self.texture.is_some() {
            return;
        }
        let Some((device, queue)) = ui.gpu() else {
            return;
        };
        let texture = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("canvas"),
            size: wgpu::Extent3d {
                width: WIDTH,
                height: HEIGHT,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rgba8UnormSrgb,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
        });
        self.texture = Some((queue, texture));
        let stale = self.stale.take().unwrap_or(Region::ALL);
        self.upload(ui, view, stale);
    }

    fn save(&self) -> Result<Option<String>, image::ImageError> {
        let Some(path) = rfd::FileDialog::new()
            .add_filter("PNG", &["png"])
            .set_file_name("painting.png")
            .save_file()
        else {
            return Ok(None);
        };
        image::save_buffer(
            &path,
            &self.canvas.pixels,
            WIDTH,
            HEIGHT,
            image::ExtendedColorType::Rgba8,
        )?;
        Ok(Some(path.display().to_string()))
    }
}

fn paint(ui: &mut Ui, painter: &Shared, view: NodeId, phase: DragPhase, at: Vec2) {
    let mut painter = painter.borrow_mut();
    let from = match phase {
        DragPhase::Start => {
            painter.canvas.checkpoint();
            at
        }
        DragPhase::Move => painter.last,
        DragPhase::End => return,
    };
    painter.last = at;
    let (radius, color) = (painter.radius, painter.brush());
    if let Some(region) = painter.canvas.line(from, at, radius, color) {
        painter.upload(ui, view, region);
    }
}

/// The nodes the controls change.
#[derive(Clone, Copy)]
struct Parts {
    view: NodeId,
    swatches: [NodeId; COLORS.len()],
    status: NodeId,
}

type Shared = Rc<RefCell<Painter>>;

#[derive(Clone, Copy)]
enum Action {
    Undo,
    Redo,
    Clear,
    Save,
}

fn act(ui: &mut Ui, painter: &Shared, parts: Parts, action: Action) {
    let mut painter = painter.borrow_mut();
    let changed = match action {
        Action::Undo => painter.canvas.undo(),
        Action::Redo => painter.canvas.redo(),
        Action::Clear => {
            painter.canvas.clear();
            true
        }
        Action::Save => {
            let message = match painter.save() {
                Ok(Some(path)) => format!("saved {path}"),
                Ok(None) => return,
                Err(error) => format!("could not save: {error}"),
            };
            Text::set_text(ui, parts.status, &message);
            false
        }
    };
    if changed {
        painter.upload(ui, parts.view, Region::ALL);
    }
}

/// Rings the swatch in use, none of them while erasing.
fn mark(ui: &mut Ui, painter: &Painter, parts: Parts) {
    for (index, id) in parts.swatches.into_iter().enumerate() {
        if let Some(mut frame) = ui.frame_mut(id) {
            let picked = !painter.eraser && painter.color == index;
            frame.style.border_color = if picked { PICKED } else { EDGE };
            frame.style.border = if picked { 3.0 } else { 1.0 };
        }
    }
}

fn pick(ui: &mut Ui, painter: &Shared, parts: Parts, color: usize) {
    let mut painter = painter.borrow_mut();
    painter.color = color;
    painter.eraser = false;
    mark(ui, &painter, parts);
}

fn toggle_eraser(ui: &mut Ui, painter: &Shared, parts: Parts, button: ButtonHandle) {
    let mut painter = painter.borrow_mut();
    painter.eraser = !painter.eraser;
    button.set_text(ui, if painter.eraser { "Brush" } else { "Eraser" });
    mark(ui, &painter, parts);
}

/// Fills the toolbar and hooks up what it holds.
fn tools(ui: &mut Ui, painter: &Shared, toolbar: NodeId, view: NodeId, status: NodeId) {
    let mut swatches = [view; COLORS.len()];
    let mut eraser = None;
    let mut actions = Vec::new();
    ui.child_of(toolbar, |ui| {
        let row = StackLayout::horizontal(Size::Fill, Size::Fill)
            .align(Align::Center)
            .gap(8.0)
            .padding(12.0);
        ui.stack(row, |ui| {
            for (slot, hex) in swatches.iter_mut().zip(COLORS) {
                let swatch = Frame::new(Size::Px(28.0), Size::Px(28.0), Color::hex(hex))
                    .circle()
                    .border(1.0, EDGE);
                *slot = ui.frame(swatch);
            }

            let start = (painter.borrow().radius - SMALLEST) / (LARGEST - SMALLEST);
            let state = painter.clone();
            Slider::new(140.0)
                .value(start)
                .on_change(move |_, value| {
                    state.borrow_mut().radius = SMALLEST + value * (LARGEST - SMALLEST);
                })
                .build(ui);

            eraser = Some(Button::new("Eraser", 80.0, 32.0).build(ui));
            for (label, action) in [
                ("Undo", Action::Undo),
                ("Redo", Action::Redo),
                ("Clear", Action::Clear),
                ("Save", Action::Save),
            ] {
                actions.push((Button::new(label, 68.0, 32.0).build(ui), action));
            }
        });
    });

    let parts = Parts {
        view,
        swatches,
        status,
    };
    for (index, id) in swatches.into_iter().enumerate() {
        let state = painter.clone();
        if let Some(mut frame) = ui.frame_mut(id) {
            frame.cursor = Some(Cursor::Click);
            frame.set_on_click(move |ui, _| pick(ui, &state, parts, index));
        }
    }
    for (button, action) in actions {
        let state = painter.clone();
        button.set_on_click(ui, move |ui| act(ui, &state, parts, action));
    }
    mark(ui, &painter.borrow(), parts);

    let Some(eraser) = eraser else {
        return;
    };
    let state = painter.clone();
    eraser.set_on_click(ui, move |ui| toggle_eraser(ui, &state, parts, eraser));

    // ctrl+z, ctrl+shift+z or ctrl+y, ctrl+s, and e for the eraser
    let state = painter.clone();
    ui.on_keyboard_event(move |ui, event| {
        let Key::Character(key) = &event.logical_key else {
            return;
        };
        if event.state != ElementState::Pressed {
            return;
        }
        match (ui.shortcut(), key.as_str()) {
            (true, "z") => act(ui, &state, parts, Action::Undo),
            (true, "Z" | "y") => act(ui, &state, parts, Action::Redo),
            (true, "s") => act(ui, &state, parts, Action::Save),
            (false, "e") => toggle_eraser(ui, &state, parts, eraser),
            _ => {}
        }
    });
}

fn build(ui: &mut Ui) {
    let painter: Shared = Rc::new(RefCell::new(Painter {
        canvas: Canvas::new(),
        color: 0,
        eraser: false,
        radius: 4.0,
        last: Vec2::ZERO,
        stale: None,
        texture: None,
    }));

    let root = ui.frame(Frame::new(Size::Fill, Size::Fill, BG));
    ui.child_of(root, |ui| {
        let column = StackLayout::vertical(Size::Fill, Size::Fill)
            .align(Align::Center)
            .gap(12.0)
            .padding(12.0);
        ui.stack(column, |ui| {
            let bar = Frame::new(Size::Px(WIDTH as f32), Size::Px(56.0), PANEL).radius(10);
            let toolbar = ui.frame(bar);

            let mut sheet = Frame::new(
                Size::Px(WIDTH as f32),
                Size::Px(HEIGHT as f32),
                Color::rgb(255, 255, 255),
            );
            sheet.cursor = Some(Cursor::Crosshair);
            let view = ui.frame(sheet);

            let status = Text::new("E toggles the eraser, Ctrl+Z undoes, Ctrl+S saves")
                .color(MUTED)
                .width(Size::Px(WIDTH as f32))
                .build(ui);

            let state = painter.clone();
            if let Some(mut sheet) = ui.frame_mut(view) {
                sheet.set_on_drag(move |ui, (_, geometry), drag| {
                    // the drag's cursor is in the window, the canvas wants it from its corner
                    paint(ui, &state, view, drag.phase, drag.cursor - geometry.pos);
                });
            }
            tools(ui, &painter, toolbar, view, status);

            let state = painter.clone();
            ui.add_on_draw(move |ui| state.borrow_mut().connect(ui, view));
        });
    });
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut app = App::new()
        .set_app_title("Yoru Painter")
        .set_window_size(WIDTH as f32 + 24.0, HEIGHT as f32 + 124.0);
    app.setup(build);
    app.run()
}
