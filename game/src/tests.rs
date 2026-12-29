//! The rules, without a disc.
use crate::{
    fight::*,
    roster::{AIRS, Air, WEAPONS, uses},
};
use glam::Vec2;
use kumite_sdk::button::*;

const RADIUS: f32 = 5.;

fn started(weapon: usize) -> Fight {
    let mut f = Fight::new(&[weapon, 0], false, RADIUS, 2, 0);
    while f.phase != Phase::Fight {
        f.tick(&[0; 2]);
    }
    f
}
/// Presses `pad` for one tick, then waits.
fn press(f: &mut Fight, pad: u16, ticks: u16) -> Vec<Event> {
    (0..ticks).filter_map(|t| f.tick(&[if t == 0 { pad } else { 0 }, 0])).collect()
}
fn close(f: &mut Fight) {
    f.players[0].pos = Vec2::new(-0.5, 0.);
    f.players[1].pos = Vec2::new(0.5, 0.);
}

#[test]
fn quick_cuts_wound_and_heavy_ones_kill_with_every_weapon() {
    for weapon in 0..WEAPONS.len() {
        for stance in 0..3 {
            let mut f = started(weapon);
            for _ in 0..stance {
                press(&mut f, 4, 30);
            }
            assert_eq!(f.players[0].stance, stance);
            close(&mut f);
            press(&mut f, 1, 80);
            assert_eq!((f.players[1].wounds, f.phase), (1, Phase::Fight), "weapon {weapon}, stance {stance}");
            let mut f = started(weapon);
            f.players[0].stance = stance;
            close(&mut f);
            press(&mut f, 2, 60);
            assert!(f.players[1].dead() && f.wins == [1, 0], "weapon {weapon}, stance {stance}");
            press(&mut f, 0, 120);
            let gap = f.players[0].pos.distance(f.players[1].pos);
            assert!(gap >= 1.9, "the winner kneels {gap} m from the fallen");
        }
    }
}

#[test]
fn a_strike_misses_from_afar_and_beside() {
    let mut f = started(0);
    press(&mut f, 1, 60);
    assert_eq!(f.players[1].wounds, 0);
    close(&mut f);
    f.tick(&[2, 0]);
    f.players[1].pos = Vec2::new(0.3, 0.9);
    press(&mut f, 0, 60);
    assert_eq!(f.players[1].wounds, 0);
}

#[test]
fn a_parry_is_a_matter_of_time_and_opens_the_attacker() {
    let hit = WEAPONS[0].stances[0].strikes[1].hit * 2;
    for (at, parried) in [(hit - 10, true), (1, false)] {
        let mut f = started(0);
        close(&mut f);
        for t in 0..hit + 10 {
            f.tick(&[if t == 0 { 2 } else { 0 }, if t == at { 8 } else { 0 }]);
        }
        assert_eq!(f.players[1].dead(), !parried, "parry at {at}");
        assert_eq!(f.players[0].action == Action::Repelled, parried);
        if parried {
            for t in 0..REPELLED {
                f.tick(&[8, if t == 2 { 1 } else { 0 }]);
            }
            assert_eq!(f.players[0].wounds, 1, "a quick cut follows a parry");
        }
    }
}

#[test]
fn both_can_kill_each_other_and_then_nobody_wins() {
    let mut f = started(0);
    close(&mut f);
    f.tick(&[2, 2]);
    press(&mut f, 0, 60);
    assert!(f.players.iter().all(|p| p.dead()) && f.wins == [0, 0]);
    press(&mut f, 0, 290);
    assert!(matches!(f.phase, Phase::Ready(_)) && f.players.iter().all(|p| p.wounds == 0));
}

#[test]
fn directions_follow_the_screen_and_nobody_leaves_the_ground() {
    let mut f = started(0);
    f.tick(&[RIGHT, 0]);
    assert_eq!(f.players[0].action, Action::Walk(Way::Forward));
    // The camera stands at +Z of fighters on the X axis, so up is -Z.
    let before = f.players[0].pos;
    f.tick(&[UP, 0]);
    assert!(f.players[0].pos.y < before.y && f.players[0].action == Action::Walk(Way::Left));
    f.tick(&[0, UP]);
    assert_eq!(f.players[1].action, Action::Walk(Way::Right));
    for t in 0..900 {
        f.tick(&[LEFT | if t % 2 == 0 { TAG } else { 0 }, RIGHT]);
        assert!(f.players.iter().all(|p| p.pos.length() < RADIUS + 0.01));
    }
}

