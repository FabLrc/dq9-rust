//! Map loading from the ROM bytes (the ROM was read by the platform layer): map list, map
//! assembly (`dq9_formats::map`), then the render scene.

use crate::talk::HeroIdentity;
use anyhow::{Context as _, Result};
use dq9_core::field::{self, Field};
use dq9_core::state::GameState;
use dq9_core::talk::Talkable;
use dq9_core::{CollisionWorld, Hero};
use dq9_formats::Table;
use dq9_formats::cast::Story;
use dq9_formats::hero::HeroLook;
use dq9_formats::map::{self, Context, Map};
use dq9_formats::maplist::{self, MapList, MapRecord};
use dq9_formats::save::Save;
use dq9_render::AnimatedScene;
use glam::Vec3;
use nds_rom::{Narc, Rom, compress};

/// What the application starts from: a map key and, when it comes from a save, the state the
/// save restores.
#[derive(Debug, Clone)]
pub struct Start {
    pub map: String,
    /// `None` for an explicit map or without a save: the hero then starts where the
    /// collisions put it.
    pub state: Option<GameState>,
    /// The party of the save (gold and bag included), else a new game's.
    pub party: dq9_core::party::Party,
    /// The protagonist's look: the save's hero when there is a save, else a new game's.
    pub look: HeroLook,
    /// The saved protagonist's name and sex, for the message window; `None` without a save
    /// (the documented default identity).
    pub identity: Option<HeroIdentity>,
}

/// The appearance and message identity of the hero in the slot a start-up resumes
/// (`Save::resume_slot`: the normal log, else the suspend save): the first character of the
/// party (`standby_count`). The name is glyph indices at `+0x140` (320) and
/// `+0x174` (372) bit 0 says the sex (0 man, 1 woman, `docs/re/characters.md`; the demo save
/// decodes to "Adenine").
fn saved_hero(save: &Save) -> Option<(HeroLook, HeroIdentity)> {
    let slot = save.slot(save.resume_slot()?)?;
    let hero = slot.character(usize::from(slot.standby_count()))?;
    let identity = HeroIdentity {
        name: hero.name_raw().try_into().ok()?,
        male: hero.gender() == 0,
    };
    Some((HeroLook::from_character(&hero), identity))
}

/// The party of the slot a start-up resumes, when it parses.
fn saved_party(save: &Save) -> Option<dq9_core::party::Party> {
    let slot = save.resume_slot().and_then(|i| save.slot(i))?;
    dq9_core::party::Party::from_slot(&slot).ok()
}

/// Chooses an explicit map (the save is then ignored: its position belongs to its own map),
/// otherwise the slot a start-up resumes (`Save::resume_slot`: the normal adventure log, else
/// the suspend save), then the prologue map.
pub fn start(map: Option<&str>, save: Option<&[u8]>) -> Result<Start> {
    if let Some(map) = map {
        // An explicit map is permissive: a save it cannot read leaves the default hero.
        let parsed = save.and_then(|bytes| Save::parse(bytes).ok());
        let (look, identity) = parsed
            .as_ref()
            .and_then(saved_hero)
            .map_or((HeroLook::new_game(), None), |(look, identity)| {
                (look, Some(identity))
            });
        let party = parsed
            .as_ref()
            .and_then(saved_party)
            .unwrap_or_else(dq9_core::party::Party::new_game);
        return Ok(Start {
            map: map.to_owned(),
            state: None,
            party,
            look,
            identity,
        });
    }
    let Some(bytes) = save else {
        return Ok(Start {
            map: "M01".into(),
            state: None,
            party: dq9_core::party::Party::new_game(),
            look: HeroLook::new_game(),
            identity: None,
        });
    };
    let save = Save::parse(bytes).context("parsing the save")?;
    let (look, identity) = saved_hero(&save)
        .map_or((HeroLook::new_game(), None), |(look, identity)| {
            (look, Some(identity))
        });
    let state = GameState::from_save(&save).context("restoring the save")?;
    Ok(Start {
        map: state.map.to_string(),
        party: state.party.clone(),
        state: Some(state),
        look,
        identity,
    })
}

