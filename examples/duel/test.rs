use crate::rules::{CARDS, Event, Game, HEALTH, Held, Side, Target};

fn card(name: &str) -> usize {
    CARDS.iter().position(|c| c.name == name).unwrap()
}

fn give(game: &mut Game, id: u32, name: &str) {
    game.deal(Held {
        id,
        card: card(name),
    });
}

/// Passes until both sides have plenty of energy and empty hands.
fn late_game() -> Game {
    let mut game = Game::new(7);
    for _ in 0..16 {
        game.end_turn();
    }
    game.empty_hands();
    game
}

#[test]
fn guards_are_attacked_first_and_swift_attacks_at_once() {
    let mut game = late_game();
    give(&mut game, 100, "Moss Golem");
    assert!(game.play(100, None));
    game.end_turn();
    give(&mut game, 101, "Ember Fox");
    give(&mut game, 102, "Lantern Moth");
    assert!(game.play(101, None) && game.play(102, None));

    assert!(!game.can_attack(102, Target::Creature(100)));
    assert!(!game.can_attack(101, Target::Face(Side::You)));
    assert!(game.attack(101, Target::Creature(100)));
    assert!(game.creature(101).is_none());
    assert_eq!(game.creature(100).unwrap().1.health, 3);
}

#[test]
fn a_burn_can_end_the_game() {
    let mut game = late_game();
    game.hurt(Side::Foe, HEALTH - 3);
    give(&mut game, 100, "Cinder");
    assert!(!game.play(100, Some(Target::Face(Side::You))));
    assert!(game.play(100, Some(Target::Face(Side::Foe))));
    assert_eq!(game.winner, Some(Side::You));
    assert!(game.events.contains(&Event::Cast {
        side: Side::You,
        to: Target::Face(Side::Foe),
    }));
}

#[test]
fn games_played_by_the_computer_end() {
    for seed in 1..40 {
        let mut game = Game::new(seed);
        for _ in 0..2000 {
            if !game.act() {
                game.end_turn();
            }
        }
        assert!(game.winner.is_some(), "seed {seed}");
    }
}

#[test]
fn a_turn_with_nothing_to_do_is_noticed() {
    let mut game = late_game();
    assert!(!game.can_move());
    give(&mut game, 100, "Soft Rain");
    assert!(!game.can_move(), "nothing to heal");
    game.hurt(Side::You, 5);
    assert!(game.can_move());
    game.empty_hands();

    give(&mut game, 101, "Ember Fox");
    assert!(game.can_move());
    assert!(game.play(101, None));
    // swift, so it can still attack
    assert!(game.can_move());
    assert!(game.attack(101, Target::Face(Side::Foe)));
    assert!(!game.can_move());
}
