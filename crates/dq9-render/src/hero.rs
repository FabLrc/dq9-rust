//! The protagonist's animated model: the worn parts of `chara_pc.gp2` assembled on the shared
//! 14-bone rig and played with the motions of `mp0200n`/`mp0200ne` (`docs/re/characters.md`
//! § "The hero"). The parts are merged into one scene model so the application moves a single
//! instance.
//!
//! Body and legs carry the rig: the joint animation poses each of them with the same tracks.
//! Faces, hair and headgear have one bone of their own and are hung on the body's `head` bone
//! (the matrix the body's render commands hold after `MulObject(head)`). Weapons and shields are
//! not drawn.

use std::collections::HashMap;
use std::sync::Arc;

use dq9_formats::Gpc2;
use dq9_formats::chr::Chr;
use dq9_formats::hero::{
    CharacterColours, ColourRule, HeroLook, ItemColours, ItemModels, Outfit, Skin,
};
use glam::{Mat4, Vec3};
use nds_rom::g3d::{Fx12, G3dFile, Mat4 as DsMat, Model, Palette, RenderOp, Tex0};
use nds_rom::{Error, Result};

use crate::SceneVertex;
use crate::animation::Clip;
use crate::pose::VertexPose;
use crate::scene::{Builder, Scene, SceneDraw, SceneInstance, SceneModel, TextureSources};

/// Scale of character models (`NpcTable_Build`, `0x0203d038`): `0x10a / 4096`.
const MODEL_SCALE: i32 = 0x10a;

/// Below this speed (units per second) the hero stands.
const STAND_SPEED: f32 = 0.05;

/// The motion the hero plays.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Gait {
    Stand,
    Walk,
    Run,
}

impl Gait {
    /// Motion of a hero measured moving at `speed` world units per second over a game update.
    ///
    /// The game picks `stand` for state 0 and `run` for state 1, whatever the speed
    /// (`Character_UpdateAnimation` `0x02033de4` → `func_02033ba0`, `walk` being scripts'
    /// only), so any movement runs. No speed threshold may separate walking from running:
    /// the displacement measured here is horizontal and a staircase shortens it by the cosine
    /// of its slope (4.68 units/s on the 36° ramp of `X01M05` at the top speed of 5.76), which
    /// is why a threshold under the top speed played `walk` on stairs (`docs/re/movement.md`
    /// § "Stairs and the run cycle").
    pub fn from_speed(speed: f32) -> Self {
        if speed < STAND_SPEED {
            Self::Stand
        } else {
            Self::Run
        }
    }

    fn index(self) -> usize {
        self as usize
    }
}

/// One part of the model: its file, its pose program and its vertices in the merged model.
struct Part {
    bytes: Arc<[u8]>,
    pose: VertexPose,
    /// Vertices of this part alone, posed in rig space.
    vertices: Vec<SceneVertex>,
    /// First vertex in the merged model.
    base: usize,
    kind: Kind,
}

enum Kind {
    /// On the rig: posed by the joint animation.
    Rig,
    /// Hung on the head bone: posed once at rest, then moved with the head.
    Head(Vec<SceneVertex>),
}

/// The assembled, animated protagonist.
#[derive(Debug)]
pub(crate) struct HeroRig {
    /// Merged model and instance in the scene.
    pub(crate) model: usize,
    pub(crate) instance: usize,
    parts: Vec<Part>,
    /// `Stand`, `Walk`, `Run` joint animations.
    clips: [Clip; 3],
    /// A scripted motion that replaces the gait's until the next [`HeroRig::set_gait`].
    custom: Option<Clip>,
    /// Joint motions of the packages an event added: name, file, speed.
    packages: Vec<(String, Vec<u8>, i32)>,
    /// The motion last started, for the tests and the reports.
    playing: Option<String>,
    gait: Gait,
    scale: [f32; 3],
    pub(crate) dirty: bool,
}

impl std::fmt::Debug for Part {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Part")
            .field("base", &self.base)
            .field("vertices", &self.vertices.len())
            .finish()
    }
}

