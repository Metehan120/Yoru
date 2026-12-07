//! Lantern Duel: a small card battle against the computer.

mod rules;
#[cfg(test)]
mod test;
mod view;

use std::{
    cell::RefCell,
    collections::HashMap,
    rc::Rc,
    time::{Duration, Instant, SystemTime},
};

use yoru::{
    App, Ui, Waker,
    input::MouseButton,
    raw_elements::{
        MouseEvent, MouseKind, NodeId,
        frame::Frame,
        layout::{Align, Justify, StackLayout},
    },
    utils::{Color, Size, TextAlign, Vec2},
    widgets::{Button, ButtonHandle, ButtonStyle, Circle, Panel, Text},
};

use rules::{Event, Game, Side, Target};
use view::{CARD, Pose, Sprite, color_of};

const BG: Color = Color::hex(0x0F1014);
const MUTED: Color = Color::hex(0x9A9DAA);
const DAMAGE: Color = Color::hex(0xFF6B6B);
const HEAL: Color = Color::hex(0x69DB7C);
const AIM: Color = Color::hex(0xFFD43B);
const LIFT: f32 = 60.0;
const LANTERN: f32 = 96.0;

#[derive(Clone, Copy)]
enum Grab {
    /// A card from the hand.
    Card(u32),
    /// A creature picking its target.
    Aim(u32),
}

/// What the button is for.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Phase {
    /// On the welcome screen.
    Waiting,
    Yours,
    Theirs,
    Over,
}

struct Lantern {
    frame: NodeId,
    health: NodeId,
    shown: Option<i32>,
}

/// A number or a spark that flies off and goes away.
struct Particle {
    node: NodeId,
    at: Vec2,
    speed: Vec2,
    gravity: f32,
    life: f32,
    color: Color,
}

struct Table {
    game: Game,
    sprites: HashMap<u32, Sprite>,
    /// Creatures that are lunging, and where to.
    lunges: HashMap<u32, (Vec2, f32)>,
    /// Dead creatures stay a moment, so the blow that killed them is seen.
    dying: Vec<(Sprite, Vec2, usize, f32)>,
    cards_of: HashMap<u32, usize>,
    particles: Vec<Particle>,
    world: NodeId,
    lanterns: [Lantern; 2],
    aim: NodeId,
    banner: NodeId,
    banner_time: f32,
    energy: NodeId,
    shown_energy: Option<(i32, i32)>,
    aiming: bool,
    button: ButtonHandle,
    /// The phase and window size the button was last set up for.
    button_shown: Option<(Phase, Vec2)>,
    started: bool,
    overlay: Option<NodeId>,
    menu: Option<NodeId>,
    hover: Option<u32>,
    grab: Option<(Grab, Vec2)>,
    cursor: Vec2,
    window: Vec2,
    shake: f32,
    clock: f32,
    last: Instant,
}

impl Table {
    fn lantern_center(&self, side: Side) -> Vec2 {
        let y = match side {
            Side::You => 0.68,
            Side::Foe => 0.24,
        };
        Vec2::new(96.0, self.window.y() * y)
    }

    fn row_y(&self, side: Side) -> f32 {
        let middle = self.window.y() / 2.0;
        match side {
            Side::You => middle + 78.0,
            Side::Foe => middle - 108.0,
        }
    }

    fn rest(&self, side: Side, i: usize) -> Pose {
        let len = self.game.player(side).hand.len();
        let k = i as f32 - (len as f32 - 1.0) / 2.0;
        let (step, y, tilt) = match side {
            Side::You => (80.0, self.window.y() - 92.0 + k * k * 5.0, 5.0),
            Side::Foe => (56.0, 36.0 - k * k * 3.0, -4.0),
        };
        Pose {
            center: Vec2::new(self.window.x() / 2.0 + k * step, y),
            angle: k * tilt,
            layer: 40 + i as u16 * 3,
        }
    }

    fn board_pose(&self, side: Side, i: usize) -> Pose {
        let len = self.game.player(side).board.len();
        let k = i as f32 - (len as f32 - 1.0) / 2.0;
        Pose {
            center: Vec2::new(
                self.window.x() / 2.0 + k * (CARD.x() + 12.0),
                self.row_y(side),
            ),
            angle: 0.0,
            layer: 8 + i as u16 * 3,
        }
    }

