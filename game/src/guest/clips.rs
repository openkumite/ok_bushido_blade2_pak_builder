//! The disc's motions as a match with others uses them, and what can be measured of each: when the blade cuts, how high
//! and from which side.
use crate::model::{BONES, Local, Motions, Shape, Tips, WEAPON};
use anyhow::{Context, Result, ensure};
use glam::{Mat4, Quat, Vec3};
use ok_pak_common::rig::{Joint, Rig};
use std::{collections::BTreeMap, f32::consts::PI};

pub const HEAD: usize = 3;
pub const CHEST: usize = 2;
pub const HANDS: [usize; 2] = [7, 11];
pub const HIPS: usize = 12;
const THIGH: usize = 14;
pub const FEET: [usize; 2] = [15, 18];
/// What hangs at the hip: a scabbard or a second sword.
pub const BELT: usize = BONES;
pub const JOINTS: usize = BONES + 1;
/// The clips that all share come after a weapon's own.
pub const COMMON: u16 = 256;
pub const WIN: u16 = 512;

/// Every bone in its parent's space.
pub type Pose = [Local; BONES];
pub type World = [(Vec3, Quat); BONES];

/// While the blade cuts.
#[derive(Clone, Copy, Debug)]
pub struct Strike {
    pub from: usize,
    pub to: usize,
    /// How high the tip is where it is the farthest ahead.
    pub height: f32,
    /// Which way it goes there: to the right, or to the left below 0.
    pub side: f32,
    /// The fastest the tip is, in metres a second.
    pub speed: f32,
    /// How far beside them it goes, as an angle: they turn by as much before it.
    pub aim: f32,
}

pub struct Clip {
    pub kind: String,
    pub frames: Vec<Pose>,
    pub strikes: Vec<Strike>,
    /// The frame a firearm goes off in.
    pub shot: Option<usize>,
}
impl Clip {
    pub fn last(&self) -> usize {
        self.frames.len() - 1
    }
    /// The frame of the first blow.
    pub fn begins(&self) -> usize {
        self.shot.or(self.strikes.first().map(|s| s.from)).unwrap_or(self.last())
    }
    /// How far it goes along the floor, seen from the fighter.
    pub fn travel(&self) -> Vec3 {
        // (the motions look the other way)
        let d = self.frames[self.last()][0].t - self.frames[0][0].t;
        Vec3::new(-d.x, 0., -d.z)
    }
}

/// The bones of one fighter.
pub struct Skeleton {
    parent: [Option<usize>; BONES],
    offset: [Vec3; BONES],
    order: Vec<usize>,
    pub scale: f32,
    tips: Tips,
}