/// Restores the saved trigger manager or initializes it from the selected story options.
pub fn trigger_state(
    game: Option<&GameState>,
    story: &Story,
    overrides: [Option<u8>; 3],
) -> dq9_core::trigger::State {
    let Some(game) = game else {
        return dq9_core::field::initial_state(story);
    };
    let mut state = dq9_core::field::saved_state(game);
    seed_party(&mut state, &game.party);
    if !story.daytime {
        state.time_of_day = 0;
    }
    for track in &mut state.tracks {
        if let Some(chapter) = overrides[0] {
            track.chapter = chapter;
        }
        if let Some(step) = overrides[1] {
            track.step = step;
        }
        if let Some(substep) = overrides[2] {
            track.substep = substep;
        }
    }
    state
}

/// The character table the trigger conditions read (`Chara_Get`, `docs/re/trigger.md`): the
/// saved party into [`dq9_core::trigger::State::party`] and `characters`, keyed by the save's
/// member-object id (`Party::order`). Without it the save-loaded world reads character 0 as
/// absent, so 0x24 always answers "hero down" and 0x31/0x32/0x50/0x56 see no member.
fn seed_party(state: &mut dq9_core::trigger::State, party: &dq9_core::party::Party) {
    let members: Vec<_> = party.members.iter().map(trigger_member).collect();
    for (slot, member) in members.iter().enumerate() {
        let id = party.order.get(slot).copied().unwrap_or(slot as u8);
        state.characters.insert(usize::from(id), *member);
    }
    state.party = members;
}

/// One save member as the trigger conditions read it: current HP (`Character.hp`, the record's
/// `+0x154` field 7), vocation, levels and the live down bit (`+0x130` bit 0, `Status`); the
/// worn armour, legwear and footwear fill the first three equipment slots as the new-game
/// path seeds them (`app/flow.rs`), the rest of the unknown attributes stay 0.
fn trigger_member(character: &dq9_core::party::Character) -> dq9_core::trigger::Member {
    let mut member = dq9_core::trigger::Member {
        vocation: character.vocation,
        levels: character.levels.map(u16::from),
        hp: character.hp,
        status_bit0: character.status.is_down(),
        ..Default::default()
    };
    for (slot, item) in [
        character.look.armour,
        character.look.legwear,
        character.look.footwear,
    ]
    .into_iter()
    .enumerate()
    {
        member.slots[slot] = item.unwrap_or(0);
    }
    member
}

/// Cast settings for the destination room's track (`FUN_02064ba8`).
pub fn story_from_state(
    story: &Story,
    state: &dq9_core::trigger::State,
    room: Option<u16>,
) -> Story {
    let mut story = story.clone();
    let track_index = room.map_or(state.track, |id| {
        dq9_core::trigger::track_of_room(i32::from(id))
    });
    let track = &state.tracks[track_index];
    (story.chapter, story.step, story.substep) = (track.chapter, track.step, track.substep);
    story.daytime = state.time_of_day != 0;
    story.flags = state.flags.clone();
    story.quests = state.quests.clone();
    story
}

#[cfg(test)]
mod tests {
    use super::*;
    use dq9_formats::save::{FILE_SIZE, MAGIC, SLOT_SIZE};

    /// Offsets of the layout the identity test writes (private to `save.rs`): characters
    /// start at `+136` and are 572 bytes, the standby count is at `+7572`, and a character's
    /// name glyphs and sex byte are at `+320` and `+372`.
    const CHARACTER: usize = 136;
    const CHARACTER_SIZE: usize = 572;
    const STANDBY_COUNT: usize = 7572;

    fn seal(bytes: Vec<u8>) -> Vec<u8> {
        let mut save = Save::parse(&bytes).unwrap();
        for slot in 0..2 {
            save.slot_mut(slot).unwrap().seal();
        }
        save.as_bytes().to_vec()
    }

    /// Sets the header of `slot` as a normal save whose hero is the `standby`-th character,
    /// with name glyph indices and the `+372` sex byte.
    fn put_hero(bytes: &mut [u8], slot: usize, standby: u8, name: &[u8], gender: u8) {
        let base = slot * SLOT_SIZE;
        bytes[base + 21] = 1;
        bytes[base + STANDBY_COUNT] = standby;
        let at = base + CHARACTER + usize::from(standby) * CHARACTER_SIZE;
        bytes[at + 320..at + 320 + name.len()].copy_from_slice(name);
        bytes[at + 372] = gender;
    }