    fn center_of(&self, target: Target) -> Vec2 {
        match target {
            Target::Face(side) => self.lantern_center(side),
            Target::Creature(id) => self
                .sprites
                .get(&id)
                .map_or(Vec2::ZERO, |sprite| sprite.center()),
        }
    }

    fn card_under(&self, point: Vec2) -> Option<u32> {
        let hand = &self.game.player(Side::You).hand;
        hand.iter().enumerate().rev().find_map(|(i, held)| {
            let pose = self.rest(Side::You, i);
            let (sin, cos) = (-pose.angle).to_radians().sin_cos();
            let d = point - pose.center;
            let local = Vec2::new(d.x() * cos - d.y() * sin, d.x() * sin + d.y() * cos);
            let half = CARD / 2.0;
            // reaches up to where a lifted card is
            let inside = local.x().abs() <= half.x()
                && local.y() <= half.y()
                && local.y() >= -half.y() - LIFT;
            inside.then_some(held.id)
        })
    }

    fn target_under(&self, point: Vec2) -> Option<Target> {
        let inside = |center: Vec2, size: Vec2| {
            let d = (point - center).abs();
            d.x() <= size.x() / 2.0 && d.y() <= size.y() / 2.0
        };
        let face = Target::Face(Side::Foe);
        if inside(self.center_of(face), Vec2::splat(LANTERN)) {
            return Some(face);
        }
        let board = &self.game.player(Side::Foe).board;
        board.iter().enumerate().find_map(|(i, c)| {
            inside(self.board_pose(Side::Foe, i).center, CARD).then_some(Target::Creature(c.id))
        })
    }

    fn phase(&self) -> Phase {
        match (self.game.winner, self.started, self.game.turn) {
            (Some(_), ..) => Phase::Over,
            (None, false, _) => Phase::Waiting,
            (None, true, Side::You) => Phase::Yours,
            (None, true, Side::Foe) => Phase::Theirs,
        }
    }

    fn your_turn(&self) -> bool {
        self.phase() == Phase::Yours
    }

    fn press_button(&mut self, ui: &mut Ui) {
        match self.phase() {
            Phase::Yours => {
                self.grab = None;
                self.game.end_turn();
                self.react(ui);
            }
            Phase::Over => self.rematch(ui),
            Phase::Waiting | Phase::Theirs => {}
        }
    }

    fn show_button(&mut self, ui: &mut Ui) {
        let shown = (self.phase(), self.window);
        if self.button_shown == Some(shown) {
            return;
        }
        self.button_shown = Some(shown);

        let window = self.window;
        let side = Vec2::new(window.x() - 150.0, window.y() / 2.0 - 36.0);
        let (label, at) = match shown.0 {
            Phase::Over => ("Play again", window / 2.0 + Vec2::new(-60.0, 8.0)),
            _ => ("End turn", side),
        };
        self.button.set_text(ui, label);
        self.button.set_at(ui, at);
        let hidden = matches!(shown.0, Phase::Waiting | Phase::Theirs);
        self.button.set_visible(ui, !hidden);
        // over the shade once the game has ended
        if let Some(f) = ui.frame_mut(self.button.root) {
            f.geometry.layer = if shown.0 == Phase::Over { 210 } else { 2 };
        }
    }

    fn mouse(&mut self, ui: &mut Ui, event: &MouseEvent) {
        self.cursor = event.cursor;
        match event.kind {
            MouseKind::Move => self.hover = self.card_under(event.cursor),
            MouseKind::Press(MouseButton::Left) if self.your_turn() => {
                let own = &self.game.player(Side::You).board;
                let attacker = own.iter().enumerate().find(|&(i, c)| {
                    let d = (event.cursor - self.board_pose(Side::You, i).center).abs();
                    c.ready && d.x() <= CARD.x() / 2.0 && d.y() <= CARD.y() / 2.0
                });
                let grab = match self.card_under(event.cursor) {
                    Some(id) => Some(Grab::Card(id)),
                    None => attacker.map(|(_, c)| Grab::Aim(c.id)),
                };
                self.grab = grab.map(|grab| (grab, event.cursor));
            }
            MouseKind::Release(MouseButton::Left) => {
                if let Some((grab, from)) = self.grab.take() {
                    self.drop_on(grab, from, event.cursor);
                    self.react(ui);
                }
            }
            _ => {}
        }
    }

