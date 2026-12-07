use std::{
    cell::RefCell,
    rc::Rc,
    time::{Duration, Instant},
};

use yoru::{
    App, Ui,
    raw_elements::{
        DragPhase, NodeId,
        frame::{Frame, Shape},
    },
    utils::{Color, Cursor, Size, TextAlign, Vec2},
    widgets::{Button, Panel, Rect, Text},
};

const CARD: Vec2 = Vec2::new(120.0, 172.0);
const HAND_MAX: usize = 7;
const BOARD_MAX: usize = 6;
const ENERGY_MAX: u32 = 5;
const LIFT: f32 = 56.0;
const ZONE_TOP: f32 = 110.0;
/// What the hand keeps free at the bottom of the window.
const HAND_ROOM: f32 = 290.0;

const BG: Color = Color::hex(0x0F1014);
const FELT: Color = Color::hex(0x171A22);
const FELT_READY: Color = Color::hex(0x20263A);
const FACE: Color = Color::hex(0x23262F);
const EDGE: Color = Color::hex(0x4A4F60);
const MUTED: Color = Color::hex(0x9A9DAA);
const ENERGY: Color = Color::hex(0x3FA9FF);
const DENIED: Color = Color::hex(0xFF5C6C);

struct Kind {
    name: &'static str,
    cost: u32,
    attack: u32,
    health: u32,
    color: u32,
    shape: Shape,
}

const fn kind(
    name: &'static str,
    cost: u32,
    attack: u32,
    health: u32,
    color: u32,
    shape: Shape,
) -> Kind {
    Kind {
        name,
        cost,
        attack,
        health,
        color,
        shape,
    }
}

const STAR: Shape = Shape::Star {
    points: 5,
    inner: 0.5,
};

const KINDS: [Kind; 6] = [
    kind("Ember Fox", 1, 2, 1, 0xE8590C, Shape::Polygon(3)),
    kind("Moss Golem", 3, 2, 5, 0x2F9E44, Shape::Polygon(6)),
    kind("Tide Caller", 2, 2, 3, 0x1C7ED6, Shape::Circle),
    kind("Lantern Moth", 1, 1, 2, 0xF08C00, STAR),
    kind("Iron Heron", 4, 5, 4, 0x748FFC, Shape::Polygon(4)),
    kind("Night Bloom", 2, 3, 2, 0xAE3EC9, Shape::Polygon(8)),
];

#[derive(Clone, Copy, Default)]
struct Spring {
    value: f32,
    speed: f32,
}

impl Spring {
    fn at(value: f32) -> Self {
        Self { value, speed: 0.0 }
    }