    fn save_with_area(area: u16) -> Vec<u8> {
        let mut bytes = vec![0; FILE_SIZE];
        bytes[..MAGIC.len()].copy_from_slice(MAGIC);
        bytes[21] = 1;
        bytes[11476..11478].copy_from_slice(&area.to_le_bytes());
        seal(bytes)
    }

    #[test]
    fn saved_map_uses_first_valid_normal_slot_area() {
        let start = start(None, Some(&save_with_area(109))).unwrap();
        assert_eq!(start.map, "109");
        assert_eq!(start.state.unwrap().map, 109);
    }

    #[test]
    fn explicit_map_overrides_save_and_bad_save_is_rejected() {
        let start = start(Some("C01M09"), Some(&[])).unwrap();
        assert_eq!(start.map, "C01M09");
        assert!(start.state.is_none());
        assert!(super::start(None, Some(&[])).is_err());
    }

    #[test]
    fn no_save_defaults_to_prologue_map() {
        let start = start(None, None).unwrap();
        assert_eq!(start.map, "M01");
        assert!(start.state.is_none());
    }

    /// A slot set as an intermission (suspend) save whose `Warp` block carries `map` and
    /// `pose` (`Save_Serialize`'s write side, `docs/re/save.md` § "The suspend slot").
    fn suspend_slot(slot: usize, map: u16, pose: dq9_core::state::HeroPose) -> Vec<u8> {
        let mut bytes = vec![0; FILE_SIZE];
        bytes[..MAGIC.len()].copy_from_slice(MAGIC);
        let mut save = Save::parse(&bytes).unwrap();
        {
            let mut slot = save.slot_mut(slot).unwrap();
            slot.set_exists(true);
            slot.set_intermission(true);
            slot.set_warp(dq9_formats::save::Warp {
                map,
                angle: pose.angle,
                position: pose.position,
            });
            slot.seal();
        }
        save.as_bytes().to_vec()
    }

    /// A suspend-only container starts on the `Warp` block's map at its written pose, and its
    /// own hero names the message window; the normal log still wins when both slots hold a
    /// save (the original's title menu ranks the quick save first, `re/save.md`).
    #[test]
    fn a_suspend_only_container_starts_at_its_warp_and_a_normal_slot_wins() {
        use dq9_core::state::Placement;
        let pose = dq9_core::state::HeroPose {
            position: [4096, 8192, -4096],
            angle: 12_866,
        };
        let suspend = suspend_slot(1, 1112, pose);
        let resumed = start(None, Some(&suspend)).unwrap();
        assert_eq!(resumed.map, "1112");
        let state = resumed.state.unwrap();
        assert_eq!(state.map, 1112);
        assert_eq!(state.placement, Placement::At(pose));

        // Both slots: the normal adventure log's map and start point, not the suspend pose.
        let mut both = save_with_area(109);
        let suspend = Save::parse(&suspend_slot(1, 1112, pose)).unwrap();
        both[SLOT_SIZE..].copy_from_slice(&suspend.as_bytes()[SLOT_SIZE..]);
        let resumed = start(None, Some(&both)).unwrap();
        assert_eq!(resumed.map, "109");
        assert_eq!(resumed.state.unwrap().placement, Placement::MapStart);
    }

