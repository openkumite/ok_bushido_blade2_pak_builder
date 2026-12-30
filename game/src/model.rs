//! The converter's GLBs in OpenKumite's scene. A fighter and a weapon are posed by a motion set's skeleton; an arena
//! stands still.
use crate::roster::Air;
use anyhow::{Context, Result, bail, ensure};
use glam::{Mat4, Quat, Vec3};
use gltf::{animation::util::ReadOutputs, scene::Node};
use kumite_sdk::scene::{self, Filter, Surface, Vertex};
use std::collections::BTreeMap;

/// What an arena stands in: the ground's middle, which becomes the origin, and its light.
#[derive(Clone, Copy)]
pub struct Place<'a> {
    pub ground: Vec3,
    pub air: &'a Air,
    /// Whether the scene's own light has the hue of the fighters'.
    pub hued: bool,
}

impl Place<'_> {
    /// The arena stands still, so its light is part of its colors, as the console adds it at each corner.
    fn light(&self, normal: Vec3, lit: bool, see_through: bool) -> [f32; 4] {
        if !lit {
            return [1.; 4];
        }
        let [lamp, ambient] = self.air.arena.map(|c| Vec3::from(Air::color(c)));
        let mut light = (ambient + lamp * normal.dot(self.air.toward().into()).max(0.)).min(Vec3::splat(255. / 128.));
        if self.hued && !see_through {
            // The engine gives scenery the hue of the fighters' ambient light, but the disc's arenas have their own.
            let around = Vec3::from(Air::color(self.air.fighters[1]));
            light /= (1. + (around - around.max_element()) * 1.32).max(Vec3::splat(0.1));
        }
        light.extend(1.).into()
    }
}

/// The skeleton's nodes come first in both files, in the same order.
pub const BONES: usize = 21;
const THIGH: usize = 14;
pub const WEAPON: usize = 19;

#[derive(Clone, Copy)]
pub struct Local {
    pub t: Vec3,
    pub r: Quat,
}

enum Keys {
    Translation(Vec<Vec3>),
    Rotation(Vec<Quat>),
}

struct Channel {
    node: usize,
    times: Vec<f32>,
    keys: Keys,
}

impl Channel {
    fn sample(&self, time: f32, local: &mut [Local]) {
        let Self { node, times, keys } = self;
        let j = times.partition_point(|t| *t <= time).min(times.len() - 1);
        let i = j.saturating_sub(1);
        let f = if i == j { 0. } else { ((time - times[i]) / (times[j] - times[i])).clamp(0., 1.) };
        match keys {
            Keys::Translation(t) => local[*node].t = t[i].lerp(t[j], f),
            Keys::Rotation(q) => local[*node].r = q[i].lerp(q[j], f),
        }
    }
}

struct Clip {
    /// What the disc calls it, such as "KAMAE".
    kind: String,
    seconds: f32,
    channels: Vec<Channel>,
}

impl Clip {
    fn read(a: gltf::Animation, blob: &[u8]) -> Result<Self> {
        let kind = a.name().unwrap_or_default().splitn(3, '_').nth(2).unwrap_or_default().to_owned();
        let mut clip = Self { kind, seconds: 0., channels: vec![] };
        for c in a.channels() {
            let read = c.reader(|_| Some(blob));
            let times: Vec<f32> = read.read_inputs().context("missing times")?.collect();
            clip.seconds = clip.seconds.max(*times.last().context("empty channel")?);
            let keys = match read.read_outputs().context("missing keys")? {
                ReadOutputs::Translations(v) => Keys::Translation(v.map(Vec3::from).collect()),
                ReadOutputs::Rotations(v) => {
                    Keys::Rotation(v.into_f32().map(|r| Quat::from_array(r).normalize()).collect())
                }
                _ => bail!("unsupported channel"),
            };
            let n = match &keys {
                Keys::Translation(v) => v.len(),
                Keys::Rotation(v) => v.len(),
            };
            let node = c.target().node().index();
            ensure!(n == times.len() && node < BONES, "bad channel");
            clip.channels.push(Channel { node, times, keys });
        }
        Ok(clip)
    }
}

