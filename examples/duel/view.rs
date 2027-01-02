//! The nodes of one card, and the spring that moves them.

use yoru::{
    FrameHandle, TextHandle, Ui,
    utils::{Color, Shape, Size, TextAlign, Vec2},
    widgets::{Circle, Panel, Rect, Star, Text},
};

use crate::rules::{CARDS, Creature, Kind};

pub const CARD: Vec2 = Vec2::new(112.0, 158.0);

const FACE: Color = Color::hex(0x23262F);
const EDGE: Color = Color::hex(0x4A4F60);
const GUARD: Color = Color::hex(0xE0A93B);
const READY: Color = Color::hex(0x51CF66);
const HURT: Color = Color::hex(0xFF6B6B);
const WHITE: Color = Color::hex(0xFFFFFF);

const ART: [(u32, Shape); 10] = [
    (0xE8590C, Shape::Polygon(3)),
    (
        0xF08C00,
        Shape::Star {
            points: 5,
            inner: 0.5,
        },
    ),
    (0x1C7ED6, Shape::Circle),
    (0xAE3EC9, Shape::Polygon(8)),
    (0x2F9E44, Shape::Polygon(6)),
    (
        0x0CA678,
        Shape::Star {
            points: 3,
            inner: 0.3,
        },
    ),
    (0x748FFC, Shape::Polygon(4)),
    (0x846358, Shape::Polygon(5)),
    (
        0xE03131,
        Shape::Star {
            points: 8,
            inner: 0.6,
        },
    ),
    (0x15AABF, Shape::Ellipse),
];

pub fn color_of(card: usize) -> Color {
    Color::hex(ART[card].0)
}

#[derive(Clone, Copy, Default)]
pub struct Spring {
    pub value: f32,
    pub speed: f32,
}

impl Spring {
    pub fn at(value: f32) -> Self {
        Self { value, speed: 0.0 }
    }

    /// Returns whether it is still moving.
    pub fn step(&mut self, target: f32, dt: f32) -> bool {
        const STIFFNESS: f32 = 260.0;
        const DAMPING: f32 = 24.0;
        self.speed += ((target - self.value) * STIFFNESS - self.speed * DAMPING) * dt;
        self.value += self.speed * dt;
        let moving = (target - self.value).abs() > 0.05 || self.speed.abs() > 0.5;
        if !moving {
            *self = Self::at(target);
        }
        moving
    }
}

#[derive(Clone, Copy)]
pub struct Pose {
    pub center: Vec2,
    pub angle: f32,
    pub layer: u16,
}

pub struct Sprite {
    pub face_up: bool,
    /// The card's frame. What is drawn on it are its children, so they move and layer with it.
    face: FrameHandle,
    stats: Option<TextHandle>,
    x: Spring,
    y: Spring,
    angle: Spring,
    layer: u16,
    placed: bool,
    shown: Option<(i32, i32, bool)>,
}

impl Sprite {
    pub fn new(ui: &mut Ui, world: FrameHandle, card: usize, face_up: bool, from: Vec2) -> Self {
        let mut face = None;
        let mut stats = None;
        ui.child_of(world, |ui| {
            let back = Color::hex(0x2B2350);
            let color = if face_up { FACE } else { back };
            face = Some(
                Panel::new(Size::Px(CARD.x()), Size::Px(CARD.y()), color)
                    .radius(10)
                    .border(2.0, EDGE)
                    .shadow(Vec2::new(0.0, 6.0), 14.0, Color::rgba(0, 0, 0, 140))
                    .at(from - CARD / 2.0)
                    .build(ui, |ui| {
                        if face_up {
                            stats = Some(build_face(ui, card));
                        } else {
                            Star::new(48.0, 6, GUARD)
                                .inner(0.45)
                                .at((CARD - Vec2::splat(48.0)) / 2.0)
                                .build(ui);
                        }
                    }),
            );
        });

        Self {
            face_up,
            face: face.unwrap(),
            stats,
            x: Spring::at(from.x()),
            y: Spring::at(from.y()),
            angle: Spring::default(),
            layer: 0,
            placed: false,
            shown: None,
        }
    }

