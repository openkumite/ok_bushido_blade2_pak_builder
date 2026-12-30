//! What a fighter can do with a weapon. The disc's own move tables are not decoded, so the clips are put to use by what
//! they show: a blow belongs to the stance it begins in, and follows another where it goes on from a pose of that one.
use super::clips::{Clips, Pose, Strike, apart, marks};
use anyhow::{Context, Result};
use glam::Vec3;
use std::collections::{BTreeMap, BTreeSet};

/// How far two poses may be apart for one motion to go on into the other, in metres a joint.
const NEAR: f32 = 0.13;
/// Ways of the stick with a button, seen by who looks to the right: as on a telephone turned over, then two taps ahead,
/// two taps back, a quarter turn ahead and one back.
pub const WAYS: usize = 14;
pub const TAPS: [usize; 4] = [10, 11, 12, 13];

/// A way to hold the weapon.
#[derive(Debug, Default)]
pub struct Stance {
    pub idle: u16,
    /// Back, ahead, to the left, to the right.
    pub steps: [u16; 4],
    pub walks: [u16; 4],
    pub parry: u16,
    pub repelled: u16,
    pub crouch: u16,
    pub low_step: u16,
    pub dash: u16,
    /// The sword is in its scabbard.
    pub sheathed: bool,
    /// From the guard into a run and back.
    pub run: [u16; 2],
    /// A leap at the other: it begins, strikes and ends.
    pub lunge: Option<[u16; 3]>,
    /// By button (the frontal cut, the reverse one) and way.
    pub blows: [[Option<u16>; WAYS]; 2],
}

pub struct Book {
    pub stances: Vec<Stance>,
    /// From one stance into another.
    pub shifts: BTreeMap<(usize, usize), u16>,
    /// Where a clip goes on into which others.
    pub follows: BTreeMap<u16, Vec<(usize, u16)>>,
    /// Blows out of a crouch, a run and a recoil, by button.
    pub low: [Vec<u16>; 2],
    pub running: [Vec<u16>; 2],
    pub ripostes: [Vec<u16>; 2],
    /// Those out of getting up, by the clip they get up with.
    pub rising: BTreeMap<u16, u16>,
    /// Who goes first and who dies of it.
    pub kills: Vec<(u16, u16)>,
    /// The stance a clip ends in.
    pub home: BTreeMap<u16, usize>,
    /// Blows there was no command left for.
    pub spare: Vec<u16>,
}