    #[test]
    fn identity_follows_the_current_slot_and_the_first_party_member() {
        let mut bytes = vec![0; FILE_SIZE];
        bytes[..MAGIC.len()].copy_from_slice(MAGIC);
        // Slot 0 is the normal load; slot 1 is another save that must not win.
        put_hero(&mut bytes, 0, 2, &[3], 1);
        put_hero(&mut bytes, 1, 1, &[5], 0);
        let save = Save::parse(&seal(bytes.clone())).unwrap();
        let (_, identity) = saved_hero(&save).unwrap();
        assert_eq!(identity.name[0], 3);
        assert!(!identity.male);
        // An empty first slot is skipped (`Save::current_slot`).
        bytes[21] = 0;
        let save = Save::parse(&seal(bytes)).unwrap();
        let (_, identity) = saved_hero(&save).unwrap();
        assert_eq!(identity.name[0], 5);
        assert!(identity.male);
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MapEntry {
    pub id: u16,
    pub code: String,
    /// `maplist9.bin` record `+0xc` (kind and flags; `dq9_core::camera::rotation_allowed`).
    pub byte_c: u8,
}

/// A map ready to upload.
#[derive(Debug)]
pub struct LoadedMap {
    pub entry: MapEntry,
    /// Developer label of the map list (slots 2 and 5), for the window title.
    pub label: String,
    pub time: u32,
    pub runtime: AnimatedScene,
    pub collision: CollisionWorld,
    pub hero: Hero,
    pub hero_instance: usize,
    /// Warps, doorways and areas of the map with its trigger file.
    pub field: Field,
    /// The hero's pose is a game pose (doorway arrival or save), not the computed default.
    pub placed: bool,
    /// The map's `.bats` lighting script, when it has one.
    pub lighting: Option<dq9_formats::lighting::LightingInfo>,
    /// The NPCs the hero can talk to, at the story point.
    pub npcs: Vec<Talkable>,
}

impl LoadedMap {
    /// The load line the window and `--screenshot` report: map, label, time of day, then the
    /// counts of the assembled scene, followed by one `  warning: …` line per scene warning.
    pub fn summary(&self) -> String {
        let scene = &self.runtime.scene;
        let mut out = format!(
            "{} {} ({}), time {}: {} models, {} textures, {} instances, {} triangles",
            self.entry.id,
            self.entry.code,
            self.label,
            self.time,
            scene.models.len(),
            scene.textures.len(),
            scene.instances.len(),
            scene.triangle_count()
        );
        for warning in &scene.warnings {
            out.push_str("\n  warning: ");
            out.push_str(warning);
        }
        out
    }
}

fn text(s: &[u8]) -> String {
    String::from_utf8_lossy(s).into_owned()
}

fn find<'a>(list: &'a MapList<'a>, key: &str) -> Option<&'a MapRecord<'a>> {
    match key.parse::<u16>() {
        Ok(id) => list.find(id),
        Err(_) => list
            .records
            .iter()
            .find(|r| r.code.eq_ignore_ascii_case(key.as_bytes())),
    }
}

/// The maps of the list (id ≠ 0, with a code), in list order.
pub fn maps(rom: &[u8]) -> Result<Vec<MapEntry>> {
    let rom = Rom::parse(rom).context("parsing the ROM")?;
    let table = Table::parse(rom.file_by_path(maplist::PATH)?).context("parsing the map list")?;
    let list = MapList::parse(&table)?;
    Ok(list
        .records
        .iter()
        .filter(|r| r.id != 0 && !r.code.is_empty())
        .map(|r| MapEntry {
            id: r.id,
            code: text(r.code),
            byte_c: r.byte_c,
        })
        .collect())
}

/// Assembles map `key` (code such as `M01`, or id) at time of day `time` and builds its
/// scene. The hero stands at `spawn` (a doorway arrival), else where `state` puts the party
/// on this map (`GameState::hero_pose`), else at the point the collisions give.
pub fn load(
    rom: &[u8],
    key: &str,
    time: u32,
    story: &Story,
    spawn: Option<(Vec3, f32)>,
    state: Option<&GameState>,
    look: &HeroLook,
) -> Result<LoadedMap> {
    load_party(rom, key, time, story, spawn, state, look, &[])
}

/// [`load`] with the party's other members: the scene carries one rig per look, in party
/// order behind the leader, and the application places each of them every field update
/// (`app/map.rs`, `dq9_core::party::PartyField`).
#[allow(clippy::too_many_arguments)]
pub fn load_party(
    rom: &[u8],
    key: &str,
    time: u32,
    story: &Story,
    spawn: Option<(Vec3, f32)>,
    state: Option<&GameState>,
    look: &HeroLook,
    companions: &[HeroLook],
) -> Result<LoadedMap> {
    let rom = Rom::parse(rom).context("parsing the ROM")?;
    let table = Table::parse(rom.file_by_path(maplist::PATH)?).context("parsing the map list")?;
    let list = MapList::parse(&table)?;
    let record = find(&list, key).with_context(|| format!("no map {key:?} in the map list"))?;
    let ctx = Context {
        time_of_day: time,
        grotto_environ: 1,
    };
    let assembled = Map::assemble(record, &table, &list, |p| map::rom_file(&rom, p), &ctx)
        .with_context(|| format!("assembling map {key}"))?;
    let collision = CollisionWorld::build(&assembled, |p| map::rom_file(&rom, p))
        .with_context(|| format!("loading collision for {key}"))?;
    // A state only places the party on its own map; a map without start record (all zero)
    // keeps the computed point.
    let saved = state
        .filter(|s| s.map == record.id)
        .map(|s| s.hero_pose(assembled.block_list.start))
        .filter(|pose| pose.position != [0; 3]);
    let (position, yaw) = match (spawn, saved) {
        (Some(spawn), _) => spawn,
        (None, Some(pose)) => {
            let [x, y, z] = pose.position_f32();
            // The game stands the hero on the ground it finds (`ov_017::0219c598` places the
            // pose as is, the ground follows: `ground_height` includes the `0x199` it adds).
            let y = collision.ground_height(x, z, y).unwrap_or(y);
            (Vec3::new(x, y, z), pose.angle_radians())
        }
        (None, None) => (collision.spawn().unwrap_or(Vec3::ZERO), 0.0),
    };
    let placed = spawn.is_some() || saved.is_some();
    let lighting = crate::lighting::script(&assembled, |p| map::rom_file(&rom, p));
    let hero = Hero::at(position, yaw);
    let mut runtime = AnimatedScene::build(&assembled, record.id, record.code, story, |p| {
        map::rom_file(&rom, p)
    })
    .with_context(|| format!("loading animations and cast for {key}"))?;
    let hero_instance = runtime
        .add_hero(look, |p| map::rom_file(&rom, p))
        .context("building the hero model")?;
    runtime.scene.instances[hero_instance].world =
        runtime.hero_world(hero.position(), field::angle_of_yaw(hero.yaw()));
    // The party's other members (`ov_017::0218f064` builds one character per member; the
    // application then moves them each field update).
    for companion in companions {
        runtime
            .add_companion(companion, |p| map::rom_file(&rom, p))
            .context("building a party companion's model")?;
    }
    let trigger_file = field::trigger_path(&text(record.code))
        .and_then(|path| map::rom_file(&rom, &path))
        .map(<[u8]>::to_vec);
    let mut field = Field::new(record.id, &assembled.regions, trigger_file)
        .with_context(|| format!("reading the trigger file of {key}"))?;
    field.set_type9_zones(type9_zones(&rom, &assembled));
    let npcs = talkables(&rom, record.id, record.code, story)
        .with_context(|| format!("reading the cast of {key}"))?;
    let label = [record.region, record.label]
        .into_iter()
        .flatten()
        .map(text)
        .collect::<Vec<_>>()
        .join(" / ");
    Ok(LoadedMap {
        entry: MapEntry {
            id: record.id,
            code: text(record.code),
            byte_c: record.byte_c,
        },
        label,
        time,
        runtime,
        collision,
        hero,
        field,
        placed,
        hero_instance,
        lighting,
        npcs,
    })
}

/// The map's type-9 traversal zones (`Field_CheckType9Zones`, `ov_017::021975e4`): the
/// `.bmbl` member of the `.ambl` is re-read for the `0x74` action values
/// `dq9_formats::map::Regions` drops, and paired with its `0x73` zones in file order.
fn type9_zones(rom: &Rom<'_>, map: &Map) -> Vec<field::Type9Zone> {
    let Some(ambl) = map::rom_file(rom, &map.files.ambl) else {
        return Vec::new();
    };
    let Ok(narc) = Narc::parse(ambl) else {
        return Vec::new();
    };
    // `Map::load_ambl` reads every `.bmbl` member in order and keeps the last one's regions.
    let Some(entry) = narc
        .names
        .files
        .iter()
        .rev()
        .find(|f| f.path.to_ascii_lowercase().ends_with(".bmbl"))
    else {
        return Vec::new();
    };
    let Ok(bytes) = narc.file(entry.id) else {
        return Vec::new();
    };
    let Ok(bytes) = compress::decompress(bytes) else {
        return Vec::new();
    };
    let Ok(table) = Table::parse(&bytes) else {
        return Vec::new();
    };
    field::type9_zones(&table, &map.regions)
}

/// The NPCs of map `id` (`code`) the hero can talk to at `story`.
fn talkables(rom: &Rom<'_>, id: u16, code: &[u8], story: &Story) -> Result<Vec<Talkable>> {
    Ok(
        match map::rom_file(rom, &dq9_formats::cast::archive_path(code)) {
            Some(bytes) => dq9_formats::cast::load(bytes, id, story)?
                .npcs
                .iter()
                .map(Talkable::from_cast)
                .collect(),
            None => Vec::new(),
        },
    )
}

/// Trigger action 0x8d (`ov_017::021a2fa0`): the cast of map `id` (`code`), shown by
/// `runtime`, is built again at `story` on the same map. Returns the NPCs to talk to.
pub fn reload_cast(
    rom: &[u8],
    runtime: &mut AnimatedScene,
    id: u16,
    code: &str,
    story: &Story,
) -> Result<Vec<Talkable>> {
    let rom = Rom::parse(rom).context("parsing the ROM")?;
    runtime
        .rebuild_cast(id, code.as_bytes(), story, |p| map::rom_file(&rom, p))
        .with_context(|| format!("rebuilding the cast of {code}"))?;
    talkables(&rom, id, code.as_bytes(), story)
        .with_context(|| format!("reading the cast of {code}"))
}

#[cfg(all(test, not(target_arch = "wasm32")))]
mod saved_party_tests {
    use super::*;
    use dq9_core::field::{Event, TalkTrigger};
    use dq9_core::talk;
    use dq9_core::trigger::Request;
    use dq9_formats::Gpc2;
    use dq9_formats::dialogue::{self, Session, TalkState};
    use dq9_formats::save::{FILE_SIZE, MAGIC, NO_ITEM};
    use glam::Vec3;