    fn drop_on(&mut self, grab: Grab, from: Vec2, at: Vec2) {
        let target = self.target_under(at);
        match grab {
            Grab::Aim(id) => {
                if let Some(target) = target {
                    self.game.attack(id, target);
                }
            }
            Grab::Card(id) => {
                // it has to leave the hand to count
                if at.y() < self.window.y() - 190.0 && from.y() - at.y() > 40.0 {
                    self.game.play(id, target);
                }
            }
        }
    }

    /// Turns what happened in the game into motion.
    fn react(&mut self, ui: &mut Ui) {
        for event in std::mem::take(&mut self.game.events) {
            match event {
                Event::Attacked { from, to } => {
                    self.lunges.insert(from, (self.center_of(to), 0.16));
                    self.shake = 6.0;
                }
                Event::Cast { side, to } => {
                    let from = self.lantern_center(side);
                    let way = self.center_of(to) - from;
                    for i in 0..14 {
                        let spread = Vec2::splat((i as f32 - 7.0) * 9.0);
                        self.spark(ui, from, way * 2.2 + spread, 0.0, DAMAGE, 0.45);
                    }
                    self.shake = 8.0;
                }
                Event::Damaged { target, amount } => {
                    let at = self.center_of(target);
                    self.number(ui, at, &format!("-{amount}"), DAMAGE);
                }
                Event::Healed { side, amount } => {
                    let at = self.lantern_center(side);
                    self.number(ui, at, &format!("+{amount}"), HEAL);
                }
                Event::Turn(side) => {
                    let text = match side {
                        Side::You => "Your turn",
                        Side::Foe => "Their turn",
                    };
                    Text::set_text(ui, self.banner, text);
                    self.banner_time = 1.1;
                }
            }
        }
        if let Some(winner) = self.game.winner
            && self.overlay.is_none()
        {
            self.banner_time = 0.0;
            let text = match winner {
                Side::You => "Your lantern still burns",
                Side::Foe => "Your lantern went out",
            };
            self.overlay = Some(self.game_over(ui, text));
        }
    }

    fn game_over(&self, ui: &mut Ui, text: &str) -> NodeId {
        let window = self.window;
        let mut shade =
            Frame::new(Size::Fill, Size::Fill, Color::rgba(0, 0, 0, 170)).block_input(true);
        shade.geometry.layer = 200;
        let shade = ui.frame(shade);
        ui.child_of(shade, |ui| {
            Text::new(text)
                .font_size(32.0)
                .width(Size::Px(window.x()))
                .height(Size::Px(48.0))
                .align(TextAlign::Center)
                .selectable(false)
                .at(Vec2::new(0.0, window.y() / 2.0 - 70.0))
                .build(ui);
        });
        shade
    }

    fn rematch(&mut self, ui: &mut Ui) {
        if let Some(overlay) = self.overlay.take() {
            ui.remove_element(overlay);
        }
        for (_, sprite) in self.sprites.drain() {
            sprite.remove(ui);
        }
        self.game = Game::new(seed());
        self.started = true;
        self.lunges.clear();
        self.grab = None;
        self.react(ui);
    }

    fn spark(&mut self, ui: &mut Ui, at: Vec2, speed: Vec2, gravity: f32, color: Color, life: f32) {
        let mut node = self.world;
        ui.child_of(self.world, |ui| {
            let mut dot = Frame::new(Size::Px(9.0), Size::Px(9.0), color)
                .circle()
                .at(at);
            dot.geometry.layer = 130;
            node = ui.frame(dot);
        });
        self.particles.push(Particle {
            node,
            at,
            speed,
            gravity,
            life,
            color,
        });
    }

