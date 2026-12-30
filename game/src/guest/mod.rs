//! A fighter of this game in a match with those of others, who are known here only by what a `View` says of them. The
//! motions and the weapons are the disc's; what a cut takes, and which button leads to it, are not decoded there: a
//! match here goes on over many cuts, where the original ends with one.
pub mod book;
pub mod clips;

use crate::{
    model::{Motions, Shape, WEAPON},
    roster::{self, Extra, FIGHTERS, WEAPONS},
};
use anyhow::{Context, Result, ensure};
use book::{Book, TAPS};
use clips::{BELT, CHEST, COMMON, Clips, HANDS, HEAD, HIPS, JOINTS, Pose, Skeleton, WIN, World, lerp};
use glam::{Mat4, Quat, Vec2, Vec3};
use ok_pak_common::{
    input::Pad,
    rig::Rig,
    versus::{Attack, Contact, Grab, Impulse, Level, Phase, Sweep, View},
};
use std::{collections::VecDeque, f32::consts::PI, sync::Arc};

/// Points that a match's 10000 stand for.
pub const LIFE: i32 = 100;
/// What each next blow of a combo does, and what one does to who strikes themselves.
const SCALE: [f32; 8] = [1., 0.85, 0.7, 0.55, 0.45, 0.35, 0.28, 0.22];
const COUNTER: f32 = 1.2;
/// Metres a tick lost each tick by who is in the air.
const PULL: f32 = 0.0055;
/// How long two buttons may be apart and count as pressed together.
const TOGETHER: u32 = 3;
/// Until when a throw can be broken.
const BREAK: u32 = 12;
/// Within which one reaches to throw.
const REACH: f32 = 1.35;
/// Ticks in which one motion goes over into the next.
const FADE: u32 = 6;
/// Ticks until there is something to throw again.
const AGAIN: u32 = 150;
/// How long a stick may be pushed for a step and not a jump or a crouch.
const FLICK: u32 = 6;

/// A sound's file and how loud it is.
pub type Call = (String, f32);

#[derive(Clone, Copy, PartialEq, Debug)]
enum Act {
    Stand,
    Crouch,
    /// Back, ahead, to the left, to the right.
    Walk(usize),
    Step(usize),
    Run,
    Jump,
    Land,
    Strike,
    /// Something leaves the hand.
    Throw,
    /// Into another stance, or the firearm is loaded.
    Shift,
    Guard,
    /// The blade was thrown back.
    Repelled,
    Hurt,
    Fall,
    Lie,
    Rise,
    Win,
}
use Act::*;

#[derive(Clone, Copy, PartialEq, Debug)]
enum What {
    Extra(Extra),
    Bullet,
}
#[derive(Clone, Debug)]
struct Shot {
    what: What,
    at: Vec3,
    was: Vec3,
    way: Vec3,
    age: u32,
    /// How long ago it burst, or met somebody.
    spent: Option<u32>,
    /// It hurts nobody again.
    done: bool,
}
/// Where a blow met somebody.
#[derive(Clone, Copy, Debug)]
pub struct Spark {
    pub at: Vec3,
    pub age: u32,
    pub blocked: bool,
    /// Which way it went.
    pub way: Vec3,
    pub heavy: bool,
}

#[derive(Clone)]
struct Pair {
    tick: u32,
    had: i32,
    taken: i32,
    /// Where both motions are played from.
    from: Vec3,
    /// What the other goes through, one after another, and from which tick on: before it they stand face to face.
    other: Vec<u16>,
    since: u32,
    /// How far apart they stand until then.
    apart: f32,
    /// When the blade goes through.
    cut: u32,
    broken: bool,
    shown: World,
}

/// What does not change in a fight.
pub struct Fighter {
    clips: Clips,
    book: Book,
    /// The place in `FIGHTERS`.
    who: usize,
    /// How much a cut does.
    power: f32,
    second: bool,
    /// From the hips to what hangs there, and from the hands to what they hold.
    belt: Mat4,
    held: [Mat4; 2],
    dam: Vec<u16>,
}

/// Plays by itself.
#[derive(Clone, Copy)]
struct Mind {
    seed: u32,
    /// Holds this direction for so long.
    dir: u8,
    ticks: u32,
}
impl Mind {
    fn chance(&mut self) -> f32 {
        self.seed = self.seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        (self.seed >> 8) as f32 / (1 << 24) as f32
    }
    fn of(&mut self, n: usize) -> usize {
        ((self.chance() * n as f32) as usize).min(n.saturating_sub(1))
    }
}

#[derive(Clone)]
pub struct Guest {
    data: Arc<Fighter>,
    health: i32,
    floor: f32,
    /// Over the floor.
    at: Vec3,
    face: Vec3,
    act: Act,
    stance: usize,
    clip: u16,
    frame: f32,
    pace: f32,
    /// How long they do this, and how long everything goes on.
    age: u32,
    tick: u32,
    speed: f32,
    push: Vec3,
    /// A jump's own way.
    drift: Vec3,
    stun: u32,
    /// The last blow of this motion that met somebody, and how long ago.
    struck: Option<usize>,
    met: Option<u32>,
    /// For who lies on the floor.
    stab: bool,
    /// It is a leap at the other.
    leap: bool,
    /// Struck while they crouched.
    low: bool,
    dirs: VecDeque<u8>,
    held: u8,
    combo: usize,
    chain: u32,
    shots: Vec<Shot>,
    /// How long the hand is empty.
    rest: u32,
    /// Shots left in the firearm.
    load: u32,
    wants: Option<u32>,
    pair: Option<Pair>,
    foe: Vec3,
    /// The pose about their place, and the bones in the world now and a tick ago.
    pose: Pose,
    from: Pose,
    fade: u32,
    shown: World,
    previous: World,
    gaze: Vec2,
    spark: Option<Spark>,
    calls: Vec<Call>,
    mind: Option<Mind>,
}

fn flat(v: Vec3) -> Vec3 {
    Vec3::new(v.x, 0., v.z)
}
fn turn(face: Vec3) -> Quat {
    Quat::from_rotation_y(face.x.atan2(face.z))
}
fn matrix((at, way): (Vec3, Quat)) -> Mat4 {
    Mat4::from_rotation_translation(way, at)
}

/// Everybody by name, in the disc's order.
pub fn names() -> Vec<&'static str> {
    let mut all: Vec<&str> = vec![];
    for f in &FIGHTERS {
        if !all.contains(&f.name) {
            all.push(f.name);
        }
    }
    all
}
/// What one of them can wear and carry: the outfit's place in `FIGHTERS`, and the weapon's in `WEAPONS`, or past them for
/// a firearm. The first outfit comes with each weapon, then the next.
pub fn choices(name: &str) -> Vec<(usize, usize)> {
    let gun = roster::gun(name).map(|_| WEAPONS.len());
    let outfits = (0..FIGHTERS.len()).filter(|i| FIGHTERS[*i].name == name);
    outfits.flat_map(|who| gun.into_iter().chain(0..WEAPONS.len()).map(move |arm| (who, arm))).collect()
}
/// How they stand in the fight: which of a fighter's things is where.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Thing {
    Weapon,
    Sheathed,
    Scabbard,
    Second,
    SecondSheathed,
    SecondScabbard,
    Missile,
}
/// The files of a fighter's things.
pub fn things(who: usize, arm: usize) -> Vec<(Thing, String)> {
    let f = &FIGHTERS[who];
    let mut all = vec![];
    if let Some(w) = WEAPONS.get(arm) {
        let set = roster::set(f.file, arm);
        all.push((Thing::Weapon, w.file.to_owned()));
        if set.contains('5') {
            let [empty, full] = roster::sheath(set);
            all.extend([(Thing::Sheathed, roster::mesh(full)), (Thing::Scabbard, roster::mesh(empty))]);
        } else if set.contains('4') {
            let [sword, empty, full] = roster::second(f.file);
            all.push((Thing::Second, roster::mesh(sword)));
            all.extend([(Thing::SecondSheathed, roster::mesh(full)), (Thing::SecondScabbard, roster::mesh(empty))]);
        }
    } else if let Some((mesh, _)) = roster::gun(f.name) {
        all.push((Thing::Weapon, roster::mesh(mesh)));
    }
    if let Some(m) = roster::extra(f.name).mesh() {
        all.push((Thing::Missile, roster::mesh(m)));
    }
    all
}