impl Book {
    /// `sheathed`: the last stance has the sword in its scabbard.
    pub fn new(clips: &Clips, sheathed: bool) -> Result<Self> {
        let mark = |p: &Pose| marks(&clips.bones.world(p), clips.blades[0]);
        let marked: BTreeMap<u16, Vec<_>> =
            clips.all.iter().map(|(n, c)| (*n, c.frames.iter().map(mark).collect())).collect();
        let first = |n: u16| marked[&n][0];
        let all = |kind: &str| clips.of(kind);
        // (a still picture of a stance follows its motion)
        let mut idles = all("KAMAE");
        let list = idles.clone();
        idles.retain(|n| *n == 0 || !list.contains(&(n - 1)));
        anyhow::ensure!(!idles.is_empty(), "no stance");
        let nearest = |p: &[Vec3; 11]| {
            let far = |s: usize| apart(p, &first(idles[s]));
            (0..idles.len()).min_by(|a, b| far(*a).total_cmp(&far(*b))).unwrap_or(0)
        };
        let mut stances = vec![];
        for (s, idle) in idles.iter().enumerate() {
            // (the clips of a stance are together in the file, these before the idle one and most others after it)
            let far = |n: u16, s: usize| n.abs_diff(idles[s]);
            let of = |kind: &str| {
                let whose = |n: u16| match kind {
                    "STEP" | "UKE" => idles.iter().position(|i| *i >= n),
                    "HOM_ST" | "HOM_AT" | "HOM_ED" => (0..idles.len()).min_by_key(|s| far(n, *s)),
                    _ => idles.iter().rposition(|i| *i <= n),
                };
                all(kind).into_iter().filter(|n| whose(*n) == Some(s)).collect::<Vec<_>>()
            };
            let one = |kind: &str| {
                let own = of(kind).into_iter().min_by_key(|n| far(*n, s));
                let any =
                    || clips.common(kind).first().copied().or_else(|| all(kind).into_iter().min_by_key(|n| far(*n, s)));
                own.or_else(any).with_context(|| format!("no {kind}"))
            };
            let four = |kind: &str| -> Result<[u16; 4]> {
                let mut list = of(kind);
                if list.len() < 4 {
                    list = all(kind);
                }
                let ways = [Vec3::NEG_Z, Vec3::Z, Vec3::X, Vec3::NEG_X];
                let far = |n: &u16, way: Vec3| clips.all[n].travel().dot(way);
                let best = ways.map(|w| list.iter().copied().max_by(|a, b| far(a, w).total_cmp(&far(b, w))));
                let [Some(a), Some(b), Some(c), Some(d)] = best else { anyhow::bail!("no {kind}") };
                Ok([a, b, c, d])
            };
            let lunge = ["HOM_ST", "HOM_AT", "HOM_ED"].map(|k| of(k).first().copied());
            stances.push(Stance {
                idle: *idle,
                steps: four("STEP")?,
                walks: four("WALK")?,
                parry: one("UKE")?,
                repelled: one("HAJI").or_else(|_| one("HAJIKARE"))?,
                crouch: one("SYAGAMI")?,
                dash: one("RUN")?,
                sheathed: s == 2 && sheathed,
                low_step: one("SYASTEP")?,
                run: [one("RUN_ST")?, one("RUN_ED")?],
                lunge: match lunge {
                    [Some(a), Some(b), Some(c)] => Some([a, b, c]),
                    _ => None,
                },
                blows: Default::default(),
            });
        }
        let mut shifts = BTreeMap::new();
        for n in all("KAMAE_KA") {
            let end = marked[&n][marked[&n].len() - 1];
            shifts.entry((nearest(&first(n)), nearest(&end))).or_insert(n);
        }

        // each blow once: many are the same in several stances
        let mut blows: Vec<u16> = vec![];
        for n in clips.of("ATTACK").into_iter().chain(clips.common("ATTACK")).chain(clips.of("MOVE")) {
            let same = |b: &u16| {
                let (a, b) = (&marked[&n], &marked[b]);
                a.len() == b.len() && a.iter().zip(b).step_by(4).all(|(a, b)| apart(a, b) < 0.02)
            };
            if !blows.iter().any(same) {
                blows.push(n);
            }
        }
        // (what neither cuts nor shoots is a feint, and there is nothing here for it to fool)
        blows.retain(|n| !clips.all[n].strikes.is_empty() || clips.all[n].shot.is_some());
        let mut follows: BTreeMap<u16, Vec<(usize, u16)>> = BTreeMap::new();
        for &a in &blows {
            // (once the blade is through)
            let from = clips.all[&a].strikes.first().map_or(1, |s| s.to);
            let mut list: Vec<(f32, usize, u16)> = vec![];
            for &b in blows.iter().filter(|b| **b != a) {
                let far = |f: usize| apart(&marked[&a][f], &first(b));
                let best = (from..marked[&a].len()).min_by(|x, y| far(*x).total_cmp(&far(*y)));
                // (what begins from the guard anyway is no string)
                let fresh = idles.iter().any(|i| apart(&first(b), &first(*i)) < NEAR);
                list.extend(best.filter(|f| far(*f) < NEAR && !fresh).map(|f| (far(f), f, b)));
            }
            list.sort_by(|a, b| a.0.total_cmp(&b.0));
            follows.insert(a, list.into_iter().map(|(_, f, b)| (f, b)).collect());
        }
        // what is thrown goes on into a blow too
        for a in clips.of("SUNA").into_iter().chain(clips.of("SUBWEP")) {
            let far = |b: u16, f: usize| apart(&marked[&a][f], &first(b));
            let ends = (marked[&a].len() / 2..marked[&a].len()).flat_map(|f| blows.iter().map(move |b| (f, *b)));
            let best = ends.min_by(|x, y| far(x.1, x.0).total_cmp(&far(y.1, y.0))).filter(|x| far(x.1, x.0) < NEAR);
            follows.insert(a, best.into_iter().collect());
        }
        let kills = clips.of("KARAMI").as_chunks::<2>().0.iter().map(|p| (p[0], p[1])).collect();
        let home = clips.all.keys().filter_map(|n| {
            let end = &marked[n][marked[n].len() - 1];
            (0..idles.len()).find(|s| apart(end, &first(idles[*s])) < NEAR).map(|s| (*n, s))
        });
        let mut me = Self {
            home: home.collect(),
            stances,
            shifts,
            follows,
            low: Default::default(),
            running: Default::default(),
            ripostes: Default::default(),
            rising: BTreeMap::new(),
            kills,
            spare: vec![],
        };
        let near = |n: u16| nearest(&first(n));
        // where of these clips a blow begins
        let from = |n: u16, kinds: &[&str], much: f32| {
            let list = kinds.iter().flat_map(|k| clips.of(k).into_iter().chain(clips.common(k)));
            let best = list.map(|a| (marked[&a].iter().map(|p| apart(p, &first(n))).fold(f32::MAX, f32::min), a));
            best.filter(|b| b.0 < much).min_by(|a, b| a.0.total_cmp(&b.0)).map(|b| b.1)
        };
        let opens = |n: &u16| {
            let still = || clips.gun && from(*n, &["STEP"], 0.05).is_some();
            apart(&first(*n), &first(idles[near(*n)])) < NEAR || still()
        };
        let (mut open, rest): (Vec<u16>, Vec<u16>) = blows.iter().copied().partition(opens);
        open.sort_by_key(|n| clips.all[n].begins());
        for n in open {
            if !me.put(clips, near(n), n) {
                me.spare.push(n);
            }
        }
        let mut left = vec![];
        for n in rest {
            let side = usize::from(clips.all[&n].strikes.first().is_some_and(|s| s.side > 0.));
            let bent = clips.all[&n].frames[0][0].t.y < 0.65 * clips.bones.scale;
            let rises = from(n, &["OKIAGARI"], 0.16).filter(|a| bent && !me.rising.contains_key(a));
            let list = if from(n, &["RUN", "ARUN", "RUN_ST"], 0.08).is_some() {
                &mut me.running
            } else if let Some(a) = rises {
                me.rising.insert(a, n);
                continue;
            } else if bent {
                &mut me.low
            } else if from(n, &["HAJI", "HAJIKARE"], 0.07).is_some() {
                &mut me.ripostes
            } else {
                left.push(n);
                continue;
            };
            match [side, 1 - side].into_iter().find(|s| list[*s].len() < 3) {
                Some(s) => list[s].push(n),
                None => left.push(n),
            }
        }
        for list in [&mut me.low, &mut me.running, &mut me.ripostes] {
            // (both buttons do something)
            for s in 0..2 {
                if list[s].is_empty() {
                    list[s] = list[1 - s].clone();
                }
            }
        }
        // what no string leads to gets a command of its own
        for n in left {
            // (one that is in full swing at once is the end of a string, and nothing by itself)
            if clips.all[&n].begins() > 2 && !me.reached().contains(&n) && !me.put(clips, near(n), n) {
                me.spare.push(n);
            }
        }
        Ok(me)
    }

