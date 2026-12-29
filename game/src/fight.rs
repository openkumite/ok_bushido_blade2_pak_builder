//! The fight at 60 ticks a second, of two to four. The rules are this game's own: the disc's are not decoded.
//! The ground is a disc around the origin.
use crate::roster::{DEATHS, Strike, WEAPONS};
use glam::Vec2;
use kumite_sdk::button::*;

const READY: u16 = 90;
/// Duels to win.
pub const GOAL: u8 = 3;
/// A quick cut wounds, a heavy one kills. This many wounds kill too.
pub const DEADLY: u8 = 2;
/// Two bodies are never closer than this.
const BODY: f32 = 0.8;
/// How far a body is from its middle to where it can be cut.
const SKIN: f32 = 0.2;
const WIDTH: f32 = 0.45;
/// Ticks of the clips, which have 30 frames a second.
const STEP: u16 = 20;
const SHIFT: u16 = 20;
const WOUNDED: u16 = 34;
pub const REPELLED: u16 = 40;
/// A parry stops a blade during its first part only.
const PARRY: [u16; 2] = [16, 30];
const FALL: u16 = 60;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Action {
    Idle,
    Walk(Way),
    Step(Way),
    /// Into the next stance.
    Shift,
    /// Quick, heavy.
    Strike(usize),
    Parry,
    /// Its own strike was parried.
    Repelled,
    Wounded,
    /// Which of the falls.
    Dead(usize),
    Win,
}
/// Seen from the fighter, in the order of the disc's clips.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Way {
    Back,
    Forward,
    Left,
    Right,
}

/// What the renderer shows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Shown {
    pub action: Action,
    pub stance: usize,
    pub frame: u16,
}

#[derive(Clone, Copy)]
pub struct Player {
    pub weapon: usize,
    pub pos: Vec2,
    /// Kept while a strike or a step lasts.
    pub facing: Vec2,
    pub wounds: u8,
    pub stance: usize,
    pub action: Action,
    pub frame: u16,
    /// What it did before, for the renderer to blend from.
    pub previous: Shown,
    /// Whom it faces.
    pub target: usize,
    push: Vec2,
    drift: Vec2,
    landed: bool,
    /// The attack button pressed last, and for how long it still counts.
    queued: Option<(u16, u8)>,
    held: u16,
}