    fn number(&mut self, ui: &mut Ui, center: Vec2, text: &str, color: Color) {
        let at = center - Vec2::new(40.0, 20.0);
        let mut node = self.world;
        ui.child_of(self.world, |ui| {
            node = Text::new(text)
                .font_size(30.0)
                .bold()
                .color(color)
                .width(Size::Px(80.0))
                .height(Size::Px(44.0))
                .align(TextAlign::Center)
                .selectable(false)
                .at(at)
                .build(ui);
            if let Some(t) = ui.text_mut(node) {
                t.geometry.layer = 140;
            }
        });
        self.particles.push(Particle {
            node,
            at,
            speed: Vec2::new(0.0, -50.0),
            gravity: 0.0,
            life: 0.9,
            color,
        });
    }

    /// Returns whether another frame is needed.
    fn tick(&mut self, ui: &mut Ui) -> bool {
        let now = Instant::now();
        let dt = (now - self.last).as_secs_f32().min(1.0 / 30.0);
        self.last = now;
        self.clock += dt;

        if self.window != ui.window_size() {
            self.window = ui.window_size();
            self.arrange(ui);
        }
        if self.started && !self.game.events.is_empty() {
            self.react(ui);
        }

        let mut moving = self.animate_cards(ui, dt);
        moving |= self.animate_dying(ui, dt);
        moving |= self.animate_particles(ui, dt);
        moving |= self.animate_world(ui, dt);
        self.show_state(ui);
        self.show_button(ui);
        moving
    }

    fn arrange(&mut self, ui: &mut Ui) {
        for side in [Side::You, Side::Foe] {
            let at = self.lantern_center(side) - Vec2::splat(LANTERN / 2.0);
            if let Some(f) = ui.frame_mut(self.lanterns[side as usize].frame) {
                f.geometry.offset = at;
            }
        }
        if let Some(t) = ui.text_mut(self.energy) {
            t.geometry.offset = self.lantern_center(Side::You) + Vec2::new(-80.0, 60.0);
        }
    }

    fn animate_cards(&mut self, ui: &mut Ui, dt: f32) -> bool {
        let mut wanted: Vec<(u32, usize, bool, Pose)> = Vec::new();
        for side in [Side::You, Side::Foe] {
            let player = self.game.player(side);
            for (i, held) in player.hand.iter().enumerate() {
                let mut pose = self.rest(side, i);
                if side == Side::You {
                    match self.grab {
                        Some((Grab::Card(id), from)) if id == held.id => {
                            pose.center = pose.center + (self.cursor - from);
                            let speed = self.sprites.get(&id).map_or(0.0, Sprite::speed_x);
                            pose.angle = (speed * 0.025).clamp(-25.0, 25.0);
                            pose.layer = 110;
                        }
                        None if self.hover == Some(held.id) => {
                            pose.center = pose.center - Vec2::new(0.0, LIFT);
                            pose.angle = 0.0;
                            pose.layer = 100;
                        }
                        _ => {}
                    }
                }
                wanted.push((held.id, held.card, side == Side::You, pose));
            }
            for (i, creature) in player.board.iter().enumerate() {
                let mut pose = self.board_pose(side, i);
                if let Some(&(to, _)) = self.lunges.get(&creature.id) {
                    pose.center = pose.center + (to - pose.center) * 0.8;
                    pose.layer = 90;
                }
                wanted.push((creature.id, creature.card, true, pose));
            }
        }

        // what the game no longer has is dead or used up
        let gone: Vec<u32> = self
            .sprites
            .keys()
            .copied()
            .filter(|id| !wanted.iter().any(|w| w.0 == *id))
            .collect();
        for id in gone {
            if let Some(sprite) = self.sprites.remove(&id) {
                let card = self.cards_of.get(&id).copied().unwrap_or(0);
                let to = self
                    .lunges
                    .get(&id)
                    .map_or(sprite.center(), |lunge| lunge.0);
                self.dying.push((sprite, to, card, 0.22));
            }
        }

        let mut moving = !self.lunges.is_empty();
        for (id, card, face_up, pose) in wanted {
            // the computer's cards turn over when played
            let from = match self.sprites.get(&id) {
                Some(sprite) if sprite.face_up == face_up => None,
                Some(sprite) => Some(sprite.center()),
                None => Some(Vec2::new(self.window.x() + CARD.x(), pose.center.y())),
            };
            if let Some(from) = from {
                if let Some(old) = self.sprites.remove(&id) {
                    old.remove(ui);
                }
                let sprite = Sprite::new(ui, self.world, card, face_up, from);
                self.sprites.insert(id, sprite);
                self.cards_of.insert(id, card);
            }
            if let Some(sprite) = self.sprites.get_mut(&id) {
                moving |= sprite.animate(ui, pose, dt);
                if let Some((side, creature)) = self.game.creature(id) {
                    let can_act = side == Side::You && self.your_turn() && creature.ready;
                    let creature = *creature;
                    if let Some(sprite) = self.sprites.get_mut(&id) {
                        sprite.update(ui, &creature, can_act);
                    }
                }
            }
        }
        self.lunges.retain(|_, (_, time)| {
            *time -= dt;
            *time > 0.0
        });
        moving
    }