    /// A normal save at story 19.2.1 with one alive hero (75 of 100 HP) and no flags: the demo
    /// save's state without the cartridge (`build/melonds/dq9.sav` is not in the repository).
    fn save_bytes() -> Vec<u8> {
        let mut data = vec![0u8; FILE_SIZE];
        data[..MAGIC.len()].copy_from_slice(MAGIC);
        data[21] = 1;
        let mut save = Save::parse(&data).unwrap();
        {
            let mut slot = save.slot_mut(0).unwrap();
            slot.set_area(109);
            slot.set_chapter(19);
            slot.set_scenario_step(2);
            slot.set_scenario_substep(1);
            slot.set_party_count(1);
            slot.set_party_order(&[0]);
            {
                let mut flags = slot.event_flags_mut();
                let mut track = flags.track_mut(0).unwrap();
                track.set_chapter(19);
                track.set_step(2);
                track.set_substep(1);
            }
            let mut hero = slot.character_mut(0).unwrap();
            hero.set_vocation(6);
            hero.set_level(6, 42).unwrap();
            hero.set_max_hp(100);
            hero.set_hp(75);
            slot.set_held_items(0, &[NO_ITEM; 8]).unwrap();
            slot.seal();
        }
        save.mirror_normal_slot();
        save.as_bytes().to_vec()
    }