impl Player {
    fn new(weapon: usize, pos: Vec2, facing: Vec2) -> Self {
        Self {
            weapon,
            pos,
            facing,
            wounds: 0,
            stance: 0,
            action: Action::Idle,
            frame: 0,
            previous: Shown { action: Action::Idle, stance: 0, frame: 0 },
            target: 0,
            push: Vec2::ZERO,
            drift: Vec2::ZERO,
            landed: false,
            queued: None,
            held: 0,
        }
    }
    pub fn shown(&self) -> Shown {
        Shown { action: self.action, stance: self.stance, frame: self.frame }
    }
    fn start(&mut self, action: Action) {
        self.previous = self.shown();
        (self.action, self.frame, self.landed) = (action, 0, false);
    }
    fn keep(&mut self, action: Action) {
        if self.action != action {
            self.start(action);
        }
    }
    pub fn strike(&self) -> Option<&'static Strike> {
        if let Action::Strike(n) = self.action {
            Some(&WEAPONS[self.weapon].stances[self.stance].strikes[n])
        } else {
            None
        }
    }
    pub fn dead(&self) -> bool {
        self.wounds >= DEADLY
    }

    /// `right` is the screen's right, `aim` the way to its target.
    fn act(&mut self, pad: u16, right: Vec2, aim: Vec2) {
        self.frame += 1;
        self.pos += self.push;
        self.push *= 0.85;
        let press = pad & !self.held;
        self.held = pad;
        self.queued = self.queued.and_then(|(b, n)| (n > 1).then(|| (b, n - 1)));
        if let Some(b) = ATTACKS.into_iter().find(|b| press & b != 0) {
            self.queued = Some((b, 10));
        }
        match self.action {
            Action::Strike(n) => {
                let Some(s) = self.strike() else { return };
                let (hit, end) = (s.hit * 2, s.frames * 2);
                let [before, all] = s.travel;
                self.pos += self.facing
                    * if self.frame <= hit { before / f32::from(hit) } else { (all - before) / f32::from(end - hit) };
                // A missed heavy cut leaves its fighter open for longer.
                if self.frame < end.min(hit + [20, 32][n]) {
                    return;
                }
            }
            Action::Step(_) if self.frame < STEP => {
                self.pos += self.drift;
                return;
            }
            Action::Shift => {
                if self.frame < SHIFT {
                    return;
                }
                self.stance = (self.stance + 1) % 3;
            }
            Action::Parry if self.frame < PARRY[1] => return,
            Action::Repelled if self.frame < REPELLED => return,
            Action::Wounded if self.frame < WOUNDED => return,
            Action::Dead(n) => {
                if self.frame <= FALL {
                    self.pos += self.facing * DEATHS[n].1 / f32::from(FALL);
                }
                return;
            }
            Action::Win => return,
            _ => {}
        }
        self.facing = aim;
        let axis = |plus, minus| f32::from(u8::from(pad & plus != 0)) - f32::from(u8::from(pad & minus != 0));
        // Up is away from the camera, which looks along the screen's right turned by a quarter.
        let go = right * axis(RIGHT, LEFT) - right.perp() * axis(UP, DOWN);
        let (ahead, across) = (go.dot(self.facing), go.dot(self.facing.perp()));
        let way = match (ahead.abs() >= across.abs(), ahead > 0., across > 0.) {
            (true, true, _) => Way::Forward,
            (true, false, _) => Way::Back,
            (false, _, true) => Way::Right,
            (false, _, false) => Way::Left,
        };
        if let Some((button, _)) = self.queued.take() {
            self.start(match button {
                1 => Action::Strike(0),
                2 => Action::Strike(1),
                4 => Action::Shift,
                _ => Action::Parry,
            });
        } else if press & (SHOULDERS[0] | SHOULDERS[1] | TAG) != 0 {
            let go = if go == Vec2::ZERO { -self.facing } else { go.normalize() };
            self.drift = go * if way == Way::Back { 0.07 } else { 0.06 };
            self.start(Action::Step(way));
        } else if go == Vec2::ZERO {
            self.keep(Action::Idle);
        } else {
            self.keep(Action::Walk(way));
            let speed = [0.018, 0.024, 0.02, 0.02][way as usize];
            self.pos += go.normalize() * speed * if self.wounds > 0 { 0.7 } else { 1. };
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Phase {
    Ready(u16),
    Fight,
    Over(u16),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Event {
    /// A blade is on its way: quick, heavy.
    Swing(usize),
    Wound,
    Kill,
    Parry,
    /// A duel begins.
    Go,
}

pub struct Fight {
    pub players: Vec<Player>,
    /// Two against two: the first and the third against the others.
    pub teams: bool,
    /// Of each side.
    pub wins: Vec<u8>,
    pub phase: Phase,
    /// Where the last blow was, whether it was parried, and how long ago.
    pub spark: Option<(Vec2, bool, u8)>,
    pub ticks: u32,
    radius: f32,
    freeze: u8,
    /// Those that no human plays.
    cpus: Vec<Option<Cpu>>,
}

/// The directions of a pad that point this way on the screen.
fn toward(way: Vec2, right: Vec2) -> u16 {
    let (across, up) = (way.dot(right), -way.dot(right.perp()));
    let axis = |v: f32, plus, minus| match v {
        v if v > 0.38 => plus,
        v if v < -0.38 => minus,
        _ => 0,
    };
    axis(across, RIGHT, LEFT) | axis(up, UP, DOWN)
}

impl Fight {
    /// The computer plays all from number `humans` on. `teams` is for four.
    pub fn new(weapons: &[usize], teams: bool, radius: f32, humans: usize, seed: u32) -> Self {
        let teams = teams && weapons.len() == 4;
        let cpu = |i: usize| Cpu { seed: seed ^ (1998 + 7919 * (i as u32 - 1)), wait: 0, pad: 0 };
        let mut fight = Self {
            players: weapons.iter().map(|w| Player::new(*w, Vec2::ZERO, Vec2::X)).collect(),
            teams,
            wins: vec![0; if teams { 2 } else { weapons.len() }],
            phase: Phase::Ready(READY),
            spark: None,
            ticks: 0,
            radius,
            freeze: 0,
            cpus: (0..weapons.len()).map(|i| (i >= humans.max(1)).then(|| cpu(i))).collect(),
        };
        fight.round();
        fight
    }
    pub fn side(&self, i: usize) -> usize {
        if self.teams { i % 2 } else { i }
    }
    pub fn duel(&self) -> bool {
        self.players.len() == 2
    }
    fn round(&mut self) {
        let count = self.players.len();
        for i in 0..count {
            let pos = if self.duel() || self.teams {
                let line = if self.teams { i as f32 / 2. } else { 0.5 };
                Vec2::new([-1.7, 1.7][i % 2], (line.floor() * 2. - 1.) * if self.teams { 1. } else { 0. })
            } else {
                -Vec2::from_angle(std::f32::consts::TAU * i as f32 / count as f32) * 2.2
            };
            self.players[i] = Player::new(self.players[i].weapon, pos, -pos.normalize_or(Vec2::X));
        }
        for i in 0..count {
            // Not the last round's.
            self.players[i].target = i;
            self.aim(i);
            self.players[i].facing = self.way(i);
        }
        (self.phase, self.spark, self.freeze) = (Phase::Ready(READY), None, 0);
    }
    /// The screen's right. A duel is seen from the side; for more the camera does not turn.
    pub fn right(&self) -> Vec2 {
        if self.duel() { (self.players[1].pos - self.players[0].pos).normalize_or(Vec2::X) } else { Vec2::X }
    }
    /// The way to a fighter's target.
    fn way(&self, i: usize) -> Vec2 {
        let p = &self.players[i];
        (self.players[p.target].pos - p.pos).normalize_or(p.facing)
    }
    /// The nearest living opponent, but only one much nearer than the last is worth a turn.
    fn aim(&mut self, i: usize) {
        let me = self.players[i].pos;
        let far = |j: usize| self.players[j].pos.distance(me);
        let foe = |j: usize| self.side(j) != self.side(i);
        let nearest = (0..self.players.len())
            .filter(|&j| foe(j) && !self.players[j].dead())
            .min_by(|&a, &b| far(a).total_cmp(&far(b)));
        let old = self.players[i].target;
        if let Some(j) = nearest
            && (!foe(old) || self.players[old].dead() || far(j) < far(old) * 0.7)
        {
            self.players[i].target = j;
        }
    }
    /// The match's winner, a side.
    pub fn winner(&self) -> Option<usize> {
        self.wins.iter().position(|&w| w == GOAL)
    }
    /// All that has to be the same on every computer.
    pub fn hash(&self) -> u32 {
        let mut h = self.ticks ^ self.wins.iter().fold(0, |h, w| h * 4 + u32::from(*w));
        for p in &self.players {
            for v in [p.pos.x.to_bits(), p.pos.y.to_bits(), u32::from(p.frame), u32::from(p.wounds), p.stance as u32] {
                h = (h ^ v).wrapping_mul(16_777_619);
            }
        }
        h
    }

    pub fn tick(&mut self, pads: &[u16]) -> Option<Event> {
        self.ticks += 1;
        self.spark = self.spark.and_then(|(at, parried, age)| (age < 14).then_some((at, parried, age + 1)));
        if self.freeze > 0 {
            self.freeze -= 1;
            return None;
        }
        let count = self.players.len();
        match self.phase {
            Phase::Ready(n) => {
                self.players.iter_mut().for_each(|p| p.frame += 1);
                self.phase = if n == 0 { Phase::Fight } else { Phase::Ready(n - 1) };
                return (n == 0).then_some(Event::Go);
            }
            Phase::Over(n) => {
                let right = self.right();
                let before = self.players.clone();
                for i in 0..count {
                    let aim = self.way(i);
                    let p = &mut self.players[i];
                    // The winners make room for a body.
                    let body = before.iter().filter(|b| b.dead()).map(|b| p.pos - b.pos).find(|gap| gap.length() < 2.);
                    // The step is a new press each time.
                    let step = if matches!(p.action, Action::Walk(_)) { TAG } else { 0 };
                    let pad = body.filter(|_| n < 80).map_or(0, |gap| toward(gap.normalize_or(-aim), right) | step);
                    p.act(pad, right, aim);
                    if n == 100 && !p.dead() {
                        p.start(Action::Win);
                    }
                }
                self.space();
                self.phase = Phase::Over(n.saturating_add(1));
                if n >= 270 && self.winner().is_none() {
                    self.round();
                }
                return None;
            }
            Phase::Fight => {}
        }
        let right = self.right();
        for i in 0..count {
            self.aim(i);
        }
        let mut given: Vec<u16> = (0..count).map(|i| pads.get(i).copied().unwrap_or(0)).collect();
        for i in 0..count {
            let (me, aim) = (self.players[i], self.way(i));
            let you = self.players[me.target];
            if let Some(cpu) = self.cpus[i].as_mut().filter(|_| !me.dead()) {
                let pad = cpu.pad(&you, &me);
                let axis = |plus, minus| f32::from(u8::from(pad & plus != 0)) - f32::from(u8::from(pad & minus != 0));
                let way = aim * axis(LEFT, RIGHT) + aim.perp() * axis(UP, DOWN);
                given[i] = pad & !(UP | DOWN | LEFT | RIGHT) | toward(way.normalize_or_zero(), right);
            }
        }
        let ways: Vec<Vec2> = (0..count).map(|i| self.way(i)).collect();
        for ((p, pad), aim) in self.players.iter_mut().zip(given).zip(ways) {
            p.act(pad, right, aim);
        }
        self.space();
        let event = self.contacts();
        let mut living: Vec<usize> = (0..count).filter(|&i| !self.players[i].dead()).map(|i| self.side(i)).collect();
        living.dedup();
        living.sort_unstable();
        living.dedup();
        if living.len() < 2 {
            self.phase = Phase::Over(0);
            // When the last ones fall together nobody has won.
            if let Some(&side) = living.first() {
                self.wins[side] += 1;
            }
        }
        event.or_else(|| {
            self.players.iter().find_map(|p| match (p.strike(), p.action) {
                (Some(s), Action::Strike(n)) if p.frame == s.hit * 2 - 8 => Some(Event::Swing(n)),
                _ => None,
            })
        })
    }

    fn space(&mut self) {
        for i in 0..self.players.len() {
            for j in i + 1..self.players.len() {
                let (a, b) = (self.players[i], self.players[j]);
                let push = (BODY - a.pos.distance(b.pos)).max(0.);
                if push == 0. {
                    continue;
                }
                let apart = (b.pos - a.pos).normalize_or(Vec2::X);
                // Only the living give way to a body on the ground.
                let share = match (a.dead(), b.dead()) {
                    (false, false) => [0.5, 0.5],
                    (dead, other) => [f32::from(u8::from(!dead)), f32::from(u8::from(!other))],
                };
                self.players[i].pos -= apart * push * share[0];
                self.players[j].pos += apart * push * share[1];
            }
        }
        for p in &mut self.players {
            p.pos = p.pos.clamp_length_max(self.radius);
        }
    }

    /// All strikes are judged on the same state, so that two can kill each other.
    fn contacts(&mut self) -> Option<Event> {
        let before = self.players.clone();
        let mut event = None;
        for (i, a) in before.iter().enumerate() {
            let (Some(s), Action::Strike(n)) = (a.strike(), a.action) else { continue };
            if a.landed || !(s.hit * 2..s.hit * 2 + 4).contains(&a.frame) {
                continue;
            }
            let far = |j: usize| before[j].pos.distance(a.pos);
            let near = |j: usize| {
                let gap = before[j].pos - a.pos;
                gap.length() <= s.reach + SKIN && gap.dot(a.facing) > 0. && a.facing.perp_dot(gap).abs() < WIDTH
            };
            let hit = (0..before.len())
                .filter(|&j| self.side(j) != self.side(i) && !before[j].dead() && near(j))
                .min_by(|&x, &y| far(x).total_cmp(&far(y)));
            let Some(j) = hit else { continue };
            let b = &before[j];
            self.players[i].landed = true;
            // Nobody parries what comes from behind.
            let parried = b.action == Action::Parry && b.frame <= PARRY[0] && b.facing.dot(a.facing) < 0.;
            self.spark = Some((b.pos - a.facing * 0.3, parried, 0));
            if parried {
                self.freeze = 6;
                self.players[i].start(Action::Repelled);
                self.players[i].push = -a.facing * 0.03;
                self.players[j].start(Action::Idle);
                event = Some(Event::Parry);
                continue;
            }
            let b = &mut self.players[j];
            if b.dead() {
                continue; // by another's strike, just now
            }
            b.wounds = (b.wounds + 1 + n as u8).min(DEADLY);
            b.queued = None;
            if b.dead() {
                b.start(Action::Dead(a.stance));
                self.freeze = 12;
                event = Some(Event::Kill);
            } else {
                b.start(Action::Wounded);
                b.push = a.facing * 0.04;
                self.freeze = 5;
                event = event.or(Some(Event::Wound));
            }
        }
        event
    }
}

/// Holds each choice for some ticks. Its own numbers, so that a match replays the same.
struct Cpu {
    seed: u32,
    wait: u8,
    pad: u16,
}
impl Cpu {
    fn roll(&mut self) -> u32 {
        self.seed = self.seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        (self.seed >> 16) % 100
    }
    /// Left is to its opponent, right away, and up and down around.
    fn pad(&mut self, you: &Player, me: &Player) -> u16 {
        let gap = you.pos.distance(me.pos);
        // The last moment that a parry is ready for the blade.
        if you.strike().is_some_and(|s| you.frame + 10 == s.hit * 2 && gap < s.reach + 0.8) && self.roll() < 45 {
            (self.pad, self.wait) = (0, 10);
            return 8;
        }
        if self.wait > 0 {
            self.wait -= 1;
            return self.pad;
        }
        let r = self.roll();
        let quick = &WEAPONS[me.weapon].stances[me.stance].strikes[0];
        let heavy = &WEAPONS[me.weapon].stances[me.stance].strikes[1];
        let open = r < 60 && matches!(you.action, Action::Repelled | Action::Shift | Action::Wounded);
        (self.pad, self.wait) = match () {
            _ if gap < quick.reach + quick.travel[0] && open => (1, 8),
            _ if gap < quick.reach + quick.travel[0] => {
                ([1, 1, 2, RIGHT | TAG, UP | TAG, DOWN | TAG, RIGHT, 0, 0, 0][r as usize % 10], 18)
            }
            _ if gap < heavy.reach + heavy.travel[0] => {
                ([2, LEFT, LEFT, UP, DOWN, RIGHT, UP, DOWN, RIGHT, 0, 0, 4][r as usize % 12], 20)
            }
            _ => ([LEFT, LEFT, LEFT, LEFT | TAG, UP, 4][r as usize % 6], 16),
        };
        // Buttons are read at the press, so the next choice must find them up.
        let pressed = self.pad;
        self.pad &= !(15 | TAG);
        pressed
    }
}
