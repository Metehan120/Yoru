//! The game without any of the UI.

pub const HEALTH: i32 = 20;
pub const MAX_ENERGY: i32 = 8;
pub const HAND_MAX: usize = 7;
pub const BOARD_MAX: usize = 6;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Kind {
    Creature {
        attack: i32,
        health: i32,
        guard: bool,
        swift: bool,
    },
    /// Damages an enemy creature or lantern.
    Burn(i32),
    /// Heals your own lantern.
    Heal(i32),
}

pub struct Card {
    pub name: &'static str,
    pub cost: i32,
    pub kind: Kind,
}

const fn creature(name: &'static str, cost: i32, attack: i32, health: i32) -> Card {
    Card {
        name,
        cost,
        kind: Kind::Creature {
            attack,
            health,
            guard: false,
            swift: false,
        },
    }
}

const fn keyword(mut card: Card, with_guard: bool, with_swift: bool) -> Card {
    if let Kind::Creature { attack, health, .. } = card.kind {
        card.kind = Kind::Creature {
            attack,
            health,
            guard: with_guard,
            swift: with_swift,
        };
    }
    card
}

pub const CARDS: [Card; 10] = [
    keyword(creature("Ember Fox", 1, 2, 1), false, true),
    creature("Lantern Moth", 1, 1, 3),
    creature("Tide Caller", 2, 2, 3),
    creature("Night Bloom", 2, 3, 2),
    keyword(creature("Moss Golem", 3, 2, 5), true, false),
    keyword(creature("Storm Kite", 3, 3, 2), false, true),
    creature("Iron Heron", 4, 4, 5),
    keyword(creature("Old Warden", 5, 4, 7), true, false),
    Card {
        name: "Cinder",
        cost: 2,
        kind: Kind::Burn(3),
    },
    Card {
        name: "Soft Rain",
        cost: 2,
        kind: Kind::Heal(4),
    },
];

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Side {
    You,
    Foe,
}