#[test]
fn a_match_ends_after_three_duels_and_replays_the_same() {
    let play = || {
        let mut f = Fight::new(&[0, 5], false, RADIUS, 1, 0);
        for _ in 0..60 * 60 * 5 {
            f.tick(&[0, 0]);
        }
        let state: Vec<_> = f.players.iter().map(|p| (p.wounds, p.pos)).collect();
        (f.wins, state)
    };
    let end = play();
    assert_eq!(end.0, [0, GOAL], "the CPU beats a player who does nothing");
    assert_eq!(play(), end);
}

#[test]
fn only_the_clips_of_the_tables_are_kept() {
    for (name, used) in [
        ("U123_028_KAMAE", true),
        ("U123_023_STEP", true),
        ("U123_025_NULL", false),
        ("U134_028_KAMAE", false),
        ("COMMON_117_WIN", true),
        ("COMMON_028_NULL", false),
        ("WIN", false),
    ] {
        assert_eq!(uses(name), used, "{name}");
    }
}

#[test]
fn every_lamp_shines_from_above() {
    for (i, air) in AIRS.iter().enumerate() {
        let [x, y, z] = air.toward();
        assert!(y > 0.3 && (x * x + y * y + z * z - 1.).abs() < 0.001, "arena {i}: {x} {y} {z}");
    }
    assert_eq!(Air::color(0x804000), [1., 0.5, 0.]);
}

/// Plays with nobody at the pads until somebody has won, for at most five minutes.
fn alone(weapons: &[usize], teams: bool, seed: u32) -> Fight {
    let mut f = Fight::new(weapons, teams, RADIUS, 1, seed);
    for _ in 0..60 * 60 * 5 {
        f.tick(&[0; 4]);
        assert!(f.players.iter().all(|p| p.pos.is_finite() && p.pos.length() < RADIUS + 0.01));
        if f.winner().is_some() {
            break;
        }
    }
    f
}

#[test]
fn matches_of_three_and_four_end_and_replay_the_same() {
    for (weapons, teams) in [(&[0, 1, 2][..], false), (&[0, 3, 4, 5][..], false), (&[0, 1, 2, 5][..], true)] {
        let f = alone(weapons, teams, 7);
        assert!(f.winner().is_some(), "{} fighters, teams {teams}: {:?}", weapons.len(), f.wins);
        assert_eq!(f.wins.len(), if teams { 2 } else { weapons.len() });
        assert_eq!(f.hash(), alone(weapons, teams, 7).hash());
    }
}

#[test]
fn partners_do_not_cut_each_other_and_the_last_side_wins() {
    let mut f = Fight::new(&[0; 4], true, RADIUS, 4, 0);
    while f.phase != Phase::Fight {
        f.tick(&[0; 4]);
    }
    assert!(f.players.iter().enumerate().all(|(i, p)| f.side(p.target) != f.side(i)));
    // The partner stands between the first and its opponents.
    for (p, x) in f.players.iter_mut().zip([-0.9, 0.9, 0., 4.]) {
        p.pos = Vec2::new(x, 0.);
    }
    f.tick(&[2, 0, 0, 0]);
    for _ in 0..60 {
        f.tick(&[0; 4]);
    }
    assert_eq!(f.players[2].wounds, 0);
    f.players[1].wounds = DEADLY;
    f.tick(&[0; 4]);
    assert_eq!((f.phase, &f.wins[..]), (Phase::Fight, &[0, 0][..]), "one opponent still stands");
    f.players[3].wounds = DEADLY;
    f.tick(&[0; 4]);
    assert_eq!((f.phase, &f.wins[..]), (Phase::Over(0), &[1, 0][..]));
}
