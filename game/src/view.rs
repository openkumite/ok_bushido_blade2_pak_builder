//! The 3D picture: one arena, two fighters and their weapons are loaded at a time.
use crate::{
    fight::{Action, Fight, Phase, Player, Shown},
    model::{Model, Moment, Motions, Place, WEAPON},
    roster::{self, AIRS, ARENAS, Air, COMMON, DEATHS, SHIFT, WEAPONS, WIN, WOUND},
};
use anyhow::{Context, Result};
use glam::{Mat4, Vec2, Vec3};
use kumite_sdk::scene::{self, Light, Scene, Shadow};

/// The arena, then each player's fighter and weapon.
#[derive(Default)]
pub struct View {
    models: [Option<Model>; 5],
    /// Each player's weapon, then what all share.
    motions: [Option<Motions>; 3],
}

/// The clip that shows an action, whether it is one that all weapons share, and its speed.
fn clip(weapon: usize, s: Shown) -> (u8, bool, f32) {
    let stance = &WEAPONS[weapon].stances[s.stance];
    match s.action {
        Action::Idle => (stance.idle, false, 1.),
        Action::Walk(way) => (stance.walk + way as u8, false, 1.),
        Action::Step(way) => (stance.step + way as u8, false, 1.),
        Action::Shift => (SHIFT[s.stance], false, 1.),
        Action::Strike(n) => (stance.strikes[n].clip, false, 1.),
        Action::Parry => (stance.parry, false, 1.),
        // Slower, so that the opening shows.
        Action::Repelled => (stance.repelled, false, 0.75),
        Action::Wounded => (WOUND, true, 1.),
        Action::Dead(n) => (DEATHS[n].0, true, 1.),
        Action::Win => (WIN, true, 1.),
    }
}

impl View {
    /// Loads what is not there yet.
    fn load(&mut self, slot: usize, file: &str, place: Option<Place>) -> Result<()> {
        let entry = &mut self.models[slot];
        if entry.as_ref().is_none_or(|m| m.file != file) {
            // The old meshes go first: the new ones have the same numbers.
            *entry = None;
            *entry = Some(Model::load(file, slot as u32, place)?);
        }
        Ok(())
    }
    fn arena(&mut self, arena: usize) -> Result<()> {
        self.load(0, &roster::place(arena), Some(Place { ground: ARENAS[arena].ground.into(), air: &AIRS[arena] }))
    }

    fn fighter(&mut self, side: usize, id: usize, p: &Player) -> Result<()> {
        let weapon = &WEAPONS[p.weapon];
        self.load(side * 2 + 1, &roster::model(id), None)?;
        self.load(side * 2 + 2, weapon.file, None)?;
        for (slot, set) in [(side, weapon.set), (2, COMMON)] {
            let file = roster::motions(set);
            if self.motions[slot].as_ref().is_none_or(|m| m.file != file) {
                self.motions[slot] = Some(Motions::load(&file)?);
            }
        }
        let moment = |s: Shown| -> Result<Moment> {
            let (clip, common, speed) = clip(p.weapon, s);
            let motions = self.motions[if common { 2 } else { side }].as_ref().context("no motions")?;
            let looped = matches!(s.action, Action::Idle | Action::Walk(_));
            Ok(Moment { motions, clip, seconds: f32::from(s.frame) / 60. * speed, looped })
        };
        let from = if p.frame < 7 { Some((moment(p.previous)?, f32::from(p.frame + 1) / 8.)) } else { None };
        // The converter's fighters look along +Z.
        let turn = Mat4::from_rotation_y(p.facing.x.atan2(p.facing.y));
        let place = Mat4::from_translation(Vec3::new(p.pos.x, 0., p.pos.y)) * turn;
        let model = |slot: usize| self.models[slot].as_ref().context("no model");
        let body = model(side * 2 + 1)?;
        let bones = body.bones(moment(p.shown())?, from)?;
        body.pose(place, &bones)?;
        model(side * 2 + 2)?.pose(place, &bones[WEAPON..])
    }

    fn show(&self, arena: usize, eye: Vec3, aim: Vec3, around: Option<[Vec2; 2]>, tick: u32) -> Scene {
        let mut s = Scene::new(eye.into(), aim.into(), 0.64);
        let air = &AIRS[arena];
        let [_, r, g, b] = air.sky.to_be_bytes();
        s.background = Some([r, g, b]);
        s.tick = tick;
        let [lamp, ambient] = air.fighters.map(Air::color);
        let toward = air.toward();
        s.ambient = ambient;
        s.lights[0] = Light { toward, color: lamp };
        s.shadow = around.map(|at| Shadow { toward, floor: 0., alpha: 0.55, around: at.map(|p| [p.x, 0., p.y]) });
        for m in self.models.iter().take(if around.is_some() { 5 } else { 1 }).flatten() {
            s.meshes.extend(m.meshes());
        }
        s
    }

    /// `front`: both fighters turn to the camera, for the selection.
    pub fn fight(&mut self, f: &Fight, arena: usize, ids: [usize; 2], aspect: f32, front: bool) -> Result<()> {
        self.arena(arena)?;
        let right = f.right();
        let mut players = f.players;
        if front {
            for p in &mut players {
                p.facing = right.perp();
                // The first stance hides the face behind the arms.
                p.stance = 1;
            }
        }
        for (i, p) in players.iter().enumerate() {
            self.fighter(i, ids[i], p)?;
        }
        let at = players.map(|p| p.pos);
        let mid = (at[0] + at[1]) * 0.5;
        let gap = at[0].distance(at[1]);
        let intro = match f.phase {
            Phase::Ready(n) if !front => (f32::from(n) / 90.).powi(2),
            _ => 0.,
        };
        let distance = ((gap + 2.2) / (aspect * 0.66)).max(4.2) + intro;
        let to_eye = Vec2::from_angle(intro * 0.6).rotate(right.perp());
        let eye = mid + to_eye * distance;
        let mut scene =
            self.show(arena, Vec3::new(eye.x, 1.45 + intro, eye.y), Vec3::new(mid.x, 1.12, mid.y), Some(at), f.ticks);
        // Not the walls between the camera and the fighters. The floor in the picture begins farther than 3 m.
        scene.clip[0] = (distance - 1.3).min(3.);
        if let Some((p, parried, age)) = f.spark {
            let light = Vec3::from(if parried { [1., 0.9, 0.6] } else { [1., 0.15, 0.1] });
            let fade = (1. - f32::from(age) / 10.).max(0.);
            scene.flash = Some(((light * fade * fade * 2.).into(), [p.x, 1.2, p.y]));
            scene.flash_radius = 1.2;
        }
        scene::show(Some(scene));
        Ok(())
    }

    /// The arena alone, from a camera that goes round it.
    pub fn tour(&mut self, arena: usize, tick: u32) -> Result<()> {
        self.arena(arena)?;
        // From inside, as some arenas have walls all around.
        let way = Vec2::from_angle(tick as f32 * 0.004 + 1.) * ARENAS[arena].radius * 0.9;
        let scene = self.show(arena, Vec3::new(way.x, 2., way.y), Vec3::new(-way.x, 0.9, -way.y), None, tick);
        scene::show(Some(scene));
        Ok(())
    }
}