    fn animate_dying(&mut self, ui: &mut Ui, dt: f32) -> bool {
        let mut i = 0;
        while i < self.dying.len() {
            let (sprite, to, _, time) = &mut self.dying[i];
            *time -= dt;
            let pose = Pose {
                center: *to,
                angle: 20.0,
                layer: 95,
            };
            sprite.animate(ui, pose, dt);
            if *time > 0.0 {
                i += 1;
                continue;
            }
            let (sprite, _, card, _) = self.dying.swap_remove(i);
            let at = sprite.center();
            sprite.remove(ui);
            for n in 0..18 {
                let (sin, cos) = (n as f32 * 0.349).sin_cos();
                let speed = Vec2::new(cos, sin) * (120.0 + (n % 5) as f32 * 40.0);
                self.spark(ui, at, speed, 500.0, color_of(card), 0.7);
            }
        }
        !self.dying.is_empty()
    }

    fn animate_particles(&mut self, ui: &mut Ui, dt: f32) -> bool {
        self.particles.retain_mut(|p| {
            p.life -= dt;
            if p.life <= 0.0 {
                ui.remove_element(p.node);
                return false;
            }
            p.speed = p.speed + Vec2::new(0.0, p.gravity * dt);
            p.at = p.at + p.speed * dt;
            let [r, g, b, _] = p.color.get_color();
            let alpha = (p.life * 3.0).min(1.0);
            let color = Color::rgba(byte(r), byte(g), byte(b), byte(alpha));
            if let Some(f) = ui.frame_mut(p.node) {
                f.geometry.offset = p.at;
                f.style.color = color;
                f.style.border_color = color;
            } else if let Some(t) = ui.text_mut(p.node) {
                t.geometry.offset = p.at;
            }
            true
        });
        !self.particles.is_empty()
    }

    /// Screen shake, the banner and the aiming line.
    fn animate_world(&mut self, ui: &mut Ui, dt: f32) -> bool {
        let shaking = self.shake > 0.0;
        if shaking {
            self.shake = (self.shake - dt * 30.0).max(0.0);
            let t = self.clock * 70.0;
            if let Some(f) = ui.frame_mut(self.world) {
                f.geometry.offset = Vec2::new(t.sin(), (t * 1.7).cos()) * self.shake;
            }
        }

        let announcing = self.banner_time > 0.0;
        if announcing {
            self.banner_time -= dt;
            let t = (1.1 - self.banner_time) / 1.1;
            // quick in, a pause, quick out
            let x = (2.0 * t - 1.0).powi(5) * self.window.x() * 0.7;
            let visible = self.banner_time > 0.0;
            if let Some(text) = ui.text_mut(self.banner) {
                text.visible = visible;
                text.geometry.offset = Vec2::new(x, self.window.y() / 2.0 - 40.0);
            }
        }

        match self.grab {
            Some((Grab::Aim(id), _)) => {
                let from = self.center_of(Target::Creature(id));
                let way = self.cursor - from;
                let length = (way.x() * way.x() + way.y() * way.y()).sqrt();
                if let Some(f) = ui.frame_mut(self.aim) {
                    self.aiming = true;
                    f.visible = true;
                    f.geometry.width = Size::Px(length);
                    f.geometry.offset = from + way / 2.0 - Vec2::new(length / 2.0, 3.0);
                    f.geometry.rotation = way.y().atan2(way.x()).to_degrees();
                }
            }
            _ => {
                if std::mem::take(&mut self.aiming)
                    && let Some(f) = ui.frame_mut(self.aim)
                {
                    f.visible = false;
                }
            }
        }
        shaking || announcing
    }