/// World matrix of every object the render commands multiply by, with the objects' local
/// matrices `objects` (the matrix after `MulObject`, before any `ScaleUp`).
pub(crate) fn object_worlds(model: &Model, objects: &[DsMat]) -> Result<Vec<Option<DsMat>>> {
    let mut out = vec![None; objects.len()];
    let mut stack = [DsMat::IDENTITY; 32];
    let mut cur = DsMat::IDENTITY;
    let slot = |s: u8| {
        let s = usize::from(s);
        if s < 32 {
            Ok(s)
        } else {
            Err(Error::Malformed("hero matrix stack"))
        }
    };
    for op in &model.render_ops {
        match op {
            RenderOp::LoadMatrix { stack_pos } => cur = stack[slot(*stack_pos)?],
            RenderOp::StoreMatrix { stack_pos } => stack[slot(*stack_pos)?] = cur,
            RenderOp::MulObject { object_idx } => {
                let i = usize::from(*object_idx);
                let m = objects
                    .get(i)
                    .ok_or(Error::Malformed("hero object index"))?;
                cur = cur.mul(m);
                out[i] = Some(cur);
            }
            RenderOp::Skin { terms } => {
                let mut m = DsMat::ZERO;
                for t in terms {
                    let inv = model
                        .inv_binds
                        .get(usize::from(t.inv_bind_idx))
                        .ok_or(Error::Malformed("hero inverse bind"))?;
                    let term = stack[slot(t.stack_pos)?].mul(&DsMat::from_mat43(inv));
                    m.add_scaled(&term, f32::from(t.weight) / 256.0);
                }
                cur = m;
            }
            RenderOp::ScaleUp => cur = cur.mul(&DsMat::scale([model.up_scale.to_f32(); 3])),
            RenderOp::ScaleDown => cur = cur.mul(&DsMat::scale([model.down_scale.to_f32(); 3])),
            RenderOp::BindMaterial { .. } | RenderOp::Draw { .. } => {}
        }
    }
    Ok(out)
}

fn to_glam(m: &DsMat) -> Mat4 {
    Mat4::from_cols_array_2d(&m.0)
}

/// A part's file, from `chara_pc.gp2`.
fn member(pack: &Gpc2<'_>, name: &str) -> Result<Vec<u8>> {
    let entry = pack
        .find(name)
        .ok_or(Error::Malformed("hero part missing"))?;
    Ok(pack.member(entry)?.into_owned())
}

/// The first joint-animation file of motion `name` of a motion pack (`mpNNNN?.chr`), with the
/// motion's speed and a loop on `[0, frames − 1)` (`AdvanceAnimations_v1`).
fn motion(packs: &Gpc2<'_>, pack: &str, name: &str) -> Result<Clip> {
    let bytes = member(packs, &format!("{pack}.chr"))?;
    let chr = Chr::parse(&bytes)?;
    let found = chr
        .motions()
        .into_iter()
        .find(|m| m.motion.name == name.as_bytes())
        .ok_or(Error::Malformed("hero motion missing"))?;
    let (_, id) = found
        .files
        .iter()
        .find(|(kind, _)| *kind == dq9_formats::chr::AnimKind::Joint)
        .ok_or(Error::Malformed("hero motion without joint animation"))?;
    let mut clip = Clip::new(chr.narc.file(*id)?.to_vec(), found.motion.speed, None)?;
    clip.range = Some((0, (i32::from(clip.frames) - 1) << 12));
    Ok(clip)
}

/// A recolour `func_020730e0` applies to a part's palettes.
#[derive(Clone, Copy)]
struct Recolour<'a> {
    colours: &'a CharacterColours,
    rule: ColourRule,
    look: &'a HeroLook,
}

/// Builds one part's scene model; `overrides` are texture files looked up before the part's own
/// textures. `own` is the palette rule for the part's own TEX0, `shared` the one for the
/// override files (the arm palette of a body part).
fn build_part(
    scene: &mut Scene,
    name: &str,
    bytes: &[u8],
    overrides: &[Vec<u8>],
    own: Option<Recolour<'_>>,
    shared: Option<Recolour<'_>>,
) -> Result<SceneModel> {
    let file = G3dFile::parse(bytes)?;
    let model = file
        .models
        .first()
        .ok_or(Error::Malformed("hero part without model"))?;
    let mut tex = Vec::new();
    for o in overrides {
        tex.push(G3dFile::parse(o)?.tex);
    }
    tex.push(file.tex.clone());

    // The recolour is a palette write (`func_02099e18`, `func_02099d34`): the texels stay,
    // so it happens on the TEX0's palette block before its textures are decoded. The game
    // writes the block's first palette only (`recolour_block`); the other palettes of the
    // block keep what the cartridge painted. One edited copy per TEX0 that was written.
    let blocks: Vec<Option<Vec<u8>>> = tex
        .iter()
        .enumerate()
        .map(|(i, t)| {
            let recolour = if i < overrides.len() { shared } else { own }?;
            let first = t.as_ref()?.palettes.iter().find(|p| p.offset == 0)?;
            let mut block = first.data.to_vec();
            recolour
                .colours
                .recolour_block(recolour.rule, recolour.look, &mut block)
                .then_some(block)
        })
        .collect();
    let tex: Vec<Option<Tex0>> = tex
        .iter()
        .zip(&blocks)
        .map(|(t, block)| {
            let (Some(t), Some(block)) = (t, block) else {
                return t.clone();
            };
            Some(Tex0 {
                textures: t.textures.clone(),
                palettes: t
                    .palettes
                    .iter()
                    .map(|p| Palette {
                        name: p.name,
                        offset: p.offset,
                        data: block.get(p.offset as usize..).unwrap_or(p.data),
                    })
                    .collect(),
            })
        })
        .collect();

    let sources = TextureSources { tex };
    let mut b = Builder {
        sources: &sources,
        scene: std::mem::take(scene),
        texture_ids: HashMap::new(),
        lit: false,
    };
    let built = b.model("data/pack_lv5/chara_pc.gp2", name, model);
    *scene = b.scene;
    built
}