/// A motion set: the clips of a weapon, or those that all fighters share.
pub struct Motions {
    pub file: String,
    thigh: f32,
    clips: BTreeMap<u8, Clip>,
}

/// A clip at a time.
#[derive(Clone, Copy)]
pub struct Moment<'a> {
    pub motions: &'a Motions,
    pub clip: u8,
    pub seconds: f32,
    /// It starts again at its end.
    pub looped: bool,
}

impl Motions {
    pub fn load(file: &str) -> Result<Self> {
        Self::parse(file, &crate::read(file)?)
    }
    pub fn parse(file: &str, bytes: &[u8]) -> Result<Self> {
        let glb = gltf::Gltf::from_slice(bytes)?;
        let blob = glb.blob.as_deref().context("missing GLB buffer")?;
        let mut clips = BTreeMap::new();
        for a in glb.animations() {
            // "U123_028_KAMAE"
            let number = a.name().and_then(|n| n.split('_').nth(1)?.parse().ok()).context("a clip without number")?;
            clips.insert(number, Clip::read(a, blob).with_context(|| file.to_owned())?);
        }
        let thigh = glb.nodes().nth(THIGH).context("no thigh")?.transform().decomposed().0;
        Ok(Self { file: file.to_owned(), thigh: Vec3::from(thigh).length(), clips })
    }
    /// Each clip's number, what it is and its frames, 30 a second, each with every bone in its parent's space.
    pub fn frames(&self) -> impl Iterator<Item = (u8, &str, Vec<[Local; BONES]>)> + '_ {
        self.clips.iter().map(|(n, clip)| {
            let frame = |f: i32| {
                let mut pose = [Local { t: Vec3::ZERO, r: Quat::IDENTITY }; BONES];
                clip.channels.iter().for_each(|c| c.sample(f as f32 / 30., &mut pose));
                pose.iter_mut().for_each(|l| l.r = l.r.normalize());
                pose
            };
            (*n, &*clip.kind, (0..=(clip.seconds * 30.).round() as i32).map(frame).collect())
        })
    }
}

/// All of a model that has one picture.
pub struct Piece {
    pub picture: usize,
    pub points: Vec<Vertex>,
    pub indices: Vec<u32>,
    /// Two joints and the first one's weight. None: the whole piece follows the first matrix.
    pub joints: Vec<([usize; 2], f32)>,
    pub see_through: bool,
}
/// What is in a file.
pub struct Shape {
    pub pictures: Vec<image::RgbaImage>,
    /// What is seen through goes last.
    pub pieces: Vec<Piece>,
    pub rest: Vec<Local>,
    /// Every node after its parent.
    pub order: Vec<(usize, Option<usize>)>,
    pub skin: Vec<(usize, Mat4)>,
}
impl Shape {
    pub fn tips(&self) -> Tips {
        Tips::new(&self.pieces, &self.skin)
    }
}

/// Points of the feet, the hands and the head, each in its bone's space: the motions push some of them through the floor.
/// (What hangs from the rest of the body may.)
pub struct Tips(Vec<(usize, Vec3)>);

impl Tips {
    const BONES: [usize; 5] = [3, 7, 11, 15, 18];