impl Skeleton {
    pub fn new(shape: &Shape) -> Result<Self> {
        ensure!(shape.rest.len() > BONES && !shape.skin.is_empty(), "not a fighter");
        let mut parent = [None; BONES];
        for &(i, p) in shape.order.iter().filter(|o| o.0 < BONES) {
            parent[i] = p.filter(|p| *p < BONES);
        }
        let order = shape.order.iter().map(|o| o.0).filter(|i| *i < BONES).collect();
        let offset = std::array::from_fn(|i| shape.rest[i].t);
        // (0.39: the thigh in every motion set)
        Ok(Self { parent, offset, order, scale: offset[THIGH].length() / 0.39, tips: shape.tips() })
    }
    /// Over the place they stand at, looking along +Z.
    pub fn world(&self, pose: &Pose) -> World {
        let mut world = [(Vec3::ZERO, Quat::IDENTITY); BONES];
        for &i in &self.order {
            let (at, way) = self.parent[i].map_or((Vec3::ZERO, Quat::from_rotation_y(PI)), |p| world[p]);
            let t = match i {
                0 | WEAPON.. => pose[i].t,
                _ => self.offset[i],
            };
            world[i] = (at + way * t, way * pose[i].r);
        }
        let lift = self.tips.under(|bone| Mat4::from_rotation_translation(world[bone].1, world[bone].0));
        world.iter_mut().for_each(|p| p.0.y += lift);
        world
    }
    /// The motions are made for a fighter of scale 1.
    fn fit(&self, pose: &mut Pose) {
        for i in [0, WEAPON, WEAPON + 1] {
            pose[i].t *= self.scale;
        }
    }
    /// Upright with the arms out, as other games' rigs are. `held`: from the hands to what they hold.
    pub fn rig(&self, held: [Mat4; 2], belt: Mat4) -> Rig {
        use Joint::*;
        let up = Quat::from_mat3(&glam::Mat3::from_cols(Vec3::Y, Vec3::Z, Vec3::X));
        let turn = |z: f32| Quat::from_rotation_z(z) * up;
        let way = |i: usize| match i {
            5..=7 => turn(-PI / 2.),
            9..=11 => turn(PI / 2.),
            12..=14 | 16 | 17 => turn(PI),
            15 | 18 => Quat::from_rotation_y(PI),
            // (its face is along its +X, its crown along its +Z)
            HEAD => Quat::from_mat3(&glam::Mat3::from_cols(Vec3::Z, Vec3::X, Vec3::Y)),
            _ => up,
        };
        let long = |i: usize| self.offset[i].length();
        let mut bind = vec![Mat4::IDENTITY; JOINTS];
        // (a sole is this far under the ankle)
        let tall = self.offset[13].x + long(14) + long(15) + 0.13 * self.scale;
        for &i in &self.order {
            let at = match self.parent[i] {
                None => Vec3::Y * tall,
                Some(p) => bind[p].transform_point3(self.offset[i]),
            };
            bind[i] = Mat4::from_rotation_translation(way(i), at);
        }
        bind[WEAPON] = bind[HANDS[1]] * held[1];
        bind[WEAPON + 1] = bind[HANDS[0]] * held[0];
        bind[BELT] = bind[HIPS] * belt;
        let mut parent = self.parent.to_vec();
        (parent[WEAPON], parent[WEAPON + 1]) = (Some(HANDS[1]), Some(HANDS[0]));
        parent.push(Some(HIPS));
        // (the rigs' L is the right hand's side)
        let kind = |i: usize| {
            Some(match i {
                1 => Waist,
                CHEST => Chest,
                HEAD => Head,
                4 => CollarR,
                5 => ArmR,
                6 => ElbowR,
                7 => HandR,
                8 => CollarL,
                9 => ArmL,
                10 => ElbowL,
                11 => HandL,
                HIPS => Hips,
                13 => ThighR,
                14 => KneeR,
                15 => FootR,
                16 => ThighL,
                17 => KneeL,
                18 => FootL,
                _ => return None,
            })
        };
        Rig::new(bind, parent, (0..JOINTS).map(kind).collect(), 1., None)
    }
}

/// `grip`: the weapons stay in the hands on the way from one pose to the other.
pub fn lerp(bones: &Skeleton, a: &Pose, b: &Pose, t: f32, grip: bool) -> Pose {
    let mut pose: Pose = std::array::from_fn(|i| Local { t: a[i].t.lerp(b[i].t, t), r: a[i].r.slerp(b[i].r, t) });
    if grip {
        let [wa, wb, now] = [a, b, &pose].map(|p| bones.world(p));
        for (weapon, hand) in [(WEAPON, HANDS[1]), (WEAPON + 1, HANDS[0])] {
            let held = |w: &World| {
                let back = w[hand].1.inverse();
                (back * (w[weapon].0 - w[hand].0), back * w[weapon].1)
            };
            // (one of them does not hold it)
            if [&wa, &wb].iter().any(|w| held(w).0.length() > 0.45) {
                continue;
            }
            let ((ta, ra), (tb, rb)) = (held(&wa), held(&wb));
            let (at, way) = now[hand];
            let (at, way) = (at + way * ta.lerp(tb, t), way * ra.slerp(rb, t));
            let (from, back) = (now[1].0, now[1].1.inverse());
            pose[weapon] = Local { t: back * (at - from), r: back * way };
        }
    }
    pose
}