impl Fighter {
    pub fn load(who: usize, arm: usize, read: &dyn Fn(&str) -> Result<Vec<u8>>) -> Result<Self> {
        let f = FIGHTERS.get(who).context("no such fighter")?;
        let bones = Skeleton::new(&Shape::read(&read(&roster::model(who))?, None)?)?;
        let gun = roster::gun(f.name).filter(|_| arm == WEAPONS.len());
        ensure!(gun.is_some() || arm < WEAPONS.len(), "no such weapon");
        let set = gun.map_or_else(|| roster::set(f.file, arm), |g| g.1);
        let motions = |set: &str| Motions::parse(set, &read(&roster::motions(set))?);
        let mut blades = [0f32; 2];
        let second = set.contains('4');
        for (thing, file) in things(who, arm) {
            let hand = match thing {
                Thing::Weapon => 0,
                Thing::Second => 1,
                _ => continue,
            };
            let shape = Shape::read(&read(&file)?, None)?;
            // (a blade lies along -Z)
            blades[hand] = shape.pieces.iter().flat_map(|p| &p.points).map(|p| -p.pos[2]).fold(0.1, f32::max);
        }
        let sets = [&motions(set)?, &motions(roster::COMMON)?, &Motions::parse("WIN", &read(roster::WINS)?)?];
        let clips = Clips::new(bones, sets, f.file, blades, gun.is_some())?;
        let book = Book::new(&clips, set.contains('5'))?;
        let still = clips.bones.world(&clips.all[&book.stances[0].idle].frames[0]);
        let to = |a: usize, b: usize| matrix(still[a]).inverse() * matrix(still[b]);
        // at the left hip, the grip ahead
        let along = Quat::from_rotation_arc(Vec3::NEG_Z, Vec3::new(0.12, -0.5, -0.86).normalize());
        let hangs =
            Mat4::from_rotation_translation(along, still[HIPS].0 + Vec3::new(0.19, 0.04, 0.16) * clips.bones.scale);
        let grip = to(HANDS[1], WEAPON);
        let dam = clips.common("DAM");
        ensure!(dam.len() == 5, "other reactions");
        Ok(Self {
            belt: matrix(still[HIPS]).inverse() * hangs,
            held: [grip, grip],
            who,
            power: [850., 950., 1100., 1050., 1000., 900., 900.][arm],
            second,
            dam,
            clips,
            book,
        })
    }
    pub fn name(&self) -> &'static str {
        FIGHTERS[self.who].name
    }
}

impl Extra {
    pub fn mesh(self) -> Option<u8> {
        match self {
            Extra::Thrown(m) | Extra::Returns(m) | Extra::Bomb(m) | Extra::Frog(m) | Extra::Trifle(m) => Some(m),
            _ => None,
        }
    }
}

impl Guest {
    pub fn load(who: usize, arm: usize, read: &dyn Fn(&str) -> Result<Vec<u8>>) -> Result<Self> {
        let data = Arc::new(Fighter::load(who, arm, read)?);
        let pose = data.clips.all[&data.book.stances[0].idle].frames[0];
        let shown = data.clips.bones.world(&pose);
        let mut guest = Self {
            data,
            health: 10000,
            floor: 0.,
            at: Vec3::ZERO,
            face: Vec3::X,
            act: Stand,
            stance: 0,
            clip: 0,
            frame: 0.,
            pace: 1.,
            age: 0,
            tick: 0,
            speed: 0.,
            push: Vec3::ZERO,
            drift: Vec3::ZERO,
            stun: 0,
            struck: None,
            met: None,
            stab: false,
            leap: false,
            low: false,
            dirs: VecDeque::new(),
            held: 0,
            combo: 0,
            chain: 0,
            shots: vec![],
            rest: 0,
            load: 0,
            wants: None,
            pair: None,
            foe: Vec3::X,
            pose,
            from: pose,
            fade: 0,
            shown,
            previous: shown,
            gaze: Vec2::ZERO,
            spark: None,
            calls: vec![],
            mind: None,
        };
        guest.reset(Vec3::ZERO, Vec3::X);
        Ok(guest)
    }
    pub fn rig(&self) -> Rig {
        self.data.clips.bones.rig(self.data.held, self.data.belt)
    }
    pub fn position(&self) -> Vec3 {
        self.at + Vec3::Y * self.floor
    }
    pub fn motion(&self) -> String {
        format!("bushidoblade2_{}_{}", self.clip, self.now().kind)
    }
    fn now(&self) -> &clips::Clip {
        &self.data.clips.all[&self.clip]
    }
    fn last(&self) -> f32 {
        self.now().last() as f32
    }
    pub fn checksum(&self) -> u64 {
        let mut all = 0xcbf2_9ce4_8422_2325_u64;
        let places = [self.at.x, self.at.y, self.at.z, self.face.x, self.face.z, self.frame, self.speed];
        let numbers = [self.health as u32, self.clip.into(), self.stun, self.shots.len() as u32, self.rest, self.load];
        for n in places.map(f32::to_bits).into_iter().chain(numbers).chain(self.mind.map(|m| m.seed)) {
            all = (all ^ u64::from(n)).wrapping_mul(0x100_0000_01b3);
        }
        all
    }
    pub fn set_cpu(&mut self, on: bool) {
        if on && self.mind.is_none() {
            // two of them in one match do not think alike
            let seed = 9029 ^ (self.at.x * 1000.) as i32 as u32;
            self.mind = Some(Mind { seed, dir: 5, ticks: 30 });
        } else if !on {
            self.mind = None;
        }
    }
    fn neutral(&self) -> bool {
        matches!(self.act, Stand | Crouch | Walk(_))
    }
    /// They stand and may do as they please.
    pub fn free(&self) -> bool {
        self.health > 0 && self.neutral()
    }
    fn air(&self) -> bool {
        self.at.y > 0. || self.speed > 0.
    }
    pub fn shift(&mut self, d: Vec3) {
        self.at += flat(d);
        self.floor += d.y;
        self.foe += d;
        self.shots.iter_mut().for_each(|s| (s.at, s.was) = (s.at + d, s.was + d));
        self.spark.iter_mut().for_each(|s| s.at += d);
        self.shown.iter_mut().chain(&mut self.previous).for_each(|p| p.0 += d);
        if let Some(pair) = &mut self.pair {
            pair.from += flat(d);
            pair.shown.iter_mut().for_each(|p| p.0 += d);
        }
    }
    pub fn set_floor(&mut self, y: f32) {
        self.shift(Vec3::Y * (y - self.floor));
    }

    fn sample(&self, clip: u16, frame: f32) -> Pose {
        let frames = &self.data.clips.all[&clip].frames;
        let a = (frame.max(0.) as usize).min(frames.len() - 1);
        let b = (a + 1).min(frames.len() - 1);
        if a == b { frames[a] } else { lerp(&self.data.clips.bones, &frames[a], &frames[b], frame.fract(), false) }
    }
    fn stance(&self) -> &book::Stance {
        &self.data.book.stances[self.stance]
    }
    fn start(&mut self, act: Act, clip: u16) {
        self.from = self.pose;
        self.fade = FADE;
        (self.act, self.clip, self.frame, self.pace, self.age) = (act, clip, 0., 1., 0);
        (self.struck, self.met, self.wants, self.stab) = (None, None, None, false);
    }
    /// Unless they do it already.
    fn stay(&mut self, act: Act, clip: u16) {
        if self.act != act || self.clip != clip {
            self.start(act, clip);
        }
    }
    fn stand(&mut self) {
        self.start(Stand, self.stance().idle);
    }
    pub fn pose(&mut self, at: Vec3, forward: Vec3) {
        self.stance = 0;
        self.stand();
        self.floor = at.y;
        self.at = flat(at);
        self.face = flat(forward).normalize_or(Vec3::X);
        self.foe = at + self.face * 2.;
        (self.speed, self.push, self.drift, self.stun) = (0., Vec3::ZERO, Vec3::ZERO, 0);
        (self.combo, self.chain, self.pair, self.spark, self.fade) = (0, 0, None, None, 0);
        (self.rest, self.load, self.gaze, self.leap) = (0, 6, Vec2::ZERO, false);
        self.shots.clear();
        self.dirs.clear();
        self.calls.clear();
        self.settle(None);
        self.previous = self.shown;
    }
    /// How long it takes, in ticks.
    pub fn win(&mut self, at: Vec3, forward: Vec3) -> u32 {
        self.pose(at, forward);
        self.start(Win, WIN);
        self.fade = 0;
        self.settle(None);
        (self.last() as u32 * 2).max(180)
    }
    pub fn reset(&mut self, at: Vec3, other: Vec3) {
        self.health = 10000;
        self.pose(at, other - at);
    }