    /// Returns whether it is still moving.
    fn step(&mut self, target: f32, dt: f32) -> bool {
        const STIFFNESS: f32 = 220.0;
        const DAMPING: f32 = 22.0;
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
struct Pose {
    center: Vec2,
    angle: f32,
}

struct Card {
    cost: u32,
    /// The frame first, then everything drawn on it with its height above the frame.
    nodes: Vec<(NodeId, u16)>,
    x: Spring,
    y: Spring,
    angle: Spring,
    layer: u16,
    shown: bool,
}

struct Game {
    hand: Vec<Card>,
    board: Vec<Card>,
    slots: Vec<NodeId>,
    zone: NodeId,
    energy_text: NodeId,
    energy: u32,
    hover: Option<usize>,
    drag: Option<(usize, Vec2)>,
    denied: f32,
    ready: bool,
    dealt: usize,
    window: Vec2,
    last: Instant,
}

impl Game {
    /// From `ZONE_TOP` down to the hand.
    fn zone_height(&self) -> f32 {
        self.window.y() - ZONE_TOP - HAND_ROOM
    }

    fn rest(&self, i: usize) -> Pose {
        let k = i as f32 - (self.hand.len() as f32 - 1.0) / 2.0;
        Pose {
            center: Vec2::new(
                self.window.x() / 2.0 + k * 84.0,
                self.window.y() - 110.0 + k * k * 5.0,
            ),
            angle: k * 6.0,
        }
    }

    fn hand_pose(&self, i: usize) -> Pose {
        let mut pose = self.rest(i);
        match (self.drag, self.hover) {
            (Some((held, total)), _) if held == i => {
                pose.center = pose.center + total;
                pose.angle = (self.hand[i].x.speed * 0.025).clamp(-25.0, 25.0);
            }
            (None, Some(hover)) if hover == i => {
                pose.center = Vec2::new(pose.center.x(), pose.center.y() - LIFT);
                pose.angle = 0.0;
            }
            (None, Some(hover)) => {
                let side = if i < hover { -1.0 } else { 1.0 };
                let push = 44.0 / (i as f32 - hover as f32).abs();
                pose.center = pose.center + Vec2::new(side * push, 0.0);
            }
            _ => {}
        }
        pose
    }

    fn board_pose(&self, i: usize) -> Pose {
        let k = i as f32 - (self.board.len() as f32 - 1.0) / 2.0;
        Pose {
            center: Vec2::new(
                self.window.x() / 2.0 + k * (CARD.x() + 14.0),
                ZONE_TOP + self.zone_height() / 2.0,
            ),
            angle: 0.0,
        }
    }

    fn can_drop(&self, i: usize) -> bool {
        let Some((_, total)) = self.drag else {
            return false;
        };
        let y = self.rest(i).center.y() + total.y();
        y < ZONE_TOP + self.zone_height()
            && self.board.len() < BOARD_MAX
            && self.hand[i].cost <= self.energy
    }

    fn draw_card(&mut self, ui: &mut Ui, root: NodeId) {
        if self.hand.len() == HAND_MAX {
            return;
        }
        let kind = &KINDS[(self.dealt * 5 + self.dealt / 6) % KINDS.len()];
        self.dealt += 1;
        let from = Vec2::new(self.window.x() - 90.0, self.window.y() - 100.0);
        self.hand.push(build_card(ui, root, kind, from));
        self.refresh(ui);
    }

    /// Puts the hit slots over the resting hand and updates the energy readout.
    fn refresh(&mut self, ui: &mut Ui) {
        for (i, &slot) in self.slots.iter().enumerate() {
            let shown = i < self.hand.len();
            let pose = shown.then(|| self.rest(i));
            if let Some(f) = ui.frame_mut(slot) {
                f.visible = shown;
                if let Some(pose) = pose {
                    // tall enough to still be under the pointer once the card has lifted
                    let size = Vec2::new(CARD.x(), CARD.y() + LIFT);
                    let center = pose.center - Vec2::new(0.0, LIFT / 2.0);
                    f.geometry.offset = center - size / 2.0;
                    f.geometry.rotation = pose.angle;
                }
            }
        }
        let color = if self.denied > 0.0 { DENIED } else { ENERGY };
        if let Some(t) = ui.text_mut(self.energy_text) {
            t.text = format!("Energy {} / {ENERGY_MAX}", self.energy).into();
            t.style.color = color;
        }
    }

    /// Returns whether another frame is needed.
    fn tick(&mut self, ui: &mut Ui) -> bool {
        let now = Instant::now();
        let dt = (now - self.last).as_secs_f32().min(1.0 / 30.0);
        self.last = now;

        if self.window != ui.window_size() {
            self.window = ui.window_size();
            let height = Size::Px(self.zone_height());
            if let Some(f) = ui.frame_mut(self.zone) {
                f.geometry.height = height;
            }
            self.refresh(ui);
        }
        if self.denied > 0.0 {
            self.denied -= dt;
            if self.denied <= 0.0 {
                self.refresh(ui);
            }
        }

        let held = self.drag.map(|(i, _)| i);
        let mut moving = self.denied > 0.0;
        for i in 0..self.board.len() {
            let pose = self.board_pose(i);
            moving |= animate(ui, &mut self.board[i], pose, 10 + i as u16 * 3, dt);
        }
        for i in 0..self.hand.len() {
            let pose = self.hand_pose(i);
            let layer = if held == Some(i) {
                90
            } else if held.is_none() && self.hover == Some(i) {
                80
            } else {
                40 + i as u16 * 3
            };
            moving |= animate(ui, &mut self.hand[i], pose, layer, dt);
        }

        let ready = held.is_some_and(|i| self.can_drop(i));
        if ready != self.ready
            && let Some(f) = ui.frame_mut(self.zone)
        {
            f.style.color = if ready { FELT_READY } else { FELT };
            self.ready = ready;
        }
        moving
    }

    fn release(&mut self, ui: &mut Ui, i: usize) {
        if self.can_drop(i) {
            let card = self.hand.remove(i);
            self.energy -= card.cost;
            self.board.push(card);
            self.hover = None;
        } else if self.hand[i].cost > self.energy {
            self.denied = 0.6;
        }
        self.drag = None;
        self.refresh(ui);
    }

    fn end_turn(&mut self, ui: &mut Ui, root: NodeId) {
        for card in self.board.drain(..) {
            ui.remove_element(card.nodes[0].0);
        }
        self.energy = ENERGY_MAX;
        self.draw_card(ui, root);
        self.draw_card(ui, root);
        self.refresh(ui);
    }
}

fn animate(ui: &mut Ui, card: &mut Card, pose: Pose, layer: u16, dt: f32) -> bool {
    let moving = card.x.step(pose.center.x(), dt)
        | card.y.step(pose.center.y(), dt)
        | card.angle.step(pose.angle, dt);

    if card.layer != layer {
        card.layer = layer;
        for &(id, above) in &card.nodes {
            if let Some(f) = ui.frame_mut(id) {
                f.geometry.layer = layer + above;
            } else if let Some(t) = ui.text_mut(id) {
                t.geometry.layer = layer + above;
            }
        }
        card.shown = false;
    }

    // untouched nodes keep the frame cached
    if (moving || !card.shown)
        && let Some(f) = ui.frame_mut(card.nodes[0].0)
    {
        f.geometry.offset = Vec2::new(card.x.value, card.y.value) - CARD / 2.0;
        f.geometry.rotation = card.angle.value;
        card.shown = !moving;
    }
    moving
}

fn build_card(ui: &mut Ui, root: NodeId, kind: &Kind, from: Vec2) -> Card {
    let mut nodes = Vec::new();
    let color = Color::hex(kind.color);

    ui.child_of(root, |ui| {
        let face = ui.frame(
            Frame::new(Size::Px(CARD.x()), Size::Px(CARD.y()), FACE)
                .radius(12)
                .border(2.0, EDGE)
                .shadow(Vec2::new(0.0, 8.0), 18.0, Color::rgba(0, 0, 0, 150))
                .at(from - CARD / 2.0),
        );
        nodes.push((face, 0));

        ui.child_of(face, |ui| {
            let art = Rect::new(Size::Px(104.0), Size::Px(86.0), color)
                .gradient(BG, 180.0)
                .radius(8)
                .at(Vec2::new(8.0, 34.0))
                .build(ui);
            nodes.push((art, 1));

            let white = Color::rgba(255, 255, 255, 210);
            let emblem = Frame::new(Size::Px(52.0), Size::Px(52.0), white)
                .shape(kind.shape)
                .at(Vec2::new(34.0, 51.0));
            nodes.push((ui.frame(emblem), 2));

            let gem = Rect::new(Size::Px(24.0), Size::Px(24.0), ENERGY)
                .circle()
                .at(Vec2::new(6.0, 6.0))
                .build(ui);
            nodes.push((gem, 1));

            let mut label = |ui: &mut Ui, text: &str, size: f32, at: Vec2, width: f32, above| {
                let id = Text::new(text)
                    .font_size(size)
                    .width(Size::Px(width))
                    .align(TextAlign::Center)
                    .selectable(false)
                    .at(at)
                    .build(ui);
                nodes.push((id, above));
            };
            label(
                ui,
                &kind.cost.to_string(),
                14.0,
                Vec2::new(6.0, 7.0),
                24.0,
                2,
            );
            label(ui, kind.name, 13.0, Vec2::new(4.0, 124.0), 112.0, 1);
            label(
                ui,
                &format!("⚔ {}    ♥ {}", kind.attack, kind.health),
                13.0,
                Vec2::new(4.0, 147.0),
                112.0,
                1,
            );
        });
    });

    Card {
        cost: kind.cost,
        nodes,
        x: Spring::at(from.x()),
        y: Spring::at(from.y()),
        angle: Spring::default(),
        layer: 0,
        shown: false,
    }
}

fn build_slot(ui: &mut Ui, game: &Rc<RefCell<Option<Game>>>, i: usize) -> NodeId {
    let mut slot = Frame::new(
        Size::Px(CARD.x()),
        Size::Px(CARD.y()),
        Color::rgba(0, 0, 0, 0),
    )
    .visible(false);
    slot.geometry.layer = 100 + i as u16;
    slot.cursor = Some(Cursor::Click);

    let state = game.clone();
    slot.set_on_hover(move |_, _| {
        if let Some(game) = state.borrow_mut().as_mut() {
            game.hover = Some(i);
        }
    });
    let state = game.clone();
    slot.set_on_leave(move |_, _| {
        if let Some(game) = state.borrow_mut().as_mut()
            && game.hover == Some(i)
        {
            game.hover = None;
        }
    });
    let state = game.clone();
    slot.set_on_drag(move |ui, _, drag| {
        let mut state = state.borrow_mut();
        let Some(game) = state.as_mut() else {
            return;
        };
        if i >= game.hand.len() {
            return;
        }
        match drag.phase {
            DragPhase::Start | DragPhase::Move => game.drag = Some((i, drag.total)),
            DragPhase::End => game.release(ui, i),
        }
    });

    ui.frame(slot)
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut app = App::new()
        .set_app_title("cards")
        .set_window_size(1100.0, 760.0)
        .set_min_window_size(900.0, 640.0);

    let waker = app.waker();

    app.setup(|ui| {
        let game: Rc<RefCell<Option<Game>>> = Rc::default();

        let root = Panel::new(Size::Fill, Size::Fill, BG).build(ui, |_| {});
        ui.child_of(root, |ui| {
            let zone = Rect::new(Size::Fill, Size::Px(0.0), FELT)
                .radius(16)
                .at(Vec2::new(0.0, ZONE_TOP))
                .build(ui);
            Text::new("Drag a card up to play it. End turn clears the board.")
                .color(MUTED)
                .selectable(false)
                .at(Vec2::new(24.0, 20.0))
                .build(ui);
            let energy_text = Text::new("")
                .font_size(20.0)
                .width(Size::Px(220.0))
                .selectable(false)
                .at(Vec2::new(24.0, 52.0))
                .build(ui);

            let state = game.clone();
            Button::new("End turn", 120.0, 40.0)
                .at(Vec2::new(260.0, 48.0))
                .on_click(move |ui| {
                    if let Some(game) = state.borrow_mut().as_mut() {
                        game.end_turn(ui, root);
                    }
                })
                .build(ui);

            let state = game.clone();
            Button::new("Draw", 120.0, 40.0)
                .at(Vec2::new(394.0, 48.0))
                .on_click(move |ui| {
                    if let Some(game) = state.borrow_mut().as_mut() {
                        game.draw_card(ui, root);
                    }
                })
                .build(ui);

            let slots = (0..HAND_MAX).map(|i| build_slot(ui, &game, i)).collect();

            *game.borrow_mut() = Some(Game {
                hand: Vec::new(),
                board: Vec::new(),
                slots,
                zone,
                energy_text,
                energy: ENERGY_MAX,
                hover: None,
                drag: None,
                denied: 0.0,
                ready: false,
                dealt: 0,
                window: Vec2::ZERO,
                last: Instant::now(),
            });
        });

        // deals the opening hand one card at a time
        for n in 0..5 {
            let state = game.clone();
            ui.after(root, Duration::from_millis(250 + n * 140), move |ui, _| {
                if let Some(game) = state.borrow_mut().as_mut() {
                    game.draw_card(ui, root);
                }
            });
        }

        // each frame asks for the next while something moves, so a still table draws nothing
        ui.add_on_draw(move |ui| {
            if let Some(game) = game.borrow_mut().as_mut()
                && game.tick(ui)
            {
                waker.request_redraw();
            }
        });
    });

    app.run()
}