/// The colour kinds of the equipment tables the recolour reads (`ItemColours`): `itemdt_def`
/// and the five equipment categories with a stats table. A missing archive or member adds
/// nothing, which leaves the collection empty (the caller falls back to its old look).
fn item_colours<'a>(file: &impl Fn(&str) -> Option<&'a [u8]>) -> Result<ItemColours> {
    let mut kinds = ItemColours::default();
    for category in ["def", "b", "u", "l", "a", "h"] {
        let Some(bytes) = file(&format!("data/prm/itemdt_{category}.gp2")) else {
            continue;
        };
        let pack = Gpc2::parse(bytes)?;
        let name = if category == "def" {
            "itemdt_def.nat".to_owned()
        } else {
            format!("itemdt_{category}_en.nat")
        };
        if let Some(entry) = pack.find(&name) {
            kinds.add_member(&pack.member(entry)?)?;
        }
    }
    Ok(kinds)
}

/// One part to assemble: its model, the texture files that override its own, whether it
/// carries the rig, and the recolour `func_020730e0` applies to its own TEX0 and to the
/// overrides.
struct Job {
    name: String,
    overrides: Vec<Vec<u8>>,
    rig: bool,
    own: Option<ColourRule>,
    shared: Option<ColourRule>,
}

impl HeroRig {
    /// Builds the hero of `look` and adds it to `scene` at the origin.
    pub(crate) fn build<'a>(
        scene: &mut Scene,
        look: &HeroLook,
        file: impl Fn(&str) -> Option<&'a [u8]>,
    ) -> Result<Self> {
        let need = |path: &str| file(path).ok_or(Error::Malformed("hero resource missing"));
        let defs = Gpc2::parse(need("data/prm/itemdt_def.gp2")?)?;
        let def = defs
            .find("itemdt_def.nat")
            .ok_or(Error::Malformed("itemdt_def missing"))?;
        let def_bytes = defs.member(def)?;
        let models = ItemModels::parse(&def_bytes)?;
        let pc = Gpc2::parse(need("data/pack_lv5/chara_pc.gp2")?)?;
        // The armour table (`itemdt_b`) holds the model numbers the bare arms follow.
        let armour_pack = file("data/prm/itemdt_b.gp2").map(Gpc2::parse).transpose()?;
        let armour_bytes = armour_pack
            .as_ref()
            .and_then(|pack| pack.find("itemdt_b_en.nat").map(|e| pack.member(e)))
            .transpose()?;
        let armours = armour_bytes.as_deref().map(ItemModels::parse).transpose()?;
        let outfit =
            Outfit::resolve_with(look, &models, armours.as_ref(), |n| pc.find(n).is_some());
        let colours = CharacterColours::parse(need("data/chara/palette.bin")?)?;

        // Texture files that replace the rig parts' default arms and footwear.
        let tex = |name: &Option<String>| -> Result<Vec<Vec<u8>>> {
            name.as_ref()
                .map(|n| member(&pc, &format!("{n}.nsbtx")))
                .transpose()
                .map(|t| t.into_iter().collect())
        };
        // `func_020730e0` recolours the parts the field loader asks for (`ov_017::021b4020`:
        // 0, 1, 2, 4, 5, 6 and 7): 0 the body model, 1 the legs model, 2 the face, 4 the hair
        // colour texture, 5 the arms texture, 6 the footwear texture and 7 the headgear model;
        // only the hair model (3) is left as painted. A body part's ramp is the `kind` of the
        // item in its slot (`func_02083554` finds the record by item id, `func_020de2a4`
        // reads the nibble, `ItemColours`). Without the item tables the arm palette keeps
        // the four-shade ramp the batch `v3-hero-skin` applied.
        let kinds = item_colours(&file)?;
        let items = look.part_items();
        let ramp = |item: u16, hair: bool| -> Option<ColourRule> {
            let skin = if kinds.is_empty() {
                (item == items.arms).then_some(Skin::Four)
            } else {
                kinds.skin(item, look.sex)
            }?;
            Some(if hair {
                ColourRule::HairSkin(skin)
            } else {
                ColourRule::Skin(skin)
            })
        };
        let own_ramp = |item: u16| {
            if kinds.is_empty() {
                None
            } else {
                ramp(item, false)
            }
        };
        let mut jobs: Vec<Job> = Vec::new();
        jobs.push(Job {
            name: outfit.body.clone(),
            overrides: tex(&outfit.arms_texture)?,
            rig: true,
            own: own_ramp(items.body),
            shared: ramp(items.arms, false),
        });
        if let Some(legs) = &outfit.legs {
            jobs.push(Job {
                name: legs.clone(),
                overrides: tex(&outfit.feet_texture)?,
                rig: true,
                own: own_ramp(items.legs),
                shared: if kinds.is_empty() {
                    None
                } else {
                    ramp(items.feet, false)
                },
            });
        }
        if let Some(face) = &outfit.face {
            jobs.push(Job {
                name: face.clone(),
                overrides: Vec::new(),
                rig: false,
                own: Some(ColourRule::Face),
                shared: None,
            });
        }
        if let Some(hair) = &outfit.hair {
            jobs.push(Job {
                name: hair.model.clone(),
                overrides: vec![member(&pc, &format!("{}.nsbtx", hair.texture))?],
                rig: false,
                own: None,
                shared: if kinds.is_empty() {
                    None
                } else {
                    ramp(items.hair, true)
                },
            });
        }
        if let Some(head) = &outfit.headgear {
            jobs.push(Job {
                name: head.clone(),
                overrides: Vec::new(),
                rig: false,
                own: items.head.and_then(own_ramp),
                shared: None,
            });
        }

        let mut merged = SceneModel {
            archive: "data/pack_lv5/chara_pc.gp2".to_owned(),
            member: "hero".to_owned(),
            name: "hero".to_owned(),
            vertices: Vec::new(),
            indices: Vec::new(),
            materials: Vec::new(),
            draws: Vec::new(),
            bounds: None,
            lit: false,
            tinted: false,
        };
        let mut parts = Vec::new();
        for Job {
            name,
            overrides,
            rig,
            own,
            shared,
        } in jobs
        {
            let bytes: Arc<[u8]> = member(&pc, &format!("{name}.nsbmd"))?.into();
            let recolour = |rule: Option<ColourRule>| {
                rule.map(|rule| Recolour {
                    colours: &colours,
                    rule,
                    look,
                })
            };
            let built = build_part(
                scene,
                &format!("{name}.nsbmd"),
                &bytes,
                &overrides,
                recolour(own),
                recolour(shared),
            )?;
            let f = G3dFile::parse(&bytes)?;
            let m = &f.models[0];
            let pose = VertexPose::compile(m)?;
            let (base, index_base, material_base) = (
                merged.vertices.len(),
                merged.indices.len(),
                merged.materials.len(),
            );
            let to_u32 = |v: usize| u32::try_from(v).map_err(|_| Error::Malformed("hero index"));
            let vertex_base = to_u32(base)?;
            merged
                .indices
                .extend(built.indices.iter().map(|i| i + vertex_base));
            for d in &built.draws {
                merged.draws.push(SceneDraw {
                    material: d.material + material_base,
                    indices: to_u32(index_base)? + d.indices.start
                        ..to_u32(index_base)? + d.indices.end,
                    center: d.center,
                });
            }
            merged.materials.extend(built.materials);
            merged.vertices.extend_from_slice(&built.vertices);
            let mut part = Part {
                bytes: bytes.clone(),
                pose,
                vertices: built.vertices,
                base,
                kind: Kind::Rig,
            };
            if !rig {
                // One bone of its own: posed once at rest in its own space.
                let rest = m.rest_pose()?;
                part.pose
                    .apply(m, &rest, &mut part.vertices, (false, false))?;
                part.kind = Kind::Head(part.vertices.clone());
            }
            parts.push(part);
        }

        let packs = Gpc2::parse(need("data/pack_lv5/chara_pc.gp2")?)?;
        let clips = [
            motion(&packs, "mp0200n", "stand")?,
            motion(&packs, "mp0200ne", "walk")?,
            motion(&packs, "mp0200n", "run")?,
        ];
        let model = scene.models.len();
        scene.models.push(merged);
        let instance = scene.instances.len();
        scene.instances.push(SceneInstance {
            model,
            world: Mat4::IDENTITY,
            home: Mat4::IDENTITY,
            block: usize::MAX,
            instance: usize::MAX,
        });
        // Object3D scale (`+0x5c`): `0x10a × build / 4096`, truncated to fx16.
        let s = |factor: u16| ((MODEL_SCALE * i32::from(factor)) >> 12) as f32 / 4096.0;
        let (width, height) = (s(look.build.0), s(look.build.1));
        let mut rig = Self {
            model,
            instance,
            parts,
            clips,
            custom: None,
            packages: Vec::new(),
            playing: Some("stand".to_owned()),
            gait: Gait::Stand,
            scale: [width, height, width],
            dirty: true,
        };
        rig.evaluate(scene)?;
        Ok(rig)
    }

    /// Rebinds a rig built in a detached scene to the model and instance slots of the scene
    /// it now belongs to ([`HeroRig::build`] numbers them from zero there).
    pub(crate) fn rebind(&mut self, model: usize, instance: usize) {
        self.model = model;
        self.instance = instance;
        self.dirty = true;
    }

    /// World matrix of the model at `position`, turned by the game's object `angle` (0 faces
    /// +z, `(sin a, cos a)` is the direction).
    pub(crate) fn world(&self, position: Vec3, angle: f32) -> Mat4 {
        Mat4::from_translation(position)
            * Mat4::from_rotation_y(angle)
            * Mat4::from_scale(Vec3::from_array(self.scale))
    }

    /// Starts `gait` from its first frame; the same gait keeps playing. A scripted motion
    /// ([`HeroRig::play`]) ends.
    pub(crate) fn set_gait(&mut self, gait: Gait) {
        if self.custom.take().is_some() || gait != self.gait {
            self.gait = gait;
            self.clips[gait.index()].frame = 0;
        }
        self.playing = Some(
            match gait {
                Gait::Stand => "stand",
                Gait::Walk => "walk",
                Gait::Run => "run",
            }
            .to_owned(),
        );
    }

    pub(crate) fn gait(&self) -> Gait {
        self.gait
    }

    /// Adds the joint motions of a character archive (`event_lv5/evNNNNNp000.chr`, natives
    /// 229 and 567) that [`HeroRig::play`] can start.
    pub(crate) fn add_package(&mut self, chr: &[u8]) -> Result<()> {
        let chr = Chr::parse(chr)?;
        for found in chr.motions() {
            if let Some((_, id)) = found
                .files
                .iter()
                .find(|(kind, _)| *kind == dq9_formats::chr::AnimKind::Joint)
            {
                self.packages.push((
                    found.motion.name_str(),
                    chr.narc.file(*id)?.to_vec(),
                    found.motion.speed,
                ));
            }
        }
        Ok(())
    }

    /// Plays a motion by name, from its first frame: those of the added packages (the last
    /// one wins), then `stand`, `walk` and `run`. Returns whether it exists.
    pub(crate) fn play(&mut self, name: &str, once: bool) -> bool {
        let clip = if let Some((_, bytes, speed)) =
            self.packages.iter().rev().find(|(n, _, _)| n == name)
        {
            Clip::new(bytes.clone(), *speed, None).ok().map(|mut clip| {
                clip.range = Some((0, (i32::from(clip.frames) - 1) << 12));
                clip
            })
        } else {
            let gait = match name {
                "stand" => Some(Gait::Stand),
                "walk" => Some(Gait::Walk),
                "run" => Some(Gait::Run),
                _ => None,
            };
            gait.and_then(|g| {
                let base = &self.clips[g.index()];
                Clip::new(base.bytes.clone(), base.speed, base.range).ok()
            })
        };
        let Some(mut clip) = clip else { return false };
        clip.once = once;
        self.custom = Some(clip);
        self.playing = Some(name.to_owned());
        true
    }

    /// The motion playing and its frame, for the tests and the reports.
    pub(crate) fn animation(&self) -> Option<(&str, i32)> {
        let clip = self
            .custom
            .as_ref()
            .unwrap_or(&self.clips[self.gait.index()]);
        Some((self.playing.as_deref()?, clip.frame))
    }

    /// Times the scripted motion reached its end since it started (0 without one).
    pub(crate) fn wraps(&self) -> u32 {
        self.custom.as_ref().map_or(0, |c| c.wraps)
    }

    /// The scale of the model.
    pub(crate) fn scale(&self) -> Vec3 {
        Vec3::from_array(self.scale)
    }

    /// World matrix of the body bone `bone` in rig space, in the pose of the current frame
    /// (the matrix the render commands hold after `MulObject`), or of the frame the next
    /// step leaves (`next`); `None` when no part of the rig has such a bone.
    pub(crate) fn bone(&self, bone: &str, next: bool) -> Result<Option<Mat4>> {
        let clip = self
            .custom
            .as_ref()
            .unwrap_or(&self.clips[self.gait.index()]);
        let frame = if next { clip.stepped().0 } else { clip.frame };
        let anim = G3dFile::parse(&clip.bytes)?;
        let joint = anim
            .joint_animations
            .first()
            .ok_or(Error::Malformed("hero motion without joint animation"))?;
        for part in &self.parts {
            if !matches!(part.kind, Kind::Rig) {
                continue;
            }
            let f = G3dFile::parse(&part.bytes)?;
            let m = &f.models[0];
            let Some(i) = m.objects.iter().position(|o| o.name.is(bone)) else {
                continue;
            };
            let objects = joint.pose_at(m, Fx12(frame))?;
            if let Some(world) = object_worlds(m, &objects)?[i] {
                return Ok(Some(to_glam(&world)));
            }
        }
        Ok(None)
    }

    /// One 60 Hz update of the current motion.
    pub(crate) fn step(&mut self, scene: &mut Scene) -> Result<()> {
        match &mut self.custom {
            Some(clip) => clip.advance(),
            None => self.clips[self.gait.index()].advance(),
        }
        self.evaluate(scene)
    }

    fn evaluate(&mut self, scene: &mut Scene) -> Result<()> {
        let clip = self
            .custom
            .as_ref()
            .unwrap_or(&self.clips[self.gait.index()]);
        let anim = G3dFile::parse(&clip.bytes)?;
        let joint = anim
            .joint_animations
            .first()
            .ok_or(Error::Malformed("hero motion without joint animation"))?;
        let time = Fx12(clip.frame);
        let mut head = DsMat::IDENTITY;
        for part in &mut self.parts {
            if !matches!(part.kind, Kind::Rig) {
                continue;
            }
            let f = G3dFile::parse(&part.bytes)?;
            let m = &f.models[0];
            let objects = joint.pose_at(m, time)?;
            part.pose
                .apply(m, &objects, &mut part.vertices, (false, false))?;
            if let Some(i) = m.objects.iter().position(|o| o.name.is("head"))
                && let Some(world) = object_worlds(m, &objects)?[i]
            {
                head = world;
            }
        }
        let head = to_glam(&head);
        let target = &mut scene.models[self.model];
        for part in &mut self.parts {
            if let Kind::Head(local) = &part.kind {
                for (out, v) in part.vertices.iter_mut().zip(local) {
                    *out = *v;
                    out.position = head
                        .transform_point3(Vec3::from_array(v.position))
                        .to_array();
                }
            }
            target.vertices[part.base..part.base + part.vertices.len()]
                .copy_from_slice(&part.vertices);
        }
        target.recenter_draws();
        self.dirty = true;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Horizontal speeds a hero held on the d-pad measures during an update, in units per
    /// second: the speed ramp-up on the flat (1.17 … 4.69), the 36° ramp of `X01M05` at the top
    /// speed (4.68, `dq9-core/tests/stairs_rom.rs`) and the flat top speed (5.76). All of them
    /// are state 1 in the game, hence `run`; only a hero that does not move stands.
    #[test]
    fn a_moving_hero_runs_on_the_flat_and_on_stairs() {
        for speed in [1.17, 2.34, 3.52, 4.68, 4.69, 5.0, 5.76] {
            assert_eq!(Gait::from_speed(speed), Gait::Run, "{speed}");
        }
        assert_eq!(Gait::from_speed(0.0), Gait::Stand);
    }

    /// The face and arm palettes of a built hero are the ones `func_020730e0` writes: the
    /// decoded textures equal a decode with [`CharacterColours`]' rows over the cartridge's
    /// palettes, and two tones differ.
    #[test]
    fn the_hero_decodes_its_face_and_arms_from_the_recoloured_palettes() {
        use nds_rom::g3d::tex::decode_texture;

        let Some(bytes) = testrom::load() else { return };
        let rom = nds_rom::Rom::parse(bytes).unwrap();
        let file = |path: &str| dq9_formats::map::rom_file(&rom, path);
        let pc = dq9_formats::Gpc2::parse(file("data/pack_lv5/chara_pc.gp2").unwrap()).unwrap();

        let mut faces = Vec::new();
        for tone in [0u8, 7] {
            let mut look = HeroLook::new_game();
            look.skin_tone = tone;
            let mut scene = Scene {
                textures: Vec::new(),
                models: Vec::new(),
                instances: Vec::new(),
                unbound_textures: Vec::new(),
                placements: Vec::new(),
                undrawn_placements: Vec::new(),
                warnings: Vec::new(),
                billboards: Default::default(),
            };
            HeroRig::build(&mut scene, &look, file).unwrap();

            let expected = |member: &str, rule| {
                let part = pc.member(pc.find(member).unwrap()).unwrap();
                let g3d = G3dFile::parse(&part).unwrap();
                let tex0 = g3d.tex.as_ref().unwrap();
                let texture = &tex0.textures[0];
                let palette = &tex0.palettes[0];
                let mut data = palette.data.to_vec();
                let colours =
                    CharacterColours::parse(file("data/chara/palette.bin").unwrap()).unwrap();
                assert!(colours.recolour_block(rule, &look, &mut data));
                let palette = Palette {
                    name: palette.name,
                    offset: palette.offset,
                    data: &data,
                };
                (
                    texture.name.to_string(),
                    decode_texture(texture, Some(&palette)).unwrap(),
                )
            };
            let (face_name, face) = expected("p_f004.nsbmd", ColourRule::Face);
            let (arm_name, arm) = expected("p_a007.nsbtx", ColourRule::Skin(Skin::Two));
            let built = |name: &str| {
                scene
                    .textures
                    .iter()
                    .find(|t| t.name == name)
                    .map(|t| t.rgba.clone())
                    .unwrap_or_else(|| panic!("no {name} texture"))
            };
            assert_eq!(built(&face_name), face, "tone {tone} face");
            assert_eq!(built(&arm_name), arm, "tone {tone} arms");
            faces.push(built(&face_name));
        }
        assert_ne!(
            faces[0], faces[1],
            "two skin tones paint the face differently"
        );
    }

    /// The body part takes the ramp of its armour's `kind` in the **first** palette of its
    /// TEX0 only (`func_02099d34`, `0x02099de4`): every texture of `p_b007` decodes as the
    /// cartridge's palettes with that one write, and the second palette stays painted.
    #[test]
    fn the_body_takes_its_armours_ramp_in_the_first_palette_only() {
        use nds_rom::g3d::tex::decode_texture;

        let Some(bytes) = testrom::load() else { return };
        let rom = nds_rom::Rom::parse(bytes).unwrap();
        let file = |path: &str| dq9_formats::map::rom_file(&rom, path);
        let pc = dq9_formats::Gpc2::parse(file("data/pack_lv5/chara_pc.gp2").unwrap()).unwrap();
        let colours = CharacterColours::parse(file("data/chara/palette.bin").unwrap()).unwrap();

        let mut look = HeroLook::new_game();
        look.skin_tone = 6;
        let mut scene = Scene {
            textures: Vec::new(),
            models: Vec::new(),
            instances: Vec::new(),
            unbound_textures: Vec::new(),
            placements: Vec::new(),
            undrawn_placements: Vec::new(),
            warnings: Vec::new(),
            billboards: Default::default(),
        };
        HeroRig::build(&mut scene, &look, file).unwrap();

        // 13007 is kind 1 for a man (two shades).
        let part = pc.member(pc.find("p_b007.nsbmd").unwrap()).unwrap();
        let g3d = G3dFile::parse(&part).unwrap();
        let tex0 = g3d.tex.as_ref().unwrap();
        assert!(tex0.palettes.len() >= 2, "the body has several palettes");
        let first = tex0.palettes.iter().find(|p| p.offset == 0).unwrap();
        let mut block = first.data.to_vec();
        assert!(colours.recolour_block(ColourRule::Skin(Skin::Two), &look, &mut block));
        let mut checked = 0;
        for material in &g3d.models[0].materials {
            let (Some(texture_name), Some(palette_name)) =
                (&material.texture_name, &material.palette_name)
            else {
                continue;
            };
            // The arm texture is bound by name from the override file (`TextureSources`): the
            // body's own copy of `p_a000_00` is not what is drawn.
            if texture_name.to_string().starts_with("p_a000") {
                continue;
            }
            let (Some(texture), Some(painted)) =
                (tex0.texture(texture_name), tex0.palette(palette_name))
            else {
                continue;
            };
            let palette = Palette {
                name: painted.name,
                offset: painted.offset,
                data: &block[painted.offset as usize..],
            };
            let expected = decode_texture(texture, Some(&palette)).unwrap();
            let built = scene
                .textures
                .iter()
                .find(|t| {
                    t.name == texture_name.to_string()
                        && t.palette.as_deref() == Some(palette_name.to_string().as_str())
                })
                .unwrap_or_else(|| panic!("no {texture_name} texture with {palette_name}"));
            assert_eq!(built.rgba, expected, "{texture_name} / {palette_name}");
            checked += 1;
        }
        assert!(
            checked >= 2,
            "textures of several palettes were compared: {checked}"
        );
    }

    /// The headgear is part 7 of `func_020730e0` and is recoloured too (`ov_017::021b4020`):
    /// helmet 12902 is kind 4 for a man, so its first palette takes the eight-shade ramp at
    /// slot 2 and the textures of `p_m902` decode as the cartridge's with that one write.
    #[test]
    fn the_headgear_takes_its_helmets_ramp() {
        use nds_rom::g3d::tex::decode_texture;

        let Some(bytes) = testrom::load() else { return };
        let rom = nds_rom::Rom::parse(bytes).unwrap();
        let file = |path: &str| dq9_formats::map::rom_file(&rom, path);
        let pc = dq9_formats::Gpc2::parse(file("data/pack_lv5/chara_pc.gp2").unwrap()).unwrap();
        let colours = CharacterColours::parse(file("data/chara/palette.bin").unwrap()).unwrap();

        let mut look = HeroLook::new_game();
        look.headgear = Some(12902);
        look.skin_tone = 5;
        let mut scene = Scene {
            textures: Vec::new(),
            models: Vec::new(),
            instances: Vec::new(),
            unbound_textures: Vec::new(),
            placements: Vec::new(),
            undrawn_placements: Vec::new(),
            warnings: Vec::new(),
            billboards: Default::default(),
        };
        HeroRig::build(&mut scene, &look, file).unwrap();

        let part = pc.member(pc.find("p_m902.nsbmd").unwrap()).unwrap();
        let g3d = G3dFile::parse(&part).unwrap();
        let tex0 = g3d.tex.as_ref().unwrap();
        let first = tex0.palettes.iter().find(|p| p.offset == 0).unwrap();
        let mut block = first.data.to_vec();
        assert!(colours.recolour_block(ColourRule::Skin(Skin::Eight), &look, &mut block));
        assert_ne!(
            block, first.data,
            "the cartridge's palette is not the tone-5 ramp"
        );
        let mut checked = 0;
        for material in &g3d.models[0].materials {
            let (Some(texture_name), Some(palette_name)) =
                (&material.texture_name, &material.palette_name)
            else {
                continue;
            };
            let (Some(texture), Some(painted)) =
                (tex0.texture(texture_name), tex0.palette(palette_name))
            else {
                continue;
            };
            let palette = Palette {
                name: painted.name,
                offset: painted.offset,
                data: &block[painted.offset as usize..],
            };
            let expected = decode_texture(texture, Some(&palette)).unwrap();
            let built = scene
                .textures
                .iter()
                .find(|t| {
                    t.name == texture_name.to_string()
                        && t.palette.as_deref() == Some(palette_name.to_string().as_str())
                })
                .unwrap_or_else(|| panic!("no {texture_name} texture with {palette_name}"));
            assert_eq!(built.rgba, expected, "{texture_name} / {palette_name}");
            checked += 1;
        }
        assert!(checked >= 1, "a helmet texture was compared");
    }
}