    /// Takes the picture of this tick. `foe`: the other's head.
    fn settle(&mut self, foe: Option<Vec3>) {
        let data = Arc::clone(&self.data);
        let bones = &data.clips.bones;
        let way = turn(self.face);
        if let Some(mut pair) = self.pair.take() {
            // both motions are from one place
            let set = |clip: u16, frame: f32, before: Option<f32>| {
                let from = pair.from + Vec3::Y * self.floor;
                let mut w = bones.world(&self.sample(clip, frame));
                let round = Quat::from_rotation_y(if before.is_some() { PI } else { 0. });
                let ahead = Vec3::Z * before.unwrap_or(0.);
                w.iter_mut().for_each(|p| *p = (from + way * (ahead + round * p.0), way * round * p.1));
                w
            };
            let mine = set(self.clip, self.frame, None);
            let idle = data.book.stances[0].idle;
            pair.shown = if pair.broken || pair.tick < pair.since {
                set(idle, pair.tick as f32 / 2. % 24., Some(pair.apart))
            } else {
                // each goes on from where the last one ended
                let (mut frame, mut moved) = ((pair.tick - pair.since) as f32 / 2., Vec3::ZERO);
                let mut now = pair.other[0];
                for (k, clip) in pair.other.iter().enumerate() {
                    now = *clip;
                    let all = &data.clips.all[clip].frames;
                    if frame <= (all.len() - 1) as f32 || k + 1 == pair.other.len() {
                        break;
                    }
                    frame -= (all.len() - 1) as f32;
                    let next = &data.clips.all[&pair.other[k + 1]].frames[0];
                    // (the root looks the other way)
                    let d = all[all.len() - 1][0].t - next[0].t;
                    moved += Vec3::new(-d.x, 0., -d.z);
                }
                let mut w = set(now, frame, (pair.since > 0).then_some(pair.apart));
                let moved = way * if pair.since > 0 { -moved } else { moved };
                w.iter_mut().for_each(|p| p.0 += moved);
                w
            };
            self.shown = mine;
            self.pair = Some(pair);
            return;
        }
        let mut now = self.sample(self.clip, self.frame);
        (now[0].t.x, now[0].t.z) = (0., 0.);
        if self.fade > 0 {
            now = lerp(bones, &self.from, &now, 1. - self.fade as f32 / (FADE + 1) as f32, true);
        }
        self.pose = now;
        let mut world = bones.world(&now);
        let at = self.position();
        world.iter_mut().for_each(|p| *p = (at + way * p.0, way * p.1));
        let wish = foe.filter(|_| self.neutral()).map_or(Vec2::ZERO, |foe| {
            let to = way.inverse() * (foe - world[HEAD].0);
            Vec2::new(to.x.atan2(to.z).clamp(-0.7, 0.7), to.y.atan2(flat(to).length().max(0.3)).clamp(-0.45, 0.45))
        });
        self.gaze += (wish - self.gaze) * 0.15;
        let across = self.face.cross(Vec3::Y);
        world[HEAD].1 = Quat::from_rotation_y(self.gaze.x) * Quat::from_axis_angle(across, self.gaze.y) * world[HEAD].1;
        self.shown = world;
    }
    fn joints(&self, world: &World) -> Vec<Mat4> {
        let mut all: Vec<Mat4> = world.iter().map(|w| matrix(*w)).collect();
        all.push(all[HIPS] * self.data.belt);
        debug_assert_eq!(all.len(), JOINTS);
        all
    }
    pub fn matrices(&self) -> Vec<Mat4> {
        self.joints(&self.shown)
    }
    pub fn partner_pose(&self) -> Vec<Mat4> {
        self.joints(self.pair.as_ref().map_or(&self.shown, |p| &p.shown))
    }
    /// The joint one of their things is at now, if it is seen.
    pub fn joint(&self, thing: Thing) -> Option<usize> {
        let both = self.data.clips.all[&self.clip].frames.get(self.frame as usize).is_some_and(Clips::out);
        let sheathed =
            self.stance().sheathed && !both && (self.neutral() || matches!(self.act, Step(_) | Guard | Shift));
        match thing {
            Thing::Weapon => (!sheathed).then_some(WEAPON),
            Thing::Sheathed => sheathed.then_some(WEAPON),
            Thing::Scabbard => (!sheathed).then_some(if both { WEAPON + 1 } else { BELT }),
            Thing::Second => both.then_some(WEAPON + 1),
            Thing::SecondSheathed => (!both).then_some(BELT),
            Thing::SecondScabbard => both.then_some(BELT),
            Thing::Missile => None,
        }
    }
    fn extra(&self) -> Extra {
        roster::extra(self.data.name())
    }
    /// Where what they throw is and how it is turned.
    pub fn missiles(&self) -> impl Iterator<Item = Mat4> + '_ {
        let flying = self.shots.iter().filter(|s| s.spent.is_none()).filter_map(|s| {
            let What::Extra(extra) = s.what else { return None };
            extra.mesh()?;
            let on = turn(flat(s.way).normalize_or(self.face));
            let spin = match extra {
                Extra::Frog(_) => on * Quat::from_rotation_y(PI),
                Extra::Bomb(_) => on * Quat::from_rotation_x(s.age as f32 * 0.15),
                Extra::Returns(_) | Extra::Trifle(_) => on * Quat::from_rotation_y(s.age as f32 * 0.5),
                _ => on * Quat::from_rotation_x(s.age as f32 * 0.6) * Quat::from_rotation_y(PI),
            };
            Some(Mat4::from_rotation_translation(spin, s.at))
        });
        let held =
            self.act == Throw && !self.dirt() && self.frame < self.leaves() as f32 && self.extra().mesh().is_some();
        flying.chain(held.then(|| matrix(self.shown[HANDS[1]])))
    }
    /// What burst or was thrown up: where, how long ago, and how wide it is.
    pub fn clouds(&self) -> impl Iterator<Item = (Vec3, u32, f32)> + '_ {
        self.shots.iter().filter_map(|s| match s.what {
            What::Extra(Extra::Bomb(_)) => s.spent.map(|age| (s.at, age, 1.1)),
            What::Extra(Extra::Dirt) => Some((s.at, s.age, 0.45)),
            _ => None,
        })
    }
    /// The muzzle of a firearm, just after a shot.
    pub fn flash(&self) -> Option<(Vec3, u32)> {
        let shot = self.now().shot.filter(|_| self.act == Strike && self.load < 6)?;
        let age = self.frame - shot as f32;
        (0. ..3.).contains(&age).then(|| (self.data.clips.tip(&self.shown, 0), (age * 2.) as u32))
    }
    /// The way of each bullet in this tick.
    pub fn bullets(&self) -> impl Iterator<Item = [Vec3; 2]> + '_ {
        self.shots.iter().filter(|s| s.what == What::Bullet).map(|s| [s.was, s.at])
    }
    /// A ring of a cry: its middle, how long ago it began.
    pub fn cry(&self) -> Option<(Vec3, u32)> {
        let s = self.shots.iter().find(|s| s.what == What::Extra(Extra::Cry))?;
        Some((s.at, s.age))
    }
    /// The way of the blade in this tick, from grip to tip, while it cuts: for each hand.
    pub fn trails(&self) -> impl Iterator<Item = [[Vec3; 2]; 2]> + '_ {
        let cuts = self.cut().is_some();
        let both = Clips::out(&self.pose);
        let edge = move |w: &World, hand: usize| {
            let tip = self.data.clips.tip(w, hand);
            [w[WEAPON + hand].0.lerp(tip, 0.4), tip]
        };
        let hands = if both && self.data.second { 0..2 } else { 0..1 };
        hands.filter(move |_| cuts).map(move |h| [edge(&self.previous, h), edge(&self.shown, h)])
    }
    pub fn spark(&self) -> Option<Spark> {
        self.spark
    }

    /// Makes no sound, for whoever does not step now.
    pub fn hush(&mut self) {
        self.calls.clear();
    }
    pub fn calls(&self) -> &[Call] {
        &self.calls
    }
    fn hear(&mut self, file: &str, volume: f32) {
        self.calls.push((file.to_owned(), volume));
    }
    /// One of their own cries.
    fn say(&mut self, numbers: &[u32]) {
        let file = FIGHTERS[self.data.who].file;
        if !roster::VOICES.contains(&file) {
            return;
        }
        let which = numbers[self.tick as usize / 7 % numbers.len()];
        self.calls.push((format!("voices/{file}_0_{:02}.wav", roster::voice(file, which)), 0.6));
    }

    pub fn step(&mut self, pad: Pad, other: &View, axis: Vec3, phase: Phase) {
        self.previous = self.shown;
        self.calls.clear();
        self.pair = None;
        self.foe = other.position;
        self.tick += 1;
        self.chain = self.chain.saturating_sub(1);
        if self.chain == 0 {
            self.combo = 0;
        }
        self.rest = self.rest.saturating_sub(1);
        self.spark = self.spark.map(|s| Spark { age: s.age + 1, ..s }).filter(|s| s.age < 24);
        let to = flat(other.position - self.at).normalize_or(self.face);
        if self.neutral() || matches!(self.act, Step(_) | Run | Shift) {
            self.face = to;
        }
        let fights = phase == Phase::Fight && self.health > 0;
        let right = flat(axis).dot(to) >= 0.;
        let ahead =
            i8::from(if right { pad.right } else { pad.left }) - i8::from(if right { pad.left } else { pad.right });
        let up = i8::from(pad.up) - i8::from(pad.down);
        let (mut dir, mut held) = ((5 + ahead + 3 * up) as u8, pad.buttons & 15);
        if !fights {
            (dir, held) = (5, 0);
        }
        if fights && self.mind.is_some() {
            (dir, held) = (self.think(other), 0);
        }
        let press = held & !std::mem::replace(&mut self.held, held);
        self.dirs.push_front(dir);
        self.dirs.truncate(24);
        self.fly();
        self.met = self.met.map(|t| t + 1);
        self.wants = self.wants.and_then(|left| left.checked_sub(1));
        if fights && press != 0 {
            self.pressed(press, dir, other);
        }
        self.act(dir, other, axis);
        self.go_on();
        self.settle(Some(other.head.unwrap_or(other.position + Vec3::Y * 1.5)));
        self.happens();
    }

    /// How long the stick was that way without a break, up to now.
    fn since(&self, dir: impl Fn(u8) -> bool) -> u32 {
        self.dirs.iter().take_while(|d| dir(**d)).count() as u32
    }
    /// The stick was pushed that way twice.
    fn tapped(&self, way: u8) -> bool {
        let mut runs: Vec<(u8, u32)> = vec![];
        for d in &self.dirs {
            match runs.last_mut() {
                Some(r) if r.0 == *d => r.1 += 1,
                _ => runs.push((*d, 1)),
            }
        }
        matches!(runs[..], [(a, _), (5, n), (b, m), ..] if a == way && b == way && n < 10 && m < 12)
    }
    /// The way of a command, as `Book` counts them.
    fn way(&self, dir: u8) -> usize {
        let went = |ways: [u8; 3]| {
            let mut left = ways.iter().rev();
            let mut next = left.next();
            for d in self.dirs.iter().take(16) {
                if Some(d) == next {
                    next = left.next();
                }
            }
            next.is_none()
        };
        if went([2, 3, 6]) {
            TAPS[2]
        } else if went([2, 1, 4]) {
            TAPS[3]
        } else if self.tapped(6) {
            TAPS[0]
        } else if self.tapped(4) {
            TAPS[1]
        } else {
            dir.into()
        }
    }

    /// Buttons went down.
    fn pressed(&mut self, press: u8, dir: u8, other: &View) {
        const HANDS: u8 = 3;
        // both take hold
        let fresh = self.act == Strike && self.age <= TOGETHER && !self.air();
        if (self.neutral() && press & HANDS == HANDS) || (fresh && press & HANDS != 0) {
            self.stand();
            self.wants = Some(6);
            return;
        }
        let side = match press.trailing_zeros() {
            2 if self.neutral() => return self.change(dir),
            3 if self.neutral() || self.act == Run => return self.fling(dir < 4),
            n @ 0..=1 => n as usize,
            _ => return,
        };
        let data = Arc::clone(&self.data);
        let book = &data.book;
        let which = match dir {
            3 | 6 | 9 => 1,
            1 | 4 | 7 => 2,
            _ => 0,
        };
        let pick = |list: &[Vec<u16>; 2]| list[side].get(which.min(list[side].len().max(1) - 1)).copied();
        let clip = match self.act {
            // on into the next cut of a string
            Strike | Throw => {
                let done = self.now().strikes.first().map_or(self.now().begins(), |s| s.to) as f32;
                let list = book.follows.get(&self.clip).map_or(&[][..], |l| l);
                // (its button is the side it goes to, as for any other)
                let of = |n: u16| usize::from(data.clips.all[&n].strikes.first().is_some_and(|s| s.side > 0.));
                let own: Vec<_> = list.iter().filter(|f| of(f.1) == side).collect();
                let own = if own.is_empty() { list.iter().collect() } else { own };
                let Some((_, next)) = own.get(which.min(own.len().max(1) - 1)).filter(|_| self.frame >= done - 4.)
                else {
                    return;
                };
                Some(*next)
            }
            Guard | Repelled => pick(&book.ripostes).filter(|_| self.age > 8),
            Rise => book.rising.get(&self.clip).copied().filter(|_| self.age < 12),
            Run => pick(&book.running),
            Jump if self.age <= TOGETHER => self.blow(side, dir.into()),
            Jump => return self.dive(),
            Step(_) if self.age < 8 => return,
            Crouch if self.since(|d| d < 4) > 14 => pick(&book.low),
            Stand | Crouch | Walk(_) | Step(_) => {
                let way = self.way(dir);
                if way == TAPS[0] && self.stance().lunge.is_some() && flat(other.position - self.at).length() > 1.6 {
                    return self.lunge();
                }
                self.blow(side, if other.down && way == 5 { 2 } else { way })
            }
            _ => return,
        };
        let Some(clip) = clip else { return };
        // (one chamber after another)
        if self.data.clips.all[&clip].shot.is_some() && self.load == 0 {
            return self.reload();
        }
        self.strike(clip);
        self.stab = other.down;
    }
    /// The blow of a way, or the nearest one there is.
    fn blow(&self, side: usize, way: usize) -> Option<u16> {
        let blows = &self.stance().blows;
        let near: &[usize] = match way {
            1 | 3 => &[2, 5],
            7 | 9 => &[8, 5],
            10 | 12 => &[6, 5],
            11 | 13 => &[4, 5],
            _ => &[5, 6, 4],
        };
        let of = |side: usize| [way].iter().chain(near).find_map(move |w| blows[side][*w]);
        of(side).or_else(|| of(1 - side))
    }
    fn strike(&mut self, clip: u16) {
        self.drift = Vec3::ZERO;
        self.start(Strike, clip);
        self.fade = FADE.min(self.now().begins().saturating_sub(1) as u32 * 2);
        if self.tick.is_multiple_of(3) {
            self.say(&[6, 7, 8, 9]);
        }
    }
    fn change(&mut self, dir: u8) {
        if self.data.clips.gun {
            return self.reload();
        }
        let n = self.data.book.stances.len();
        let to = (self.stance + if matches!(dir, 1 | 4 | 7) { n - 1 } else { 1 }) % n;
        let clip = self.data.book.shifts.get(&(self.stance, to)).copied();
        self.stance = to;
        self.start(Shift, clip.unwrap_or(self.stance().idle));
    }
    fn reload(&mut self) {
        if let (Some(clip), true) = (self.data.clips.of("RELOAD").first(), self.load < 6) {
            self.start(Shift, *clip);
        }
    }
    /// Whether they throw dirt now.
    fn dirt(&self) -> bool {
        self.now().kind == "SUNA"
    }
    fn fling(&mut self, low: bool) {
        if self.rest > 0 {
            return;
        }
        let extra = self.extra();
        let of = |kind: &str| self.data.clips.of(kind).last().copied();
        let clip = if low || extra == Extra::Dirt { of("SUNA") } else { of("SUBWEP") };
        if let Some(clip) = clip {
            self.start(Throw, clip);
            self.rest = AGAIN;
        }
    }
    /// The frame in which something leaves the hand: the fastest one ahead.
    fn leaves(&self) -> usize {
        let clip = self.now();
        let at = |f: usize| self.data.clips.bones.world(&clip.frames[f])[HANDS[1]].0;
        (2..clip.last()).max_by(|a, b| (at(*a) - at(a - 1)).z.total_cmp(&(at(*b) - at(b - 1)).z)).unwrap_or(1)
    }
    /// A leap with the blade ahead.
    fn lunge(&mut self) {
        let Some([begin, ..]) = self.stance().lunge else { return };
        self.start(Strike, begin);
        self.leap = true;
        self.pace = 1.4;
    }
    /// A cut out of the air.
    fn dive(&mut self) {
        if let Some([_, cut, _]) = self.stance().lunge.filter(|_| self.age > 8) {
            self.start(Strike, cut);
            self.leap = true;
        }
    }
    fn jump(&mut self, ahead: i8) {
        let clip = |n: u16| if self.data.clips.gun { self.data.clips.of("MJUMP")[0] } else { COMMON + n };
        self.start(Jump, clip(if ahead > 0 { 56 } else { 53 }));
        self.speed = 0.118;
        self.drift = self.face * f32::from(ahead) * 0.045;
    }

    fn act(&mut self, dir: u8, other: &View, axis: Vec3) {
        self.age += 1;
        let ahead = i8::from(matches!(dir, 3 | 6 | 9)) - i8::from(matches!(dir, 1 | 4 | 7));
        let ended = self.frame >= self.last();
        let far = flat(other.position - self.at).length();
        let (idle, crouch, walks, steps) = {
            let s = self.stance();
            (s.idle, s.crouch, s.walks, s.steps)
        };
        // into the picture, for who has the other on the right
        let deep = usize::from(flat(axis).dot(self.face) < 0.);
        match self.act {
            Stand | Crouch | Walk(_) => {
                let was = self.dirs.get(1).copied().unwrap_or(5);
                let flicked = |d: u8| {
                    let n = self.dirs.iter().skip(1).take_while(|x| **x == d).count() as u32;
                    dir == 5 && was == d && n <= FLICK && self.dirs.get(1 + n as usize) == Some(&5)
                };
                let danger = (other.attacking || other.windup.is_some()) && far < 3.2;
                if self.wants == Some(0) {
                    // nobody was there
                    if let Some(clip) = self.blow(0, 5) {
                        self.strike(clip);
                    }
                } else if self.wants.is_some() {
                } else if flicked(8) {
                    self.start(Step(2 + deep), steps[2 + deep]);
                } else if flicked(2) {
                    self.start(Step(3 - deep), steps[3 - deep]);
                } else if matches!(dir, 7 | 9) || dir == 8 && self.since(|d| d == 8) > FLICK {
                    self.jump(ahead);
                } else if self.tapped(6) && self.since(|d| d == 6) == 1 {
                    if far > 1.8 {
                        self.start(Run, self.stance().dash);
                    } else {
                        self.start(Step(1), steps[1]);
                    }
                } else if self.tapped(4) && self.since(|d| d == 4) == 1 {
                    self.start(Step(0), steps[0]);
                } else if dir < 4 {
                    if self.act != Crouch {
                        self.start(Crouch, crouch);
                        self.pace = 2.;
                    }
                } else if ahead != 0 && !(danger && ahead < 0) {
                    let way = usize::from(ahead > 0);
                    self.stay(Walk(way), walks[way]);
                    // (some go slowly, some nearly run: all of them 1.7 m/s here)
                    let own = self.now().travel().length() * 30. / self.last();
                    self.pace = (1.7 / own.max(0.1)).clamp(0.6, 1.8);
                } else {
                    self.stay(Stand, idle);
                }
            }
            Step(_) => {
                if ended {
                    self.stand();
                }
            }
            Run => {
                if ahead <= 0 && self.age > 8 || far < 0.8 {
                    self.stand();
                } else if dir == 9 {
                    self.jump(1);
                }
            }
            Jump => {
                if self.at.y <= 0. && self.speed <= 0. && self.age > 4 {
                    let land = self.data.clips.common("CHAKUTI");
                    self.start(Land, *land.last().unwrap_or(&idle));
                }
            }
            Strike if self.leap => {
                let [begin, cut, end] = self.stance().lunge.unwrap_or([idle; 3]);
                if self.clip == begin && ended {
                    let met = self.met;
                    self.start(Strike, cut);
                    self.met = met;
                    self.speed = 0.075;
                    self.drift = self.face * ((far - 0.9) / 27.).clamp(0.02, 0.11);
                } else if self.clip == cut && self.at.y <= 0. && self.speed <= 0. && self.age > 4 {
                    self.leap = false;
                    self.start(Land, end);
                }
            }
            Strike | Throw if ended => {
                if let Some(s) = self.data.book.home.get(&self.clip) {
                    self.stance = *s;
                }
                if dir < 4 && self.now().frames[self.last() as usize][0].t.y < 0.65 * self.data.clips.bones.scale {
                    self.start(Crouch, self.stance().crouch);
                    self.frame = self.last();
                } else {
                    self.stand();
                }
            }
            Strike | Throw => {
                // turns to who went aside before the blow
                let aim = self.now().strikes.first().map_or(0., |s| s.aim);
                let to = Quat::from_rotation_y(-aim) * flat(self.foe - self.at).normalize_or(self.face);
                let off = -self.face.cross(to).y.atan2(self.face.dot(to));
                if self.frame < self.now().begins() as f32 && self.met.is_none() {
                    // (in time for a cut that comes at once)
                    let most = (aim.abs() / (self.now().begins() * 2) as f32).max(0.05);
                    self.face = Quat::from_rotation_y((-off).clamp(-most, most)) * self.face;
                }
            }
            Land | Rise | Repelled | Shift => {
                if ended || self.act == Shift && self.now().kind == "KAMAE" && self.age > 10 {
                    if self.now().kind == "RELOAD" {
                        self.load = 6;
                    }
                    self.stand();
                }
            }
            Hurt | Guard => {
                self.stun = self.stun.saturating_sub(1);
                if self.act == Guard && ended && self.clip == self.stance().parry {
                    (self.clip, self.frame) = (self.stance().repelled, 0.);
                }
                if self.stun == 0 {
                    if self.view().crouch {
                        self.start(Crouch, crouch);
                        self.frame = self.last();
                    } else {
                        self.stand();
                    }
                }
            }
            Fall => {
                if ended && !self.air() {
                    self.act = Lie;
                    self.age = 0;
                }
            }
            Lie => {
                if self.health > 0 && self.age > 18 {
                    self.rise(ahead);
                }
            }
            Win => {}
        }
    }
    fn rise(&mut self, ahead: i8) {
        let clips = &self.data.clips;
        let mark = |p: &Pose| clips::marks(&clips.bones.world(p), clips.blades[0]);
        let now = mark(&self.pose);
        // (of those from the back or the belly, the one that goes their way)
        let cost = |n: &u16| {
            let c = &clips.all[n];
            let near = c.frames[..6].iter().map(|p| clips::apart(&mark(p), &now)).fold(f32::MAX, f32::min);
            near - 0.1 * f32::from(ahead) * c.travel().z
        };
        let best = clips.common("OKIAGARI").into_iter().min_by(|a, b| cost(a).total_cmp(&cost(b)));
        self.start(Rise, best.unwrap_or(self.stance().idle));
    }

    /// What was thrown goes on.
    fn fly(&mut self) {
        let floor = self.floor;
        let hand = self.position() + Vec3::Y * 1.2;
        for s in &mut self.shots {
            s.was = s.at;
            s.age += 1;
            if let Some(t) = &mut s.spent {
                *t += 1;
                continue;
            }
            let What::Extra(extra) = s.what else {
                s.at += s.way;
                continue;
            };
            match extra {
                Extra::Bomb(_) | Extra::Trifle(_) => s.way.y -= PULL,
                Extra::Returns(_) if s.age > 22 => {
                    let back = (hand - s.at).normalize_or(Vec3::Y) * 0.17;
                    s.way += (back - s.way) * 0.12;
                }
                Extra::Frog(_) => s.way.y = 0.055 * (1. - (s.age % 22) as f32 / 10.5),
                _ => {}
            }
            s.at += s.way;
            if s.at.y < floor + 0.05 {
                s.at.y = floor + 0.05;
                match extra {
                    Extra::Bomb(_) => s.spent = Some(0),
                    Extra::Frog(_) => {}
                    _ => s.way = Vec3::ZERO,
                }
            }
        }
        let bursts = self.shots.iter().filter(|s| s.spent == Some(0) && s.what != What::Bullet).count();
        if bursts > 0 {
            self.hear(roster::SHOTS[0], 0.6);
        }
        self.shots.retain(|s| match s.what {
            What::Bullet => s.spent.is_none() && s.age < 20,
            What::Extra(Extra::Bomb(_)) => s.spent.map_or(s.age < 120, |t| t < 30),
            What::Extra(Extra::Dirt) => s.age < 30,
            What::Extra(Extra::Cry) => s.age < 40,
            What::Extra(Extra::Returns(_)) => s.age < 26 || s.at.distance(hand) > 0.4 && s.age < 110,
            What::Extra(Extra::Frog(_)) => s.spent.is_none() && s.age < 150,
            What::Extra(_) => s.spent.is_none() && s.age < 70,
        });
    }

    /// Time goes by: the motion goes on and takes them with it.
    fn go_on(&mut self) {
        let way = turn(self.face);
        self.fade = self.fade.saturating_sub(1);
        self.push *= 0.86;
        self.at += self.push;
        let place = |me: &Self, frame: f32| {
            let t = me.sample(me.clip, frame)[0].t;
            Vec3::new(-t.x, 0., -t.z)
        };
        let (was, last) = (self.frame, self.last());
        let mut frame = was + 0.5 * self.pace;
        let rounds = matches!(self.act, Stand | Walk(_) | Run) && last > 0.;
        if rounds && frame > last {
            frame -= last;
            self.at += way * (place(self, last) - place(self, was) + place(self, frame) - place(self, 0.));
        } else {
            frame = frame.min(last);
            self.at += way * (place(self, frame) - place(self, was));
        }
        self.frame = frame;
        if self.act == Run {
            self.at += self.face * 0.062;
        }
        if self.air() {
            self.at += self.drift;
            self.at.y += self.speed;
            self.speed -= PULL;
            if self.at.y <= 0. {
                (self.at.y, self.speed) = (0., 0.);
            }
        }
        self.at.y = self.at.y.max(0.);
    }
    /// What this frame of the motion has in it.
    fn happens(&mut self) {
        let (now, step) = (self.frame, 0.5 * self.pace);
        let due = |f: usize| now >= f as f32 && now - step < f as f32;
        let data = Arc::clone(&self.data);
        let clip = &data.clips.all[&self.clip];
        if self.act == Strike {
            if clip.strikes.iter().any(|s| due(s.from.saturating_sub(2))) {
                let which = roster::SWING[self.tick as usize % 2];
                self.hear(which, 0.45);
            }
            if clip.shot.is_some_and(due) && self.load > 0 {
                self.load -= 1;
                let at = self.data.clips.tip(&self.shown, 0);
                // (whoever is ahead is hit in the middle)
                let far = flat(self.foe - at).length().max(0.5);
                let aim = Vec3::Y * ((self.foe.y + 1.05 - at.y) / far).clamp(-1., 1.) + self.face;
                self.shots.push(Shot {
                    what: What::Bullet,
                    at,
                    was: at,
                    way: aim.normalize() * 0.9,
                    age: 0,
                    spent: None,
                    done: false,
                });
                let pistol = usize::from(self.data.name() == "SCHUVALTZ KATZE");
                self.hear(roster::SHOTS[pistol], 0.7);
            }
        } else if self.act == Throw && due(self.leaves()) {
            let extra = if self.dirt() { Extra::Dirt } else { self.extra() };
            let far = flat(self.foe - self.at).length();
            let (speed, rise) = match extra {
                Extra::Thrown(_) => (0.2, 0.),
                Extra::Returns(_) => (0.17, 0.),
                Extra::Bomb(_) => ((far / 34.).clamp(0.04, 0.14), 0.075),
                Extra::Frog(_) => (0.06, 0.),
                Extra::Trifle(_) => (0.09, 0.02),
                Extra::Dirt => (0.05, 0.),
                Extra::Cry => (0., 0.),
            };
            let at = if extra == Extra::Cry { self.shown[HEAD].0 } else { self.shown[HANDS[1]].0 };
            let down = if matches!(extra, Extra::Thrown(_) | Extra::Returns(_)) {
                (self.foe.y + 1.1 - at.y) / far.max(1.)
            } else {
                0.
            };
            let way = self.face * speed + Vec3::Y * (rise + down.clamp(-0.6, 0.3) * speed);
            self.shots.push(Shot { what: What::Extra(extra), at, was: at, way, age: 0, spent: None, done: false });
            if extra == Extra::Cry {
                self.say(&[11]);
            } else {
                self.hear(roster::SWING[0], 0.5);
            }
        }
    }

    fn ball(&self, bone: usize, off: Vec3, radius: f32) -> Sweep {
        let size = self.data.clips.bones.scale;
        let [from, to] = [&self.previous, &self.shown].map(|w| w[bone].0 + w[bone].1 * off * size);
        Sweep { from, to, radius: radius * size }
    }
    /// What others bump into: the trunk and the thighs.
    pub fn body(&self) -> Vec<Sweep> {
        let x = Vec3::X;
        let list = [(CHEST, 0.3, 0.19), (CHEST, 0.08, 0.17), (HIPS, 0.08, 0.17), (13, 0.2, 0.11), (16, 0.2, 0.11)];
        let still = |b: Sweep| Sweep { from: b.to, ..b };
        list.into_iter().map(|(b, off, r)| still(self.ball(b, x * off, r))).collect()
    }
    fn hurt(&self) -> Vec<Sweep> {
        let x = Vec3::X;
        #[rustfmt::skip]
        let list = [
            (HEAD, 0.12, 0.14), (CHEST, 0.38, 0.17), (CHEST, 0.2, 0.17), (CHEST, 0.02, 0.17), (HIPS, 0.1, 0.18),
            (5, 0.13, 0.09), (6, 0.11, 0.08), (9, 0.13, 0.09), (10, 0.11, 0.08),
            (13, 0.12, 0.13), (13, 0.32, 0.11), (14, 0.12, 0.1), (14, 0.34, 0.09),
            (16, 0.12, 0.13), (16, 0.32, 0.11), (17, 0.12, 0.1), (17, 0.34, 0.09),
        ];
        list.into_iter().map(|(b, off, r)| self.ball(b, x * off, r)).collect()
    }
    /// The cut that goes on now.
    fn cut(&self) -> Option<usize> {
        let on = self.frame as usize;
        let all = self.now().strikes.iter().enumerate();
        let mut now = all.filter(|(k, s)| (s.from - 1..s.to).contains(&on) && self.struck.is_none_or(|was| *k > was));
        now.next().map(|s| s.0).filter(|_| self.act == Strike)
    }
    /// What can hurt now: a cut of the blade, or something in the air, by its place.
    fn out(&self) -> Option<(Result<usize, usize>, Vec<Sweep>)> {
        if let Some(k) = self.cut() {
            let mut all = vec![];
            for hand in 0..if self.data.second && Clips::out(&self.pose) { 2 } else { 1 } {
                // (from the arms on: a rush ends nearer to the other than the hilt is)
                let ends = |w: &World| (w[WEAPON + hand].0.lerp(w[CHEST].0, 0.4), self.data.clips.tip(w, hand));
                let ((a, b), (c, d)) = (ends(&self.previous), ends(&self.shown));
                let n = (a.distance(b) / 0.12).ceil();
                let ball = |t: f32| Sweep { from: a.lerp(b, t), to: c.lerp(d, t), radius: 0.09 };
                all.extend((0..=n as i32).map(|i| ball(i as f32 / n)));
            }
            return Some((Ok(k), all));
        }
        let hurts = |s: &Shot| {
            let ball = |radius: f32| Some(Sweep { from: s.was, to: s.at, radius });
            match s.what {
                _ if s.done => None,
                What::Bullet => ball(0.08),
                What::Extra(Extra::Bomb(_)) => ball(if s.spent.is_some_and(|t| t < 6) { 0.95 } else { 0.1 }),
                What::Extra(Extra::Cry) => ball(2.2).filter(|_| (2..8).contains(&s.age)),
                What::Extra(Extra::Dirt) => ball(0.3 + s.age as f32 * 0.02).filter(|_| s.age < 14),
                What::Extra(Extra::Frog(_)) => ball(0.2),
                What::Extra(_) => ball(0.14),
            }
        };
        let mut all = self.shots.iter().enumerate().filter(|s| s.1.spent.is_none_or(|t| t < 6));
        all.find_map(|(k, s)| Some((Err(k), vec![hurts(s)?])))
    }
    fn attack(&self, out: Result<usize, usize>, volumes: Vec<Sweep>) -> Option<Attack> {
        let clip = self.now();
        let (damage, level, falls, stun) = match out {
            Ok(k) => {
                let s = clip.strikes[k];
                let slow = clip.begins() > 11;
                let weight =
                    (s.speed / 46.).clamp(0.6, 1.35) * if slow { 1.25 } else { 1. } * if k > 0 { 0.6 } else { 1. };
                let size = self.data.clips.bones.scale;
                let level = match s.height / size {
                    _ if self.stab => Level::Ground,
                    h if h < 0.42 => Level::Low,
                    h if h > 1.4 && h < 2. && s.side.abs() > 0.45 => Level::High,
                    _ => Level::Mid,
                };
                let hard = self.leap || slow && s.speed > 40. || clip.travel().z > 1.6 || level == Level::Low;
                let more = clip.strikes.get(k + 1).map(|n| (n.from - s.from) as u32 * 2 + 8);
                let stun = if weight > 1.1 { 32 } else { 24 };
                (self.data.power * weight, level, hard && more.is_none(), more.map_or(stun, |m| m.clamp(stun, 60)))
            }
            Err(k) => match self.shots.get(k)?.what {
                What::Bullet => (1000., Level::Mid, false, 26),
                What::Extra(e) => match e {
                    Extra::Thrown(_) => (500., Level::High, false, 24),
                    Extra::Returns(_) => (450., Level::High, false, 24),
                    Extra::Bomb(_) => (1100., Level::Mid, true, 30),
                    Extra::Frog(_) => (450., Level::Low, false, 24),
                    Extra::Trifle(_) => (30., Level::High, false, 12),
                    Extra::Cry => (40., Level::Mid, false, 50),
                    Extra::Dirt => (60., Level::Mid, false, 44),
                },
            },
        };
        let hurt = |k: f32| (damage * SCALE[self.combo.min(7)] * k) as i32;
        let slide = |k: f32| {
            let travel = if out.is_ok() { 0.35 } else { 0.15 } * k * if falls { 1.6 } else { 1. };
            Impulse { speed: travel / 6., travel }
        };
        Some(Attack {
            name: self.motion(),
            level,
            damage: hurt(1.),
            native_damage: hurt(1.) * LIFE / 10000,
            impulses: Some([slide(1.), slide(1.2), slide(0.8)]),
            turn: None,
            limb: u32::from(level == Level::High),
            kick: None,
            stun,
            knockdown: falls,
            counter_knockdown: falls,
            rise: falls.then_some(if level == Level::Low { 0. } else { 0.3 }),
            counter_stun: stun + 4,
            guard_stun: if damage > 1000. { 20 } else { 16 },
            counter_damage: hurt(COUNTER),
            unblockable: matches!(out, Err(k) if self.shots[k].what == What::Extra(Extra::Cry)),
            volumes,
        })
    }

    pub fn view(&self) -> View {
        let next = self.now().strikes.iter().position(|s| self.act == Strike && s.from as f32 > self.frame);
        let next = next.and_then(|k| {
            let left = (self.now().strikes[k].from as f32 - self.frame) * 2. / self.pace;
            Some((self.attack(Ok(k), vec![])?, left.ceil() as u32))
        });
        let back = self.dirs.front().is_some_and(|d| matches!(d, 1 | 4));
        let bent = self.pose[0].t.y < 0.68 * self.data.clips.bones.scale;
        View {
            position: self.position(),
            forward: self.face,
            health: self.health,
            crouch: match self.act {
                Crouch => true,
                Guard | Hurt => self.low,
                Strike | Throw => bent && !self.air(),
                _ => false,
            },
            guard: self.act == Guard || self.neutral() && back && self.wants.is_none(),
            down: self.health == 0 || self.act == Lie,
            air: self.air() || self.act == Fall,
            attacking: matches!(self.act, Strike | Throw),
            invulnerable: matches!(self.act, Win | Rise),
            head: Some(self.shown[HEAD].0),
            hurt: self.hurt(),
            attack: self.out().and_then(|(o, volumes)| self.attack(o, volumes)),
            windup: next,
        }
    }

    pub fn connected(&mut self, c: &Contact) {
        let Some((out, _)) = self.out() else { return };
        let heavy = c.attack.damage >= 1000 || c.attack.knockdown;
        let steel = match out {
            Ok(k) => {
                self.struck = Some(k);
                // a heavy cut that is parried throws the blade back
                if c.blocked && self.now().begins() > 11 && k + 1 == self.now().strikes.len() && !self.air() {
                    let all = self.data.clips.common("HAJIKARE");
                    if let Some(clip) = all.get(self.tick as usize % all.len().max(1)) {
                        self.start(Repelled, *clip);
                    }
                }
                self.met = Some(0);
                true
            }
            Err(k) => {
                let s = &mut self.shots[k];
                s.done = true;
                match s.what {
                    What::Bullet | What::Extra(Extra::Thrown(_) | Extra::Frog(_) | Extra::Trifle(_)) => {
                        s.spent = Some(0)
                    }
                    What::Extra(Extra::Bomb(_)) if s.spent.is_none() => s.spent = Some(0),
                    _ => {}
                }
                !matches!(s.what, What::Extra(Extra::Cry | Extra::Dirt | Extra::Trifle(_)))
            }
        };
        let way = c
            .attack
            .volumes
            .iter()
            .map(|v| v.to - v.from)
            .fold(Vec3::ZERO, |a, b| if b.length() > a.length() { b } else { a });
        if steel {
            self.spark =
                Some(Spark { at: c.point, age: 0, blocked: c.blocked, way: way.normalize_or(self.face), heavy });
            self.hear(
                if c.blocked {
                    roster::PARRY
                } else if heavy {
                    roster::KILL
                } else {
                    roster::HIT
                },
                0.6,
            );
        }
        if !c.blocked {
            self.combo += 1;
            self.chain = c.attack.stun + 12;
        }
    }

    pub fn hit(&mut self, c: &Contact, source: &View) {
        let way = flat(self.at - source.position).normalize_or(-self.face);
        if !c.blocked {
            self.health = (self.health - c.attack.damage).max(0);
        }
        if self.act == Lie {
            return;
        }
        let which = if c.blocked { 2 } else { usize::from(c.counter) };
        let travel = c.attack.impulses.map_or(0.25, |i| i[which].travel).clamp(0., 2.5);
        let stun = if c.blocked { c.attack.guard_stun } else { c.attack.stun };
        let low = self.view().crouch;
        let aloft = self.air() || self.act == Fall;
        let behind = self.face.dot(way) > 0.;
        self.face = if behind { way } else { -way };
        (self.leap, self.low, self.drift) = (false, low, Vec3::ZERO);
        self.push = way * travel * 0.14 / 0.86;
        if c.blocked {
            self.start(Guard, self.stance().parry);
            self.stun = stun.clamp(3, 75);
            return;
        }
        let data = Arc::clone(&self.data);
        let falls = data.clips.common("DTH");
        if c.attack.knockdown || c.counter && c.attack.counter_knockdown || self.health == 0 || aloft {
            let rise = c.attack.rise.unwrap_or(0.35).clamp(0., 1.2);
            let clip = match () {
                _ if behind => falls.get(2),
                _ if self.health == 0 => falls.get(1),
                _ => data.dam.first(),
            };
            self.start(Fall, clip.copied().unwrap_or(data.dam[0]));
            // (the longer ones only bleed at their end)
            self.pace = (self.last() / 22.).clamp(1., 1.8);
            self.speed = if aloft || rise > 0.7 { (2. * PULL * rise.max(0.2) * 0.9).sqrt() } else { 0. };
            self.say(&[11]);
        } else {
            // onto the knees, or a step back
            let clip = if stun > 40 { data.dam[4] } else { data.dam[1 + self.tick as usize % 2] };
            self.start(Hurt, clip);
            self.stun = stun.clamp(3, 75);
            self.pace = (self.last() * 2. / self.stun as f32).clamp(0.6, 2.5);
            self.say(&[10, 12, 13]);
        }
    }

    fn down(&mut self) {
        self.start(Lie, self.data.dam[0]);
        (self.frame, self.fade) = (self.last(), 0);
        self.settle(None);
    }
    /// Goes on by themselves, after another game had them.
    pub fn release(&mut self, v: &View) {
        self.health = v.health;
        self.pose(v.position, v.forward);
        if v.health <= 0 || v.down {
            self.down();
        }
    }

    pub fn grab(&self, other: &View) -> Option<Grab> {
        self.wants?;
        let at = other.hurt.first()?.to;
        let near = self.neutral() && flat(other.position - self.at).length() < REACH;
        near.then(|| Grab {
            name: "bushidoblade2_throw".into(),
            low: false,
            volumes: vec![Sweep { from: at, to: at, radius: 0.3 }],
        })
    }
    pub fn begin_grab(&mut self, other: &View) {
        self.calls.clear();
        self.face = flat(other.position - self.at).normalize_or(self.face);
        let data = Arc::clone(&self.data);
        let (clips, book) = (&data.clips, &data.book);
        let falls = clips.common("DTH");
        let which = match self.dirs.front() {
            Some(3 | 6 | 9) => 1,
            Some(1 | 4 | 7) => 2,
            Some(2) => 3,
            Some(8) => 4,
            _ => 0,
        };
        let (clip, goes, since) = match book.kills.len() {
            0 => {
                // (a firearm has no such motions: its first blow with the butt, and they fall)
                let blows = self.stance().blows.iter().flatten().flatten();
                let blow = blows.copied().find(|n| !clips.all[n].strikes.is_empty());
                let blow = blow.or(self.blow(0, 5)).unwrap_or(self.clip);
                (blow, vec![falls[1]], clips.all[&blow].begins() as u32 * 2)
            }
            n => {
                let (a, b) = book.kills[which % n];
                let end = &clips.all[&b].frames[clips.all[&b].last()];
                let mut all = vec![b];
                if end[0].t.y > 0.5 * clips.bones.scale {
                    let mark = |p: &Pose| clips::marks(&clips.bones.world(p), clips.blades[0]);
                    let far = |n: &u16| clips::apart(&mark(end), &mark(&clips.all[n].frames[0]));
                    all.extend(falls.iter().copied().min_by(|a, b| far(a).total_cmp(&far(b))));
                }
                (a, all, 0)
            }
        };
        self.start(Strike, clip);
        (self.push, self.drift, self.speed, self.at.y, self.fade) = (Vec3::ZERO, Vec3::ZERO, 0., 0., 0);
        let frames = &clips.all[&clip].frames;
        let tip = |f: usize| clips.tip(&clips.bones.world(&frames[f]), 0);
        let fast = |f: usize| tip(f).distance(tip(f - 1));
        let cut = (8..frames.len()).max_by(|a, b| fast(*a).total_cmp(&fast(*b))).unwrap_or(1) as u32 * 2;
        let root = frames[0][0].t;
        self.pair = Some(Pair {
            tick: 0,
            had: other.health,
            taken: 0,
            from: self.at - turn(self.face) * Vec3::new(-root.x, 0., -root.z),
            other: goes,
            since,
            // (who strikes steps up to the other)
            apart: 0.85 + clips.all[&clip].travel().z.max(0.),
            cut: if since > 0 { since } else { cut },
            broken: false,
            shown: self.shown,
        });
        self.settle(None);
    }
    /// `escape`: the other presses what breaks a throw. True when it is over: the other lies, or got away.
    pub fn step_grab(&mut self, escape: bool) -> bool {
        self.calls.clear();
        self.tick += 1;
        self.previous = self.shown;
        self.spark = self.spark.map(|s| Spark { age: s.age + 1, ..s }).filter(|s| s.age < 24);
        let data = Arc::clone(&self.data);
        let Some(mut pair) = self.pair.take() else { return true };
        pair.tick += 1;
        let falls: usize = pair.other.iter().map(|n| data.clips.all[n].last()).sum();
        let long = (pair.since + falls as u32 * 2).max(self.last() as u32 * 2);
        self.frame = (pair.tick as f32 / 2.).min(self.last());
        pair.broken |= escape && pair.tick < BREAK;
        let (tick, broken, cut) = (pair.tick, pair.broken, pair.cut);
        if tick == cut && !broken {
            // (with the motion that kills in the original)
            pair.taken = (data.power * 2.4) as i32;
        }
        self.pair = Some(pair);
        self.settle(None);
        if broken {
            self.hear(roster::PARRY, 0.6);
        } else if tick == cut {
            self.hear(roster::KILL, 0.7);
            let at = self.pair.as_ref().map_or(Vec3::ZERO, |p| p.shown[CHEST].0);
            self.spark = Some(Spark { at, age: 0, blocked: false, way: self.face, heavy: true });
        } else if tick == 4 {
            self.say(&[9]);
        }
        // they are where the motion took them
        let over = broken || tick >= long;
        if over {
            self.at = flat(self.shown[HIPS].0);
            self.stand();
        }
        over
    }
    pub fn victim(&self) -> View {
        let Some(pair) = &self.pair else { return View::default() };
        let (hips, head) = (pair.shown[HIPS].0, pair.shown[HEAD].0);
        // who lies on the back has the feet ahead
        let upwards = (pair.shown[CHEST].1 * Vec3::Y).y > 0.;
        let along = flat(if upwards { hips - head } else { head - hips });
        let lies = along.length() > 0.3 && !pair.broken;
        let mut at = flat(hips) + Vec3::Y * self.floor;
        if pair.broken {
            at = self.position() + self.face * 1.1;
        }
        View {
            health: (pair.had - pair.taken).max(0),
            position: at,
            forward: if lies { along.normalize() } else { -self.face },
            down: !pair.broken,
            head: Some(head),
            ..View::default()
        }
    }

    /// Which way the stick goes. It begins its blows here.
    fn think(&mut self, other: &View) -> u8 {
        let Some(mut mind) = self.mind else { return 5 };
        let far = flat(other.position - self.at).length();
        let reach = 0.75 + self.data.clips.blades[0].min(1.6) * 0.7;
        mind.ticks = mind.ticks.saturating_sub(1);
        if self.act == Strike && self.met == Some(4) && mind.chance() < 0.6 {
            self.pressed(1 << mind.of(2), [5, 6, 4][mind.of(3)], other);
        } else if matches!(self.act, Guard | Repelled) && self.age == 10 && mind.chance() < 0.35 {
            self.pressed(1 << mind.of(2), 5, other);
        } else if self.act == Rise && self.age == 4 && mind.chance() < 0.3 {
            self.pressed(1, 5, other);
        } else if self.act == Run && far < reach + 0.3 {
            self.pressed(1 << mind.of(2), 5, other);
        } else if self.neutral() {
            let threat = other.attack.is_some() || other.windup.as_ref().is_some_and(|w| w.1 < 12);
            if threat && far < reach + 0.8 && mind.ticks < 100 {
                // (once for each blow; 100 more says it is decided)
                let low = other.windup.as_ref().is_some_and(|w| w.0.level == Level::Low) || mind.chance() < 0.15;
                mind.dir = if mind.chance() < 0.5 { if low { 1 } else { 4 } } else { 5 };
                mind.ticks = 116;
            } else if mind.ticks == 0 || mind.ticks == 100 {
                let luck = mind.chance();
                (mind.dir, mind.ticks) = (5, 6 + mind.of(16) as u32);
                let near = if self.data.clips.gun { 1.2 } else { reach };
                match () {
                    _ if other.down && far < reach && luck < 0.25 => self.pressed(1, 2, other),
                    _ if other.down && far >= reach && luck < 0.6 => mind.dir = 6,
                    _ if other.down || other.invulnerable => mind.dir = if far < 1.3 { 4 } else { 5 },
                    _ if far < REACH && luck < 0.12 => self.pressed(3, [5, 6, 4][mind.of(3)], other),
                    _ if far < near && luck < 0.75 => self.pressed(1 << mind.of(2), 1 + mind.of(6) as u8, other),
                    _ if self.data.clips.gun && far > 1.2 && luck < 0.45 => self.pressed(1, 5, other),
                    _ if far > 1.6 && luck < 0.1 && self.rest == 0 => self.pressed(8, 5, other),
                    _ if luck > 0.95 => self.pressed(4, 5, other),
                    _ if far > reach + 0.5 && far < 3.5 && luck > 0.85 && self.stance().lunge.is_some() => self.lunge(),
                    _ if far > 3.4 && luck > 0.5 => self.start(Run, self.stance().dash),
                    _ => (mind.dir, mind.ticks) = (if far < 1. { 4 } else { 6 }, 10 + mind.of(16) as u32),
                }
            }
        }
        self.mind = Some(mind);
        if self.act == Run { 6 } else { mind.dir }
    }
}

#[cfg(test)]
mod tests;