    /// Finds a button and a way for a blow.
    fn put(&mut self, clips: &Clips, stance: usize, n: u16) -> bool {
        let c = &clips.all[&n];
        let ahead = c.travel().z;
        let shot = Strike { from: c.begins(), to: 0, height: 1.2, side: 0., speed: 0., aim: 0. };
        let s = c.strikes.first().copied().unwrap_or(shot);
        let ways: &[usize] = match () {
            _ if s.height < 0.55 => &[2, 3, 1],
            _ if ahead < -0.1 => &[4, 7, 1, 11],
            _ if ahead > 0.9 => &[6, 3, 10, 9, 12],
            _ if s.from > 11 => &[6, 4, 8, 9],
            _ => &[5, 6, 4, 8],
        };
        let side = usize::from(s.side > 0.);
        let order = ways.iter().copied().chain([5, 6, 4, 3, 2, 1, 8, 9, 7, 10, 11, 12, 13]);
        let order: Vec<usize> = order.collect();
        // (another stance has room when this one has not)
        let all = 0..self.stances.len();
        for stance in [stance].into_iter().chain(all) {
            for side in [side, 1 - side] {
                let blows = &mut self.stances[stance].blows[side];
                if let Some(way) = order.iter().find(|w| blows[**w].is_none()) {
                    blows[*way] = Some(n);
                    return true;
                }
            }
        }
        false
    }
    /// Every blow somebody can come to.
    pub fn reached(&self) -> BTreeSet<u16> {
        let mut all: BTreeSet<u16> =
            self.stances.iter().flat_map(|s| s.blows.iter().flatten().flatten().copied()).collect();
        let lists = [&self.low, &self.running, &self.ripostes].into_iter().flatten().flatten();
        all.extend(lists.chain(self.rising.values()).copied());
        let mut new: Vec<u16> = all.iter().copied().collect();
        while let Some(n) = new.pop() {
            new.extend(self.follows.get(&n).into_iter().flatten().map(|f| f.1).filter(|b| all.insert(*b)));
        }
        all
    }
}
