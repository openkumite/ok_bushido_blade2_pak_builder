//! The 3D picture: one arena, up to four fighters and their weapons are loaded at a time.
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
    models: [Option<Model>; 9],
    /// Of the weapons in use, and what all share.
    motions: Vec<Motions>,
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
        self.load(
            0,
            &roster::place(arena),
            Some(Place { ground: ARENAS[arena].ground.into(), air: &AIRS[arena], hued: true }),
        )
    }

    fn fighter(&mut self, side: usize, id: usize, p: &Player) -> Result<()> {
        let weapon = &WEAPONS[p.weapon];
        self.load(side * 2 + 1, &roster::model(id), None)?;
        self.load(side * 2 + 2, weapon.file, None)?;
        let files = [weapon.set, COMMON].map(roster::motions);
        for file in &files {
            if self.motions.iter().all(|m| m.file != *file) {
                self.motions.push(Motions::load(file)?);
            }
        }
        let moment = |s: Shown| -> Result<Moment> {
            let (clip, common, speed) = clip(p.weapon, s);
            let motions = self.motions.iter().find(|m| m.file == files[usize::from(common)]).context("no motions")?;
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
        body.pose(place, &bones, [0., 0.07, 0.13][usize::from(p.wounds.min(2))])?;
        model(side * 2 + 2)?.pose(place, &bones[WEAPON..], 0.)
    }

    fn show(&self, arena: usize, eye: Vec3, aim: Vec3, (fighters, around): (usize, [Vec2; 2]), tick: u32) -> Scene {
        let mut s = Scene::new(eye.into(), aim.into(), 0.64);
        let air = &AIRS[arena];
        let [_, r, g, b] = air.sky.to_be_bytes();
        s.background = Some([r, g, b]);
        s.tick = tick;
        let [lamp, ambient] = air.fighters.map(Air::color);
        let toward = air.toward();
        s.ambient = ambient;
        s.lights[0] = Light { toward, color: lamp };
        s.shadow = Some(Shadow { toward, floor: 0., alpha: 0.55, around: around.map(|p| [p.x, 0., p.y]) });
        for m in self.models.iter().take(1 + 2 * fighters).flatten() {
            s.meshes.extend(m.meshes());
        }
        s
    }

    /// The scene shown, for what is written over it.
    pub fn fight(&mut self, f: &Fight, arena: usize, ids: &[usize], aspect: f32) -> Result<Scene> {
        self.arena(arena)?;
        // A motion set that nobody uses any more.
        let used = |m: &Motions| {
            let sets = f.players.iter().map(|p| WEAPONS[p.weapon].set).chain([COMMON]);
            sets.map(roster::motions).any(|file| file == m.file)
        };
        self.motions.retain(used);
        for (i, p) in f.players.iter().enumerate() {
            self.fighter(i, ids[i], p)?;
        }
        let right = f.right();
        let near = right.perp();
        let ends = |way: Vec2| {
            let along = f.players.iter().map(|p| p.pos.dot(way));
            [along.clone().fold(f32::MAX, f32::min), along.fold(f32::MIN, f32::max)]
        };
        let ([left, far_right], [back, front]) = (ends(right), ends(near));
        let mid = right * (left + far_right) * 0.5 + near * (back + front) * 0.5;
        let (wide, deep) = (far_right - left, (front - back) * 0.5);
        let intro = match f.phase {
            Phase::Ready(n) => (f32::from(n) / 90.).powi(2),
            _ => 0.,
        };
        // From farther off a wall would soon be in the way: the picture is wider instead.
        let wish = ((wide + 2.2) / (aspect * 0.66)).max(4.2);
        let far = wish.min(5.5);
        let distance = far + deep + intro;
        let to_eye = Vec2::from_angle(intro * 0.6).rotate(near);
        let eye = mid + to_eye * distance;
        // From higher up when some stand behind others.
        let high = 1.45 + intro + deep * 0.7;
        let corner = right * wide * 0.5 + near * deep;
        let around = (f.players.len(), [mid - corner, mid + corner]);
        let mut scene = self.show(arena, Vec3::new(eye.x, high, eye.y), Vec3::new(mid.x, 1.12, mid.y), around, f.ticks);
        scene.fov = 2. * ((scene.fov * 0.5).tan() * wish / far).atan();
        // Not the walls between the camera and the fighters. The floor stays: this is where the picture's lower
        // edge meets it, and a little less.
        let half = scene.fov * 0.5;
        let floor = high * half.cos() / (((high - 1.12) / distance).atan() + half).sin();
        scene.clip[0] = (distance - deep - 1.3).min(floor * 0.85);
        if let Some((p, parried, age)) = f.spark {
            let light = Vec3::from(if parried { [1., 0.9, 0.6] } else { [1., 0.15, 0.1] });
            let fade = (1. - f32::from(age) / 10.).max(0.);
            scene.flash = Some(((light * fade * fade * 2.).into(), [p.x, 1.2, p.y]));
            scene.flash_radius = 1.2;
        }
        scene::show(Some(scene.clone()));
        Ok(scene)
    }
}

/// Where a place of the scene is in a window of this size.
pub fn project(scene: &Scene, place: Vec3, [w, h]: [f32; 2]) -> Option<Vec2> {
    let eye = Vec3::from(scene.eye);
    let ahead = (Vec3::from(scene.target) - eye).normalize_or(Vec3::Z);
    let right = ahead.cross(Vec3::Y).normalize_or(Vec3::X);
    let spot = place - eye;
    let depth = spot.dot(ahead);
    let k = 0.5 * h / (depth * (scene.fov * 0.5).tan());
    let up = right.cross(ahead);
    (depth > 0.1).then(|| Vec2::new(w, h) * 0.5 + Vec2::new(spot.dot(right), -spot.dot(up)) * k)
}