    fn new(pieces: &[Piece], skin: &[(usize, Mat4)]) -> Self {
        let mut all = vec![];
        for (joint, (bone, bind)) in skin.iter().enumerate().filter(|s| Self::BONES.contains(&s.1.0)) {
            let own = |(v, (j, w)): (&Vertex, &([usize; 2], f32))| {
                (j[0] == joint && *w > 0.99).then(|| bind.transform_point3(v.pos.into()))
            };
            let points: Vec<Vec3> =
                pieces.iter().flat_map(|p| p.points.iter().zip(&p.joints)).filter_map(own).collect();
            // (the outermost ones do for all)
            for way in (0..27).filter(|n| *n != 13) {
                let way = Vec3::from([1, 3, 9].map(|k| (way / k % 3 - 1) as f32));
                let far = points.iter().max_by(|a, b| a.dot(way).total_cmp(&b.dot(way)));
                all.extend(far.map(|p| (*bone, *p)));
            }
        }
        Self(all)
    }
    /// How far under the floor the lowest one is.
    pub fn under(&self, place: impl Fn(usize) -> Mat4) -> f32 {
        self.0.iter().map(|(bone, p)| -place(*bone).transform_point3(*p).y).fold(0., f32::max)
    }
}
struct Part {
    mesh: u32,
    points: Vec<Vertex>,
    joints: Vec<([usize; 2], f32)>,
}

pub struct Model {
    pub file: String,
    rest: Vec<Local>,
    /// Every node after its parent.
    order: Vec<(usize, Option<usize>)>,
    skin: Vec<(usize, Mat4)>,
    tips: Tips,
    materials: Vec<u32>,
    parts: Vec<Part>,
}

impl Drop for Model {
    fn drop(&mut self) {
        for p in &self.parts {
            scene::mesh(p.mesh, 0, Surface::Scenery, false, &[], &[]);
        }
        for &id in &self.materials {
            scene::material(id, [0; 2], Filter::Sharp, &[]);
        }
    }
}

fn visit(node: &Node, parent: Option<usize>, out: &mut Vec<(usize, Option<usize>)>) {
    out.push((node.index(), parent));
    for child in node.children() {
        visit(&child, Some(node.index()), out);
    }
}