    pub fn center(&self) -> Vec2 {
        Vec2::new(self.x.value, self.y.value)
    }

    pub fn speed_x(&self) -> f32 {
        self.x.speed
    }

    pub fn remove(self, ui: &mut Ui) {
        let _ = ui.remove_element(self.face);
    }

    /// Moves toward the pose. Returns whether it is still moving.
    pub fn animate(&mut self, ui: &mut Ui, pose: Pose, dt: f32) -> bool {
        let moving = self.x.step(pose.center.x(), dt)
            | self.y.step(pose.center.y(), dt)
            | self.angle.step(pose.angle, dt);

        if self.layer != pose.layer {
            self.layer = pose.layer;
            if let Some(mut f) = ui.frame_mut(self.face) {
                f.geometry.layer = pose.layer;
            }
        }

        // untouched nodes keep the frame cached
        if (moving || !self.placed)
            && let Some(mut f) = ui.frame_mut(self.face)
        {
            f.geometry.offset = self.center() - CARD / 2.0;
            f.geometry.rotation = self.angle.value;
            self.placed = !moving;
        }
        moving
    }

    /// Shows a creature's current numbers, and whether it can attack.
    pub fn update(&mut self, ui: &mut Ui, creature: &Creature, can_act: bool) {
        let shown = (creature.attack, creature.health, can_act);
        if self.shown == Some(shown) {
            return;
        }
        self.shown = Some(shown);

        if let Some(mut f) = ui.frame_mut(self.face) {
            let rest = if creature.guard { GUARD } else { EDGE };
            f.style.border = if can_act || creature.guard { 3.0 } else { 2.0 };
            f.style.border_color = if can_act { READY } else { rest };
        }
        let full = match CARDS[creature.card].kind {
            Kind::Creature { health, .. } => health,
            _ => 0,
        };
        if let Some(mut t) = self.stats.and_then(|id| ui.text_mut(id)) {
            t.text = format!("⚔ {}    ♥ {}", creature.attack, creature.health).into();
            t.style.color = if creature.health < full { HURT } else { WHITE };
        }
    }
}

/// Returns the line with the numbers.
fn build_face(ui: &mut Ui, card: usize) -> TextHandle {
    let info = &CARDS[card];
    let (color, shape) = ART[card];
    Rect::new(Size::Px(96.0), Size::Px(72.0), Color::hex(color))
        .gradient(FACE, 180.0)
        .radius(7)
        .at(Vec2::new(8.0, 32.0))
        .build(ui);
    let white = Color::rgba(255, 255, 255, 215);
    Rect::new(Size::Px(44.0), Size::Px(44.0), white)
        .shape(shape)
        .at(Vec2::new(34.0, 46.0))
        .build(ui);
    Circle::new(24.0, Color::hex(0x3FA9FF))
        .at(Vec2::new(5.0, 5.0))
        .build(ui);

    let label = |ui: &mut Ui, text: &str, size: f32, at: Vec2, width: f32| {
        let id = Text::new(text)
            .font_size(size)
            .width(Size::Px(width))
            .align(TextAlign::Center)
            .selectable(false)
            .at(at)
            .build(ui);
        id
    };
    label(ui, &info.cost.to_string(), 14.0, Vec2::new(5.0, 6.0), 24.0);
    label(ui, info.name, 13.0, Vec2::new(2.0, 106.0), 108.0);
    let (word, numbers) = match info.kind {
        Kind::Creature {
            attack,
            health,
            guard,
            swift,
        } => {
            let word = match (guard, swift) {
                (true, _) => "Guard",
                (_, true) => "Swift",
                _ => "",
            };
            (word, format!("⚔ {attack}    ♥ {health}"))
        }
        Kind::Burn(amount) => ("Spell", format!("Burn {amount}")),
        Kind::Heal(amount) => ("Spell", format!("Heal {amount}")),
    };
    label(ui, word, 11.0, Vec2::new(2.0, 123.0), 108.0);
    label(ui, &numbers, 13.0, Vec2::new(2.0, 137.0), 108.0)
}