impl Side {
    pub fn other(self) -> Self {
        match self {
            Side::You => Side::Foe,
            Side::Foe => Side::You,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Target {
    Face(Side),
    Creature(u32),
}

/// What happened, for the UI to show.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Event {
    Attacked { from: u32, to: Target },
    Cast { side: Side, to: Target },
    Damaged { target: Target, amount: i32 },
    Healed { side: Side, amount: i32 },
    Turn(Side),
}

#[derive(Clone, Copy)]
pub struct Held {
    pub id: u32,
    pub card: usize,
}

#[derive(Clone, Copy)]
pub struct Creature {
    pub id: u32,
    pub card: usize,
    pub attack: i32,
    pub health: i32,
    pub guard: bool,
    pub ready: bool,
}

#[derive(Default)]
pub struct Player {
    pub health: i32,
    pub energy: i32,
    pub max_energy: i32,
    pub hand: Vec<Held>,
    pub board: Vec<Creature>,
}

pub struct Game {
    players: [Player; 2],
    pub turn: Side,
    pub winner: Option<Side>,
    pub events: Vec<Event>,
    next: u32,
    seed: u64,
}

impl Game {
    pub fn new(seed: u64) -> Self {
        let player = || Player {
            health: HEALTH,
            ..Player::default()
        };
        let mut game = Self {
            players: [player(), player()],
            turn: Side::You,
            winner: None,
            events: Vec::new(),
            next: 0,
            seed: seed | 1,
        };
        for _ in 0..3 {
            game.draw(Side::You);
            game.draw(Side::Foe);
        }
        game.begin(Side::You);
        game
    }

    pub fn player(&self, side: Side) -> &Player {
        &self.players[side as usize]
    }

    fn player_mut(&mut self, side: Side) -> &mut Player {
        &mut self.players[side as usize]
    }

    fn random(&mut self) -> u64 {
        self.seed ^= self.seed << 13;
        self.seed ^= self.seed >> 7;
        self.seed ^= self.seed << 17;
        self.seed
    }

    fn draw(&mut self, side: Side) {
        let card = (self.random() % CARDS.len() as u64) as usize;
        if self.player(side).hand.len() < HAND_MAX {
            self.next += 1;
            let id = self.next;
            self.player_mut(side).hand.push(Held { id, card });
        }
    }

    fn begin(&mut self, side: Side) {
        self.turn = side;
        let player = self.player_mut(side);
        player.max_energy = (player.max_energy + 1).min(MAX_ENERGY);
        player.energy = player.max_energy;
        player.board.iter_mut().for_each(|c| c.ready = true);
        self.draw(side);
        self.events.push(Event::Turn(side));
    }

    #[cfg(test)]
    pub fn deal(&mut self, held: Held) {
        let side = self.turn;
        self.player_mut(side).hand.push(held);
    }

    #[cfg(test)]
    pub fn empty_hands(&mut self) {
        self.players.iter_mut().for_each(|p| p.hand.clear());
    }

    #[cfg(test)]
    pub fn hurt(&mut self, side: Side, amount: i32) {
        self.player_mut(side).health -= amount;
    }

    pub fn end_turn(&mut self) {
        if self.winner.is_none() {
            self.begin(self.turn.other());
        }
    }

    pub fn creature(&self, id: u32) -> Option<(Side, &Creature)> {
        [Side::You, Side::Foe].into_iter().find_map(|side| {
            let found = self.player(side).board.iter().find(|c| c.id == id)?;
            Some((side, found))
        })
    }

    fn is_enemy(&self, target: Target) -> bool {
        match target {
            Target::Face(side) => side != self.turn,
            Target::Creature(id) => self.creature(id).is_some_and(|(s, _)| s != self.turn),
        }
    }

    /// Plays a card from the hand of whoever's turn it is. Only burns need a target.
    pub fn play(&mut self, id: u32, target: Option<Target>) -> bool {
        let side = self.turn;
        let player = self.player(side);
        let Some(at) = player.hand.iter().position(|h| h.id == id) else {
            return false;
        };
        let card = player.hand[at].card;
        let Card { cost, kind, .. } = CARDS[card];
        if self.winner.is_some() || cost > player.energy {
            return false;
        }
        match kind {
            Kind::Creature { .. } if player.board.len() >= BOARD_MAX => return false,
            Kind::Burn(_) if !target.is_some_and(|t| self.is_enemy(t)) => return false,
            _ => {}
        }

        let player = self.player_mut(side);
        player.energy -= cost;
        player.hand.remove(at);
        match kind {
            Kind::Creature {
                attack,
                health,
                guard,
                swift,
            } => player.board.push(Creature {
                id,
                card,
                attack,
                health,
                guard,
                ready: swift,
            }),
            Kind::Burn(amount) => {
                if let Some(to) = target {
                    self.events.push(Event::Cast { side, to });
                    self.damage(to, amount);
                }
            }
            Kind::Heal(amount) => {
                let healed = amount.min(HEALTH - player.health);
                player.health += healed;
                self.events.push(Event::Healed {
                    side,
                    amount: healed,
                });
            }
        }
        self.settle();
        true
    }

    /// Guards have to be attacked first.
    pub fn can_attack(&self, from: u32, to: Target) -> bool {
        let ready = self
            .creature(from)
            .is_some_and(|(side, c)| side == self.turn && c.ready);
        let guards = &self.player(self.turn.other()).board;
        let allowed = !guards.iter().any(|c| c.guard)
            || matches!(to, Target::Creature(id) if guards.iter().any(|c| c.id == id && c.guard));
        self.winner.is_none() && ready && allowed && self.is_enemy(to)
    }

    pub fn attack(&mut self, from: u32, to: Target) -> bool {
        if !self.can_attack(from, to) {
            return false;
        }
        let side = self.turn;
        let Some(attacker) = self
            .player_mut(side)
            .board
            .iter_mut()
            .find(|c| c.id == from)
        else {
            return false;
        };
        attacker.ready = false;
        let dealt = attacker.attack;
        let returned = match to {
            Target::Creature(id) => self.creature(id).map_or(0, |(_, c)| c.attack),
            Target::Face(_) => 0,
        };
        self.events.push(Event::Attacked { from, to });
        self.damage(to, dealt);
        if returned > 0 {
            self.damage(Target::Creature(from), returned);
        }
        self.settle();
        true
    }

    fn damage(&mut self, target: Target, amount: i32) {
        match target {
            Target::Face(side) => self.player_mut(side).health -= amount,
            Target::Creature(id) => {
                let boards = self.players.iter_mut().flat_map(|p| p.board.iter_mut());
                for creature in boards.filter(|c| c.id == id) {
                    creature.health -= amount;
                }
            }
        }
        self.events.push(Event::Damaged { target, amount });
    }

    fn settle(&mut self) {
        for player in &mut self.players {
            player.board.retain(|c| c.health > 0);
        }
        for side in [Side::You, Side::Foe] {
            if self.player(side).health <= 0 && self.winner.is_none() {
                self.winner = Some(side.other());
            }
        }
    }

    /// Whether whoever's turn it is can still do something that matters.
    pub fn can_move(&self) -> bool {
        let player = self.player(self.turn);
        let useful = |held: &Held| {
            let card = &CARDS[held.card];
            card.cost <= player.energy
                && match card.kind {
                    Kind::Creature { .. } => player.board.len() < BOARD_MAX,
                    Kind::Burn(_) => true,
                    // nothing to heal at full health
                    Kind::Heal(_) => player.health < HEALTH,
                }
        };
        self.winner.is_none()
            && (player.board.iter().any(|c| c.ready) || player.hand.iter().any(useful))
    }

    /// Does one thing for whoever's turn it is. False when there is nothing left to do.
    pub fn act(&mut self) -> bool {
        if self.winner.is_some() {
            return false;
        }
        self.act_with_cards() || self.act_with_creatures()
    }

    fn act_with_cards(&mut self) -> bool {
        let foe = self.turn.other();
        let mut hand = self.player(self.turn).hand.clone();
        // the expensive ones first
        hand.sort_by_key(|h| -CARDS[h.card].cost);
        hand.into_iter().any(|held| match CARDS[held.card].kind {
            Kind::Creature { .. } => self.play(held.id, None),
            Kind::Burn(amount) => {
                let target = self
                    .player(foe)
                    .board
                    .iter()
                    .filter(|c| c.health <= amount)
                    .max_by_key(|c| c.attack)
                    .map_or(Target::Face(foe), |c| Target::Creature(c.id));
                self.play(held.id, Some(target))
            }
            Kind::Heal(amount) => {
                self.player(self.turn).health <= HEALTH - amount && self.play(held.id, None)
            }
        })
    }

    fn act_with_creatures(&mut self) -> bool {
        let foe = self.turn.other();
        let ready: Vec<Creature> = self
            .player(self.turn)
            .board
            .iter()
            .copied()
            .filter(|c| c.ready)
            .collect();
        let Some(attacker) = ready.first() else {
            return false;
        };
        let enemies = &self.player(foe).board;
        let guard = enemies.iter().find(|c| c.guard);
        // a kill it survives
        let trade = enemies
            .iter()
            .find(|c| c.health <= attacker.attack && c.attack < attacker.health);
        let lethal = ready.iter().map(|c| c.attack).sum::<i32>() >= self.player(foe).health;
        let target = match (guard, trade) {
            (Some(guard), _) => Target::Creature(guard.id),
            (None, Some(trade)) if !lethal => Target::Creature(trade.id),
            _ => Target::Face(foe),
        };
        self.attack(attacker.id, target)
    }
}