impl Shape {
    /// `arena`: it stands there. None: a fighter or a weapon, to be posed.
    pub fn read(bytes: &[u8], arena: Option<Place>) -> Result<Self> {
        let glb = gltf::Gltf::from_slice(bytes)?;
        let blob = glb.blob.as_deref().context("missing GLB buffer")?;
        let buffer = |b: gltf::Buffer| (b.index() == 0).then_some(blob);
        let mut model = Self { pictures: vec![], pieces: vec![], rest: vec![], order: vec![], skin: vec![] };
        for im in glb.images() {
            let gltf::image::Source::View { view, .. } = im.source() else { bail!("external image") };
            let png = blob.get(view.offset()..).and_then(|b| b.get(..view.length())).context("texture range")?;
            model.pictures.push(crate::png(png)?);
        }
        if let Some(skin) = glb.skins().next() {
            let binds = skin.reader(buffer).read_inverse_bind_matrices().context("missing bind matrices")?;
            model.skin = skin.joints().zip(binds).map(|(n, m)| (n.index(), Mat4::from_cols_array_2d(&m))).collect();
        }
        for node in glb.nodes() {
            let (t, r, _) = node.transform().decomposed();
            model.rest.push(Local { t: t.into(), r: Quat::from_array(r) });
        }
        for node in glb.scenes().next().context("no scene")?.nodes() {
            visit(&node, None, &mut model.order);
        }
        let start = Mat4::from_translation(arena.map_or(Vec3::ZERO, |a| -a.ground));
        let mut world = vec![start; model.rest.len()];
        for &(i, parent) in &model.order {
            let n = model.rest[i];
            world[i] = parent.map_or(start, |p| world[p]) * Mat4::from_rotation_translation(n.r, n.t);
        }
        // An arena is hundreds of small meshes: all that share a texture become one.
        type Joined = (Vec<Vertex>, Vec<u32>, Vec<([usize; 2], f32)>);
        let mut shapes: BTreeMap<usize, Joined> = BTreeMap::new();
        for &(i, _) in &model.order {
            let node = glb.nodes().nth(i).context("node")?;
            let Some(mesh) = node.mesh() else { continue };
            // A skin's node does not move it.
            let place = if arena.is_some() { world[i] } else { Mat4::IDENTITY };
            for prim in mesh.primitives() {
                let read = prim.reader(buffer);
                let (points, indices, joints) =
                    shapes.entry(prim.material().index().context("no material")?).or_default();
                let first = points.len();
                let positions = read.read_positions().context("no positions")?;
                let normals = read.read_normals().context("no normals")?;
                let uv = read.read_tex_coords(0).context("no texture places")?.into_f32();
                let see_through = prim.material().alpha_mode() == gltf::material::AlphaMode::Blend;
                let lit = !prim.material().unlit();
                let material = if see_through {
                    [1.; 4] // one still picture
                } else {
                    [0., 1., 0., if arena.is_some() { 0. } else { 1. }]
                };
                points.extend(positions.zip(normals).zip(uv).map(|((pos, normal), uv)| {
                    let normal = place.transform_vector3(normal.into());
                    Vertex {
                        pos: place.transform_point3(pos.into()).into(),
                        uv,
                        color: arena.map_or([1.; 4], |a| a.light(normal.normalize_or_zero(), lit, see_through)),
                        normal: normal.extend(0.).into(),
                        material,
                    }
                }));
                let count = (points.len() - first) as u32;
                let new: Vec<u32> = read.read_indices().context("no indices")?.into_u32().collect();
                ensure!(new.iter().all(|&i| i < count), "index range");
                indices.extend(new.iter().map(|i| i + first as u32));
                if !model.skin.is_empty() {
                    let ids = read.read_joints(0).context("no joints")?.into_u16();
                    let weights = read.read_weights(0).context("no weights")?.into_f32();
                    joints.extend(ids.zip(weights).map(|(j, w)| ([j[0], j[1]].map(usize::from), w[0])));
                    let known = joints.iter().all(|(j, _)| j.iter().all(|&j| j < model.skin.len()));
                    ensure!(joints.len() == points.len() && known, "bad skin");
                }
            }
        }
        for (m, (points, indices, joints)) in shapes {
            let info = glb.materials().nth(m).context("material")?;
            let see_through = info.alpha_mode() == gltf::material::AlphaMode::Blend;
            let texture = info.pbr_metallic_roughness().base_color_texture().context("no texture")?;
            let picture = texture.texture().source().index();
            model.pieces.push(Piece { picture, points, indices, joints, see_through });
        }
        model.pieces.sort_by_key(|p| p.see_through);
        ensure!(!model.pieces.is_empty(), "empty model");
        ensure!(model.skin.is_empty() || model.skin.len() == BONES && model.rest.len() > BONES, "another skeleton");
        Ok(model)
    }
}

impl Model {
    /// `place`: an arena. None: a fighter or a weapon, to be posed.
    pub fn load(file: &str, slot: u32, place: Option<Place>) -> Result<Self> {
        Self::parse(&crate::read(file)?, file, slot, place).with_context(|| file.to_owned())
    }

    fn parse(bytes: &[u8], file: &str, slot: u32, arena: Option<Place>) -> Result<Self> {
        let shape = Shape::read(bytes, arena)?;
        let tips = shape.tips();
        let Shape { pictures, pieces, rest, order, skin } = shape;
        let mut model = Self { file: file.to_owned(), rest, order, skin, tips, materials: vec![], parts: vec![] };
        // Each model has a range of 128 meshes and materials.
        let base = slot * 128;
        ensure!(pictures.len() <= 128 && pieces.len() <= 128, "too many textures");
        for (n, png) in pictures.iter().enumerate() {
            let id = base + n as u32;
            ensure!(scene::material(id, [png.width(), png.height()], Filter::Sharp, png), "texture rejected");
            model.materials.push(id);
        }
        for (n, p) in pieces.into_iter().enumerate() {
            let surface = match arena {
                None => Surface::Actor,
                Some(_) if p.see_through => Surface::Translucent,
                Some(_) => Surface::Scenery,
            };
            let (id, material) = (base + n as u32, base + p.picture as u32);
            ensure!(scene::mesh(id, material, surface, arena.is_none(), &p.points, &p.indices), "mesh rejected");
            model.parts.push(Part { mesh: id, points: p.points, joints: p.joints });
        }
        Ok(model)
    }