    fn game() -> GameState {
        GameState::from_save(&Save::parse(&save_bytes()).unwrap()).unwrap()
    }

    fn story() -> Story {
        Story {
            chapter: 19,
            step: 2,
            substep: 1,
            daytime: true,
            ..Story::default()
        }
    }

    /// `Talk_SelectLine` for the state, as `Talk::start` calls it: the chosen record of the
    /// NPC's chapter-letter archive.
    fn chosen(
        rom: &[u8],
        map: &str,
        npc: u16,
        context: u16,
        state: &dq9_core::trigger::State,
    ) -> Option<usize> {
        let rom = Rom::parse(rom).unwrap();
        let track = &state.tracks[state.track];
        let letter = b"ABCDEFGHIJSTKLMNOPQ"[usize::from(track.chapter) - 1] as char;
        let archive = format!("data/scenario/{}{}0.gp2", &map[..3], letter);
        let data = rom.file_by_path(&archive).unwrap();
        let archive = Gpc2::parse(data).unwrap();
        let member = archive.find(&format!("{npc:03}_en.bin"))?;
        let bytes = archive.member(member).unwrap();
        let table = Table::parse(&bytes).unwrap();
        let lines = dialogue::parse(&table).unwrap();
        let quests = |q: i32| state.quests.get(&q).copied().unwrap_or(0);
        let talk_state = TalkState {
            step: i32::from(track.step),
            substep: i32::from(track.substep),
            context: i32::from(context),
            talk_count: state.talk_counts.get(npc),
            daytime: state.time_of_day != 0,
            session: Session {
                hero_alive: true,
                ..Session::default()
            },
            quest: &quests,
        };
        dialogue::select(&lines, &talk_state)
    }