/// The joints two poses are compared by, and the tip of the blade.
pub fn marks(w: &World, blade: f32) -> [Vec3; 11] {
    let foot = Vec3::new(w[0].0.x, 0., w[0].0.z);
    let joint = [1, HEAD, 6, 7, 10, 11, 14, 15, 17, 18].map(|i| w[i].0 - foot);
    std::array::from_fn(|i| joint.get(i).copied().unwrap_or(w[WEAPON].0 + w[WEAPON].1 * Vec3::Z * -blade - foot))
}
pub fn apart(a: &[Vec3; 11], b: &[Vec3; 11]) -> f32 {
    (a.iter().zip(b).map(|(a, b)| a.distance_squared(*b)).sum::<f32>() / 11.).sqrt()
}

/// A weapon's motions and the common ones, for one fighter.
pub struct Clips {
    pub all: BTreeMap<u16, Clip>,
    pub bones: Skeleton,
    /// How far the tip is from the hands, for each hand's weapon.
    pub blades: [f32; 2],
    pub gun: bool,
}

impl Clips {
    /// `sets`: a weapon's own and the common one, then the winning poses, of which they use the one called `win`.
    /// `blades`: 0 for a hand without one. `gun`: the first is a firearm.
    pub fn new(bones: Skeleton, sets: [&Motions; 3], win: &str, blades: [f32; 2], gun: bool) -> Result<Self> {
        let mut me = Self { all: BTreeMap::new(), bones, blades, gun };
        for (first, set) in [(0, sets[0]), (COMMON, sets[1]), (WIN, sets[2])] {
            for (n, kind, mut frames) in set.frames().filter(|c| first != WIN || c.1 == win) {
                frames.iter_mut().for_each(|f| me.bones.fit(f));
                let strikes =
                    if matches!(kind, "ATTACK" | "HOM_AT") { me.strikes(&frames, kind == "HOM_AT") } else { vec![] };
                let shot =
                    if gun && first == 0 && kind == "ATTACK" { me.shot(&frames, strikes.is_empty()) } else { None };
                let id = first + if first == WIN { 0 } else { u16::from(n) };
                me.all.insert(id, Clip { kind: kind.to_owned(), frames, strikes, shot });
            }
        }
        me.all.get(&WIN).context("no winning pose")?;
        Ok(me)
    }
    /// The recoil throws up a weapon that was held still, or (`or_else`) moved evenly, pointing ahead.
    fn shot(&self, frames: &[Pose], or_else: bool) -> Option<usize> {
        let world: Vec<_> = frames.iter().map(|f| self.bones.world(f)).collect();
        let turn = |f: usize| world[f][WEAPON].1.angle_between(world[f - 1][WEAPON].1).to_degrees();
        let ahead = |f: usize| (self.tip(&world[f], 0) - world[f][WEAPON].0).z > 0.7 * self.blades[0];
        let before = |f: usize| turn(f - 1).max(turn(f - 2));
        let still = (3..frames.len()).find(|&f| turn(f) > 3.5 && before(f) < 1. && ahead(f - 1));
        still.or_else(|| {
            (3..frames.len()).find(|&f| or_else && turn(f) > 8. && turn(f) > 2.5 * before(f) && ahead(f - 1))
        })
    }
    fn kind(&self, kind: &str, ids: std::ops::Range<u16>) -> Vec<u16> {
        self.all.range(ids).filter(|c| c.1.kind == kind).map(|c| *c.0).collect()
    }
    pub fn common(&self, kind: &str) -> Vec<u16> {
        // (the firearms' sets have all of it again)
        let ids = if self.gun { 0..COMMON } else { COMMON..WIN };
        Some(self.kind(kind, ids)).filter(|l| !l.is_empty()).unwrap_or_else(|| self.kind(kind, COMMON..WIN))
    }
    /// Those of the weapon's own set, or the common ones.
    pub fn of(&self, kind: &str) -> Vec<u16> {
        Some(self.kind(kind, 0..COMMON)).filter(|l| !l.is_empty()).unwrap_or_else(|| self.common(kind))
    }
    pub fn tip(&self, w: &World, hand: usize) -> Vec3 {
        let (at, way) = w[WEAPON + hand];
        at + way * Vec3::Z * -self.blades[hand]
    }
    /// Whether the second weapon, or the scabbard, is in the hand: it is in the middle of the body otherwise.
    pub fn out(pose: &Pose) -> bool {
        pose[WEAPON + 1].t.length() > 0.1
    }