    fn show_state(&mut self, ui: &mut Ui) {
        for side in [Side::You, Side::Foe] {
            let health = self.game.player(side).health.max(0);
            let lantern = &mut self.lanterns[side as usize];
            if lantern.shown != Some(health) {
                lantern.shown = Some(health);
                Text::set_text(ui, lantern.health, &health.to_string());
            }
        }
        let you = self.game.player(Side::You);
        let energy = (you.energy, you.max_energy);
        if self.shown_energy != Some(energy) {
            self.shown_energy = Some(energy);
            let text = format!("Energy {} / {}", energy.0, energy.1);
            Text::set_text(ui, self.energy, &text);
        }
    }

    /// The computer's move, one thing at a time so it can be followed.
    fn think(&mut self, ui: &mut Ui) -> bool {
        if self.game.turn != Side::Foe || self.game.winner.is_some() {
            return false;
        }
        if !self.game.act() {
            self.game.end_turn();
        }
        self.react(ui);
        true
    }
}

fn byte(channel: f32) -> u8 {
    (channel.clamp(0.0, 1.0) * 255.0) as u8
}

fn seed() -> u64 {
    SystemTime::now()
        .duration_since(SystemTime::UNIX_EPOCH)
        .map_or(1, |d| d.as_nanos() as u64)
}

fn lantern(ui: &mut Ui, color: Color) -> Lantern {
    let mut health = None;
    let frame = Panel::new(Size::Px(LANTERN), Size::Px(LANTERN), color)
        .circle()
        .border(4.0, Color::hex(0xFFD8A8))
        .shadow(Vec2::ZERO, 30.0, Color::rgba(255, 170, 60, 110))
        .build(ui, |ui| {
            health = Some(
                Text::new("")
                    .font_size(34.0)
                    .bold()
                    .width(Size::Px(LANTERN))
                    .height(Size::Px(48.0))
                    .align(TextAlign::Center)
                    .selectable(false)
                    .at(Vec2::new(0.0, 24.0))
                    .build(ui),
            );
        });
    Lantern {
        frame,
        health: health.unwrap_or(frame),
        shown: None,
    }
}

type Shared = Rc<RefCell<Option<Table>>>;

/// The welcome screen, over the table until Play is pressed.
fn welcome(ui: &mut Ui, table: &Shared, waker: &Waker) -> NodeId {
    let mut shade =
        Frame::new(Size::Fill, Size::Fill, Color::rgba(10, 11, 15, 238)).block_input(true);
    shade.geometry.layer = 220;
    let shade = ui.frame(shade);

    let line = |ui: &mut Ui, text: &str, size: f32, color: Color| {
        Text::new(text)
            .font_size(size)
            .color(color)
            .width(Size::Px(600.0))
            .align(TextAlign::Center)
            .selectable(false)
            .build(ui);
    };
    let (table, waker) = (table.clone(), waker.clone());
    ui.child_of(shade, |ui| {
        let column = StackLayout::vertical(Size::Fill, Size::Fill)
            .gap(14.0)
            .align(Align::Center)
            .justify(Justify::Center);
        ui.stack(column, |ui| {
            Circle::new(72.0, Color::hex(0xD9480F))
                .border(4.0, Color::hex(0xFFD8A8))
                .shadow(Vec2::ZERO, 44.0, Color::rgba(255, 170, 60, 150))
                .build(ui);
            line(ui, "Lantern Duel", 52.0, Color::hex(0xFFFFFF));
            line(
                ui,
                "Put out their lantern before they put out yours.",
                18.0,
                MUTED,
            );
            line(
                ui,
                "Drag a card up to play it, or a burn onto an enemy.",
                14.0,
                MUTED,
            );
            line(
                ui,
                "Drag a green creature onto an enemy to attack.",
                14.0,
                MUTED,
            );
            line(ui, "Guards must be attacked first.", 14.0, MUTED);

            Button::new("Play", 180.0, 44.0)
                .on_click(move |ui| {
                    with(&table, &waker, |t| {
                        if let Some(menu) = t.menu.take() {
                            ui.remove_element(menu);
                            t.started = true;
                        }
                    });
                })
                .build(ui);
            Button::new("Quit", 180.0, 44.0)
                .style(ButtonStyle {
                    background: Color::hex(0x22242C),
                    hover: Color::hex(0x2E313B),
                    ..ButtonStyle::default()
                })
                .on_click(|ui| ui.close())
                .build(ui);
        });
    });
    shade
}