    /// `Talk_Start`'s event 0 with the free partner's context 0: the context a `0x76` action
    /// forces, or 0 with no trigger.
    fn talk_context(
        field: &mut Field,
        npc: u16,
        state: &mut dq9_core::trigger::State,
    ) -> Option<u16> {
        match field.talk(npc, 0, state) {
            TalkTrigger::NoTrigger => Some(0),
            TalkTrigger::Unsupported(_) => None,
            TalkTrigger::Fired(events) => events.iter().find_map(|event| match event {
                Event::Request(Request::Talk { npc: n, context }) if *n == npc => Some(*context),
                _ => None,
            }),
        }
    }

    /// The trigger world's character table: the saved party's HP, vocation, levels and live
    /// down bit, the fields conditions 0x24, 0x31, 0x32/0x52, 0x50 and 0x56 read.
    #[test]
    fn a_saved_party_seeds_the_trigger_world() {
        let game = game();
        let state = trigger_state(Some(&game), &story(), [None; 3]);
        assert_eq!(state.party.len(), 1);
        let hero = state.characters.get(&0).expect("the hero is character 0");
        assert_eq!(hero.hp, 75);
        assert_eq!(hero.vocation, 6);
        assert_eq!(hero.levels[6], 42);
        assert!(!hero.status_bit0, "the demo save's hero is standing");

        let mut down = game;
        down.party.members[0].status.set_down(true);
        let state = trigger_state(Some(&down), &story(), [None; 3]);
        assert!(
            state.characters[&0].status_bit0,
            "the live down bit is carried"
        );
        down.party.members[0].hp = 0;
        let state = trigger_state(Some(&down), &story(), [None; 3]);
        assert_eq!(state.characters[&0].hp, 0, "0x24 reads the character's HP");
    }

    /// The production path at 19.2.1: a save-loaded `trigger_state` plus `Talk::start` reaches
    /// `R01Q0/099_en.bin` record 24 (Pavo, talk zone 80, `0x3f` + `0x24(0)` -> context 222);
    /// a downed hero turns the same talk into record 21 (context 221, the `0x24(1)` rule).
    #[test]
    fn a_saved_hero_reaches_pavos_record_24_and_a_down_hero_record_21() {
        let Some(rom) = testrom::load() else { return };
        let game = game();
        let story = story();
        let mut state = trigger_state(Some(&game), &story, [None; 3]);
        let mut loaded = load_party(
            rom,
            "R01M01",
            0,
            &story,
            None,
            Some(&game),
            &HeroLook::new_game(),
            &[],
        )
        .unwrap();
        // Beside the counter, outside the talk zone 80 but within the 1.5 reach.
        let hero = Vec3::new(3.12, 0.1, -1.78);
        state.zones = talk::zones_containing(&loaded.npcs, hero);
        let target = talk::nearest(&loaded.npcs, hero, std::f32::consts::FRAC_PI_2).unwrap();
        assert_eq!((target.npc, target.context), (99, 0));
        let context = talk_context(&mut loaded.field, target.npc, &mut state);
        assert_eq!(
            context,
            Some(222),
            "the R01 trigger forces the first meeting"
        );
        assert_eq!(chosen(rom, "R01M01", 99, 222, &state), Some(24));
        let mut window = crate::talk::Talk::default();
        window.set_rom(rom);
        window.enter_map(loaded.npcs.clone(), &mut state.talk_counts);
        window
            .start(rom, "R01M01", &mut state, 99, 222)
            .expect("record 24 opens");
        assert!(window.is_active(), "the production window shows record 24");

        let mut down = game;
        down.party.members[0].hp = 0;
        down.party.members[0].status.set_down(true);
        let mut state = trigger_state(Some(&down), &story, [None; 3]);
        let mut loaded = load_party(
            rom,
            "R01M01",
            0,
            &story,
            None,
            Some(&down),
            &HeroLook::new_game(),
            &[],
        )
        .unwrap();
        state.zones = talk::zones_containing(&loaded.npcs, hero);
        let target = talk::nearest(&loaded.npcs, hero, std::f32::consts::FRAC_PI_2).unwrap();
        assert_eq!(target.npc, 99);
        let context = talk_context(&mut loaded.field, target.npc, &mut state);
        assert_eq!(context, Some(221), "the hero-down rule takes the talk");
        assert_eq!(chosen(rom, "R01M01", 99, 221, &state), Some(21));
    }
}