    /// The disc's own list of these is not known: a blade cuts while its tip is fast and ahead.
    /// (`leap`: it rises faster than it comes down, and that is what cuts.)
    fn strikes(&self, frames: &[Pose], leap: bool) -> Vec<Strike> {
        let world: Vec<_> = frames.iter().map(|f| self.bones.world(f)).collect();
        let mut hot = vec![(0f32, Vec3::ZERO, Vec3::ZERO); frames.len()];
        for hand in 0..2 {
            for f in 1..frames.len() {
                if hand == 1 && !(self.blades[1] > 0. && Self::out(&frames[f]) && Self::out(&frames[f - 1])) {
                    continue;
                }
                let [was, now] = [f - 1, f].map(|f| self.tip(&world[f], hand));
                let ahead = now.z - world[f][0].0.z;
                let speed = (now - was).length() * 30.;
                if ahead > 0.25 && speed > hot[f].0 {
                    hot[f] = (speed, now, now - was);
                }
            }
        }
        let top = hot.iter().map(|h| h.0).fold(0., f32::max);
        if top < 20. {
            return vec![];
        }
        let live = |f: usize| hot[f].0 > (top * if leap { 0.35 } else { 0.5 }).max(11.);
        let mut all: Vec<Strike> = vec![];
        let mut f = 1;
        while f < hot.len() {
            if !live(f) {
                f += 1;
                continue;
            }
            let from = f;
            // (one slower frame does not end a cut)
            while f < hot.len() && (live(f) || f + 1 < hot.len() && live(f + 1)) {
                f += 1;
            }
            // (and the blade is through only where it has slowed down)
            while f < hot.len() && hot[f].0 > (top * 0.15).max(5.) {
                f += 1;
            }
            // (a feint stops over the head)
            // (a fast one crosses the middle between two frames)
            let blade = (from..f).filter(|f| hot[*f].0 > 0.).flat_map(|f| {
                let ends = |f: usize| {
                    let body = world[f][0].0 * Vec3::new(1., 0., 1.);
                    (world[f][WEAPON].0 - body, self.tip(&world[f], 0) - body)
                };
                let (a, b) = (ends(f - 1), ends(f));
                (0..64).map(move |i| {
                    let (t, along) = ((i / 8 + 1) as f32 / 8., (i % 8 + 3) as f32 / 10.);
                    a.0.lerp(b.0, t).lerp(a.1.lerp(b.1, t), along)
                })
            });
            let hurts = blade.filter(|p| p.z > 0.45 && p.x.abs() < 0.7 && p.y < 1.7 * self.bones.scale);
            let Some(near) = hurts.min_by(|a, b| a.x.abs().total_cmp(&b.x.abs())) else { continue };
            let aim = if near.x.abs() > 0.15 { near.x.atan2(near.z) } else { 0. };
            let far = (from..f).max_by(|a, b| hot[*a].1.z.total_cmp(&hot[*b].1.z)).unwrap_or(from);
            let speed = hot[from..f].iter().map(|h| h.0).fold(0., f32::max);
            all.push(Strike { from, to: f, height: hot[far].1.y, side: hot[far].2.x, speed, aim });
        }
        all
    }
}