    pub fn meshes(&self) -> impl Iterator<Item = u32> + '_ {
        self.parts.iter().map(|p| p.mesh)
    }

    /// Every bone's place in a clip, from another one's pose by `mix`. The body stays above the origin: the simulation
    /// moves the fighter, so the clip must not.
    pub fn bones(&self, now: Moment, from: Option<(Moment, f32)>) -> Result<Vec<Mat4>> {
        let sample = |m: Moment| -> Result<Vec<Local>> {
            let mut local = self.rest.clone();
            let clip =
                m.motions.clips.get(&m.clip).with_context(|| format!("no clip {} in {}", m.clip, m.motions.file))?;
            let length = clip.seconds.max(1. / 30.);
            let time = if m.looped { m.seconds % length } else { m.seconds.min(length) };
            clip.channels.iter().for_each(|c| c.sample(time, &mut local));
            // The sets are made for a fighter of scale 1, and others are smaller or larger.
            let scale = self.rest[THIGH].t.length() / m.motions.thigh;
            for i in [0, WEAPON, WEAPON + 1] {
                local[i].t *= scale;
            }
            (local[0].t.x, local[0].t.z) = (0., 0.);
            Ok(local)
        };
        let mut local = sample(now)?;
        if let Some((old, mix)) = from {
            // In local space, so that the limbs keep their length.
            for (a, b) in local.iter_mut().zip(sample(old)?) {
                a.r = b.r.slerp(a.r, mix);
                a.t = b.t.lerp(a.t, mix);
            }
        }
        let mut world = vec![Mat4::IDENTITY; local.len()];
        for &(i, parent) in &self.order {
            let n = local[i];
            world[i] = parent.map_or(Mat4::IDENTITY, |p| world[p]) * Mat4::from_rotation_translation(n.r, n.t);
        }
        world.truncate(BONES);
        let lift = Mat4::from_translation(Vec3::Y * self.tips.under(|bone| world[bone]));
        world.iter_mut().for_each(|m| *m = lift * *m);
        Ok(world)
    }

    /// A fighter on its bones, or a weapon on the first one. `blood`: the share of its corners that are red.
    pub fn pose(&self, place: Mat4, bones: &[Mat4], blood: f32) -> Result<()> {
        let matrices: Vec<Mat4> = if self.skin.is_empty() {
            bones.iter().take(1).map(|b| place * *b).collect()
        } else {
            self.skin.iter().map(|(i, bind)| place * bones[*i] * *bind).collect()
        };
        for p in &self.parts {
            let moved: Vec<Vertex> = p
                .points
                .iter()
                .enumerate()
                .map(|(i, v)| {
                    let ([a, b], w) = p.joints.get(i).copied().unwrap_or(([0; 2], 1.));
                    let m = if w >= 1. { matrices[a] } else { matrices[a] * w + matrices[b] * (1. - w) };
                    let [x, y, z, _] = v.normal;
                    let normal = m.transform_vector3(Vec3::new(x, y, z)).normalize_or(Vec3::Y);
                    // Corners at one place are red together.
                    let spot = v.pos.iter().fold(7u32, |h, p| (h ^ (p * 200.) as i32 as u32).wrapping_mul(16_777_619));
                    let red = ((spot >> 12) % 100) as f32 >= 100. - blood * 100.;
                    let color = if red { [0.75, 0.05, 0.04, 1.] } else { v.color };
                    let pos = m.transform_point3(v.pos.into()).into();
                    Vertex { pos, normal: normal.extend(0.).into(), color, ..*v }
                })
                .collect();
            ensure!(scene::mesh_move(p.mesh, &moved), "cannot pose {}", self.file);
        }
        Ok(())
    }
}