#[cfg(test)]
mod companion_tests {
    use super::*;

    fn empty_scene() -> Scene {
        Scene {
            textures: Vec::new(),
            models: Vec::new(),
            instances: Vec::new(),
            unbound_textures: Vec::new(),
            placements: Vec::new(),
            undrawn_placements: Vec::new(),
            warnings: Vec::new(),
            billboards: Default::default(),
        }
    }

    /// A party member's record decides the rig's parts: its own face and hair models, not the
    /// new game's presets, and its face palette takes its own skin tone.
    #[test]
    fn a_party_member_builds_its_own_face_hair_and_skin() {
        use nds_rom::g3d::tex::decode_texture;

        let Some(bytes) = testrom::load() else { return };
        let rom = nds_rom::Rom::parse(bytes).unwrap();
        let file = |path: &str| dq9_formats::map::rom_file(&rom, path);
        let pc = dq9_formats::Gpc2::parse(file("data/pack_lv5/chara_pc.gp2").unwrap()).unwrap();
        let defs = dq9_formats::Gpc2::parse(file("data/prm/itemdt_def.gp2").unwrap()).unwrap();
        let def = defs.member(defs.find("itemdt_def.nat").unwrap()).unwrap();
        let models = ItemModels::parse(&def).unwrap();

        let mut look = HeroLook::new_game();
        look.face_item = 9027;
        look.hair_item = 9008;
        look.armour = Some(13010);
        look.skin_tone = 1;
        let outfit = Outfit::resolve(&look, &models, |n| pc.find(n).is_some());
        assert_eq!(outfit.face.as_deref(), Some("p_f007"));
        assert!(outfit.hair.as_ref().unwrap().model.starts_with("p_h080"));

        let mut scene = empty_scene();
        let rig = HeroRig::build(&mut scene, &look, file).unwrap();
        assert!(!scene.models[rig.model].vertices.is_empty());

        // The face part's own palette, recoloured with this member's tone (`func_02099e18`).
        let part = pc.member(pc.find("p_f007.nsbmd").unwrap()).unwrap();
        let g3d = G3dFile::parse(&part).unwrap();
        let tex0 = g3d.tex.as_ref().unwrap();
        let mut data = tex0.palettes[0].data.to_vec();
        let colours = CharacterColours::parse(file("data/chara/palette.bin").unwrap()).unwrap();
        assert!(colours.recolour_block(ColourRule::Face, &look, &mut data));
        let expected = decode_texture(
            &tex0.textures[0],
            Some(&Palette {
                name: tex0.palettes[0].name,
                offset: tex0.palettes[0].offset,
                data: &data,
            }),
        )
        .unwrap();
        let built = scene
            .textures
            .iter()
            .find(|t| t.name == tex0.textures[0].name.to_string())
            .map(|t| t.rgba.clone())
            .unwrap_or_else(|| panic!("no face texture"));
        assert_eq!(built, expected);
        // The new game's face is not this member's.
        let mut other = HeroLook::new_game();
        other.skin_tone = 1;
        let mut scene = empty_scene();
        let rig = HeroRig::build(&mut scene, &other, file).unwrap();
        assert!(!scene.models[rig.model].vertices.is_empty());
        assert!(
            scene
                .textures
                .iter()
                .all(|t| t.name != tex0.textures[0].name.to_string())
        );
    }
}