fn with(table: &Shared, waker: &Waker, f: impl FnOnce(&mut Table)) {
    if let Some(table) = table.borrow_mut().as_mut() {
        f(table);
        waker.request_redraw();
    }
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut app = App::new()
        .set_app_title("Lantern Duel")
        .set_window_size(1100.0, 760.0)
        .set_min_window_size(900.0, 680.0);
    let waker = app.waker();

    app.setup(|ui| {
        let table: Shared = Rc::default();
        let root = Panel::new(Size::Fill, Size::Fill, BG).build(ui, |_| {});
        let mut built = None;

        ui.child_of(root, |ui| {
            let world = Panel::new(Size::Fill, Size::Fill, BG).build(ui, |_| {});
            ui.child_of(world, |ui| {
                Text::new("Drag cards up to play. Drag a green creature onto an enemy to attack.")
                    .font_size(13.0)
                    .color(MUTED)
                    .selectable(false)
                    .at(Vec2::new(16.0, 12.0))
                    .build(ui);
                let lanterns = [
                    lantern(ui, Color::hex(0xD9480F)),
                    lantern(ui, Color::hex(0x5F3DC4)),
                ];
                let energy = Text::new("")
                    .font_size(18.0)
                    .color(Color::hex(0x3FA9FF))
                    .width(Size::Px(160.0))
                    .align(TextAlign::Center)
                    .selectable(false)
                    .build(ui);

                let (state, wake) = (table.clone(), waker.clone());
                let button = Button::new("End turn", 120.0, 40.0)
                    .on_click(move |ui| {
                        with(&state, &wake, |t| t.press_button(ui));
                    })
                    .build(ui);

                let mut aim = Frame::new(Size::Px(0.0), Size::Px(6.0), AIM)
                    .radius(3)
                    .visible(false);
                aim.geometry.layer = 120;
                let aim = ui.frame(aim);
                let banner = Text::new("")
                    .font_size(44.0)
                    .bold()
                    .height(Size::Px(64.0))
                    .align(TextAlign::Center)
                    .selectable(false)
                    .visible(false)
                    .build(ui);
                if let Some(t) = ui.text_mut(banner) {
                    t.geometry.layer = 150;
                }

                built = Some(Table {
                    game: Game::new(seed()),
                    sprites: HashMap::new(),
                    lunges: HashMap::new(),
                    dying: Vec::new(),
                    cards_of: HashMap::new(),
                    particles: Vec::new(),
                    world,
                    lanterns,
                    aim,
                    banner,
                    banner_time: 0.0,
                    energy,
                    shown_energy: None,
                    aiming: false,
                    button,
                    button_shown: None,
                    started: false,
                    overlay: None,
                    menu: None,
                    hover: None,
                    grab: None,
                    cursor: Vec2::ZERO,
                    window: Vec2::ZERO,
                    shake: 0.0,
                    clock: 0.0,
                    last: Instant::now(),
                });
            });
        });
        *table.borrow_mut() = built;
        let menu = welcome(ui, &table, &waker);
        if let Some(t) = table.borrow_mut().as_mut() {
            t.menu = Some(menu);
        }

        let (state, wake) = (table.clone(), waker.clone());
        ui.on_mouse_event(move |ui, event| {
            with(&state, &wake, |t| {
                if t.overlay.is_none() && t.menu.is_none() {
                    t.mouse(ui, event);
                }
            });
        });

        let (state, wake) = (table.clone(), waker.clone());
        ui.every(root, Duration::from_millis(750), move |ui, _| {
            if let Some(t) = state.borrow_mut().as_mut()
                && t.think(ui)
            {
                wake.request_redraw();
            }
        });

        ui.add_on_draw(move |ui| {
            if let Some(t) = table.borrow_mut().as_mut()
                && t.tick(ui)
            {
                waker.request_redraw();
            }
        });
    });

    app.run()
}
