//! Native entry point: command line, ROM file, window or offscreen screenshot.

use std::fs::{self, File};
use std::io::BufWriter;
use std::path::{Path, PathBuf};

use crate::screens::{self, Layout, ScreenMode};
use anyhow::{Context as _, Result, bail};
use clap::Parser;
use dq9_core::state::DayClock;
use dq9_core::{Hero, Input};
use dq9_render::{Camera, EnhancedOptions, Environment, Gait, Panel, Renderer};
use glam::Vec3;
use winit::event_loop::EventLoop;

use crate::app::headless::{PAD_NAMES, RecordStop};
use crate::app::{App, Options, UserEvent};
use crate::event::EventPlayer;
use crate::hud::HudInfo;
use crate::talk::{self, Talk};
use crate::{gpu, lighting, load, record, report, walk};

#[derive(Parser)]
#[command(version, about = "Shows a Dragon Quest IX map (see docs/app.md).")]
struct Cli {
    /// ROM image. Defaults to the only `*.nds` file in `rom/` or the current directory.
    #[arg(long, env = "DQ9_ROM")]
    rom: Option<PathBuf>,
    /// Explicit map code (`M01`) or id (`1100`); overrides the map from `--save`.
    #[arg(long)]
    map: Option<String>,
    /// DS save image: when `--map` is absent, the start resumes the slot a start-up reads
    /// (`Save::resume_slot`: the normal adventure log, else the suspend save, at its warp
    /// pose). Resuming a quick save deletes its log in the file, as the original does.
    #[arg(long)]
    save: Option<PathBuf>,
    /// Writes the session's state into the save's current normal slot and into this file
    /// (needs `--save`): the whole container, sealed and mirrored like the game's own normal
    /// save. What the state does not carry stays as it was; `--save` itself is only written
    /// by the game's own edits (a quick save, the write after a resumed one).
    #[arg(
        long,
        value_name = "FILE",
        conflicts_with_all = ["screenshot", "events_report", "battle", "battle_stage"]
    )]
    save_out: Option<PathBuf>,
    /// The field menu's Misc. → Quick Save writes the session's state into the save's
    /// **suspend** slot (slot 1) and into this file (needs `--save`); the normal slot stays
    /// as it was. Given once, it is the destination of the in-play write, not a write at
    /// exit.
    #[arg(
        long,
        value_name = "FILE",
        conflicts_with_all = ["screenshot", "events_report", "battle", "battle_stage"]
    )]
    suspend_out: Option<PathBuf>,
    /// Time of day: `night`, `morning`, `day`, `evening` (or 0-3, `LightingManager+0x98`);
    /// defaults to the save's clock phase, else the night.
    #[arg(long, value_parser = lighting::parse_time)]
    time: Option<u32>,
    /// Second of the 420-second day (night 0, morning 180, day 210, evening 390); its phase
    /// replaces `--time`, and the last two seconds of a phase fade into the next.
    #[arg(long)]
    clock: Option<f32>,
    /// Story chapter (the prologue is 1.1.1).
    #[arg(long)]
    chapter: Option<u8>,
    /// Story step.
    #[arg(long)]
    step: Option<u8>,
    /// Story substep.
    #[arg(long)]
    substep: Option<u8>,
    /// Use nighttime cast placements (independent of --time's map variant).
    #[arg(long)]
    night: bool,
    /// Replaces the map's fog (screenshots only, to compare with a DS capture): `OFFSET,SHIFT,
    /// COLOR,D0,...,D31` with the `FOG_OFFSET` and `FOG_COLOR` register values (decimal or
    /// `0x` hexadecimal), the `DISP3DCNT` depth shift and the 32 `FOG_TABLE` densities.
    #[arg(long, value_parser = parse_fog)]
    fog: Option<dq9_render::lighting::Fog>,
    /// No music (and no sound device is opened); `M` in the window unmutes.
    #[arg(long)]
    mute: bool,
    /// Which screens are shown: `enhanced` (default, one 16:9 field with the enhanced
    /// renderer and HUD), `enhanced-reactive` (the same field filling the window, any aspect,
    /// experimental), `stacked`, `side` or `top` (`screens.rs`).
    #[arg(long, default_value = "enhanced", value_parser = Layout::parse)]
    layout: Layout,
    /// Effects of the enhanced layouts to switch on, comma-separated: `fxaa`,
    /// `contact-shadows`, `bloom`, `tonemapping`, `grading`, `vignette`, `dithering`,
    /// `edge-accent`, `glass`, or `all` / `none`. All but `contact-shadows` are on by default.
    #[arg(long, value_name = "LIST")]
    fx: Option<String>,
    /// Effects of the enhanced layouts to switch off, same names as `--fx` (applied after it).
    #[arg(long, value_name = "LIST")]
    no_fx: Option<String>,
    /// Where the field's 3D view and its message window are drawn: `port` (default, top screen,
    /// the port's own assignment) or `original` (bottom screen, as the field runs with
    /// `POWCNT1` bit 15 set, `docs/re/bottom-screen.md`); the other screen keeps the
    /// placeholder panel, and a battle is unchanged.
    #[arg(long, default_value = "port", value_parser = ScreenMode::parse)]
    screens: ScreenMode,
    /// How fast dialogue text types: `slow` (half), `normal` (the original's rate, the default)
    /// or `fast` (double).
    #[arg(long, default_value = "normal", value_parser = dq9_core::talk::TextSpeed::parse)]
    text_speed: dq9_core::talk::TextSpeed,
    /// Render one frame offscreen into this PNG and exit, without a window.
    #[arg(long)]
    screenshot: Option<PathBuf>,
    /// Evaluate exactly N fixed animation updates before taking the screenshot.
    #[arg(long, default_value_t = 0)]
    frame: u32,
    /// Screenshot size, `WIDTHxHEIGHT`.
    #[arg(long, default_value = "1024x768", value_parser = parse_size)]
    size: (u32, u32),
    /// Walk without a window: a script of `+x:1.5,-z:3,idle:0.5` (world axes, seconds), logging
    /// the maps and positions passed, including the doors crossed (`docs/app.md`).
    #[arg(long, requires = "map", allow_hyphen_values = true)]
    walk: Option<String>,
    /// Start of `--walk` or `--screenshot` as `x,z` (ground height found, facing +z), instead
    /// of the map's default.
    #[arg(long, value_parser = parse_pair, allow_hyphen_values = true)]
    start: Option<(f32, f32)>,
    /// Camera position `x,y,z` (world units); with `--target`, replaces the framing view.
    #[arg(long, value_parser = parse_vec3, requires = "target", allow_hyphen_values = true)]
    eye: Option<Vec3>,
    /// With `--screenshot`: inputs played before the capture, as `--walk` (`+x:1.5,-z:3,idle:1`)
    /// plus the buttons `a` (action: talk, advance), `b` (cancel), `up` and `down`; each button
    /// is one step. `+x:2,a,idle:3` walks east, talks to the NPC in front and types 3 seconds.
    #[arg(long, requires = "screenshot", allow_hyphen_values = true)]
    input: Option<String>,
    /// Point looked at, `x,y,z`.
    #[arg(long, value_parser = parse_vec3, requires = "eye", allow_hyphen_values = true)]
    target: Option<Vec3>,
    /// Start a scripted event (`data/event/evNNNNN.gp2`, `docs/re/stb.md`) on the map its
    /// event-list record names. With `--screenshot`, plays `--frame N` fixed steps of it.
    #[arg(long)]
    event: Option<u16>,
    /// Start the opening scene of a story stage `MAJOR.MINOR` (`1.1`: the prologue's first
    /// cutscene) and use the stage as the story point.
    #[arg(long, value_parser = parse_stage, conflicts_with = "event")]
    stage: Option<(u32, u32)>,
    /// With an event and `--screenshot`: steps at which the action key is pressed to read
    /// the messages, `300,900`.
    #[arg(long, value_delimiter = ',')]
    press: Vec<u32>,
    /// With an event and `--screenshot`: also presses the action key every N steps.
    #[arg(long)]
    press_every: Option<u32>,
    /// With an event: runs the game logic (triggers, map changes, events) for at most N
    /// fixed steps without a window, pressing the action key every `--press-every` steps,
    /// and logs it.
    #[arg(long)]
    headless_steps: Option<u32>,
    /// With `--headless-steps`: mixes the sound offline (no device) and writes it to this WAV
    /// file: the music, the jingles and the effects the game logic asked for.
    #[arg(long)]
    sound_wav: Option<PathBuf>,
    /// Plays every scene of the story stages `MAJOR.MINOR-MINOR` (`1.1-3`) without a window
    /// and prints which events play fully, partially or not at all.
    #[arg(long, value_parser = parse_stage_range)]
    events_report: Option<(u32, u32, u32)>,
    /// Start a new game: default hero, story 1.1.1, the opening scene of the prologue
    /// (`ev21500`), then the story chains on its own (triggers, scripted battles, maps).
    #[arg(
        long,
        conflicts_with_all = ["event", "stage", "map", "save", "walk", "events_report", "screenshot"]
    )]
    new_game: bool,
    /// Shows a set battle of `data/event/eventbattle.bin` (`--battle 2`: the Hexagoon) on the
    /// record's stage with its monsters, instead of a map (`docs/app/battle-scene.md`).
    /// With `--save`, the party fought with is the save's current slot.
    #[arg(
        long,
        conflicts_with_all = [
            "event", "stage", "map", "walk", "events_report", "new_game", "battle_stage"
        ]
    )]
    battle: Option<u16>,
    /// Shows a battle on this stage map (a map id such as `30116`, "F01 - Field"). With
    /// `--save`, the party fought with is the save's current slot.
    #[arg(
        long,
        requires = "monsters",
        conflicts_with_all = [
            "event", "stage", "map", "walk", "events_report", "new_game", "battle"
        ]
    )]
    battle_stage: Option<u16>,
    /// Monsters of `--battle-stage`, `number[xcount]` comma-separated (`1x3,7x1`).
    #[arg(
        long,
        requires = "battle_stage",
        value_delimiter = ',',
        value_parser = parse_monsters
    )]
    monsters: Option<Vec<(u16, u16)>>,
    /// Run the game logic without a window (with `--new-game`, `--event` or `--stage`); needs
    /// `--auto` or `--headless-steps`.
    #[arg(long)]
    headless: bool,
    /// With `--headless`: press the action key to read every message, run until the player
    /// would get control (or `--headless-steps` steps, default 200000), and print what the
    /// story did.
    #[arg(long, requires = "headless")]
    auto: bool,
    /// With `--auto`: at each free control, have the conversation (or take the exit) that moves
    /// the story on, instead of stopping: a player's stand-in (docs/app/new-game.md, § New game).
    #[arg(long, requires = "auto")]
    pilot: bool,
    /// With `--pilot --fight`: the route mode (`app/auto/route.rs`): the field's monsters roam,
    /// the pilot rests at the inn and fights for levels after a defeat, and the run stops when
    /// this event ends (`--route 2750`).
    #[arg(long, requires = "pilot", requires = "fight", value_name = "EVENT")]
    route: Option<u16>,
    /// With `--auto`: writes the story state at every checkpoint as JSONL (the field names of
    /// `dq9re state --json`), for the melonDS comparison.
    #[arg(long)]
    checkpoints: Option<PathBuf>,
    /// With `--auto`: writes the pad and action key of every fixed step as JSONL, for replay.
    #[arg(long, requires = "auto")]
    trace_inputs: Option<PathBuf>,
    /// Replays a `--trace-inputs` file without the pilot: each line feeds the pad and the
    /// action key of one fixed step (`--new-game --headless --replay inputs.jsonl`).
    #[arg(long, requires = "headless", conflicts_with = "auto")]
    replay: Option<PathBuf>,
    /// Play battles with the engine in a headless run (`--new-game --fight --seed 7 --headless
    /// --auto --pilot`): an automatic policy attacks the first standing monster. Windows and the
    /// Web always fight; without it a headless run keeps the J4 stand-in that wins at once.
    #[arg(long)]
    fight: bool,
    /// Seed of the battles' generators (the world's and the C library's); without it the
    /// day clock and the step count seed them.
    #[arg(long)]
    seed: Option<u64>,
    /// With `--battle` or `--battle-stage` and `--screenshot`: plays the fight until `menu`,
    /// `abilities` (the first member's Abilities list), `cast` (that list's first payable
    /// ability, as it is used), `spent` (the window whose status shows the MP it cost),
    /// `swing`, `damage`, `levelup`, `victory` or `lost` and captures its windows (`--seed`
    /// picks the draws).
    #[arg(long, value_name = "PHASE")]
    battle_capture: Option<String>,
    /// Records a human session of the window into this file (`dq9rec`, `docs/app/record.md`,
    /// § "Recording a human session"): every input the game logic reads, by fixed step, with
    /// the start options and a state digest every 600 steps. Start the session with
    /// `--new-game --seed N` (a seed is picked and stored when absent); the file is written
    /// as the window closes and every ten seconds of game time.
    #[arg(
        long,
        value_name = "FILE",
        conflicts_with_all = [
            "headless", "headless_steps", "screenshot", "walk", "events_report", "battle",
            "battle_stage", "replay", "play_record", "auto", "trace_inputs", "sound_wav"
        ]
    )]
    record: Option<PathBuf>,
    /// Replays a `--record` file: headless by default (the same steps the window ran, the
    /// digests checked, the checkpoints written with `--checkpoints`), in a window with
    /// `--window`. The start options come from the file.
    #[arg(
        long,
        value_name = "FILE",
        conflicts_with_all = [
            "new_game", "map", "event", "stage", "chapter", "step", "substep", "night", "time",
            "clock", "seed", "fight", "headless", "headless_steps", "screenshot", "walk",
            "events_report", "battle", "battle_stage", "replay", "auto", "trace_inputs",
            "sound_wav"
        ]
    )]
    play_record: Option<PathBuf>,
    /// With `--play-record`: watch the replay in a window instead of running it headless.
    #[arg(long, requires = "play_record")]
    window: bool,
    /// With `--play-record`: stop when this event ends, and fail if it never does.
    #[arg(long, requires = "play_record", value_name = "EVENT")]
    expect_event: Option<u16>,
}

impl Cli {
    fn story(&self) -> dq9_formats::cast::Story {
        crate::app::story_of(
            [self.chapter, self.step, self.substep],
            !self.night,
            self.stage,
        )
    }

    /// The event to start: `--event`, or the opening scene of `--stage`.
    fn event_id(&self, rom: &[u8]) -> Result<Option<u16>> {
        if let Some(event) = self.event {
            return Ok(Some(event));
        }
        let Some((major, minor)) = self.stage else {
            return Ok(None);
        };
        let rom = nds_rom::Rom::parse(rom).context("parsing the ROM")?;
        match dq9_core::script::load::stage_opening(&rom, major, minor) {
            Some(event) => Ok(Some(event)),
            None => bail!("no opening scene at story stage {major}.{minor}"),
        }
    }

    /// The enhanced presentation's switches: the default, then `--fx`, then `--no-fx` (the off
    /// list wins).
    fn enhanced(&self) -> Result<EnhancedOptions> {
        let mut fx = EnhancedOptions::DEFAULT;
        if let Some(list) = &self.fx {
            fx.apply_list(list, true).map_err(anyhow::Error::msg)?;
        }
        if let Some(list) = &self.no_fx {
            fx.apply_list(list, false).map_err(anyhow::Error::msg)?;
        }
        Ok(fx)
    }

    /// The battle the options ask for: a set battle (`--battle N`), or a stage and its
    /// monsters (`--battle-stage`/`--monsters`).
    fn battle_request(&self) -> Option<crate::battle::Request> {
        if let Some(record) = self.battle {
            return Some(crate::battle::Request {
                record: Some(record),
                ..Default::default()
            });
        }
        let stage = self.battle_stage?;
        Some(crate::battle::Request {
            surprise: None,
            record: None,
            stage,
            monsters: self.monsters.clone().unwrap_or_default(),
            track: None,
        })
    }
}

/// `MAJOR.MINOR-MINOR`: a story stage and the last of its steps.
fn parse_stage_range(s: &str) -> Result<(u32, u32, u32), String> {
    let (first, last) = s.split_once('-').ok_or("expected MAJOR.MINOR-MINOR")?;
    let (major, minor) = parse_stage(first)?;
    Ok((
        major,
        minor,
        last.parse().map_err(|e| format!("{last:?}: {e}"))?,
    ))
}

/// `MAJOR.MINOR` of a story stage.
fn parse_stage(s: &str) -> Result<(u32, u32), String> {
    let (major, minor) = s.split_once('.').ok_or("expected MAJOR.MINOR")?;
    Ok((
        major.parse().map_err(|e| format!("{major:?}: {e}"))?,
        minor.parse().map_err(|e| format!("{minor:?}: {e}"))?,
    ))
}

/// `number[xcount]` of `--monsters`: the monster number of `mon_data`, and how many of it
/// stand on the stage (one without `x`).
fn parse_monsters(s: &str) -> Result<(u16, u16), String> {
    let (number, count) = s.split_once('x').unwrap_or((s, "1"));
    let number = number
        .trim()
        .parse()
        .map_err(|e| format!("{number:?}: {e}"))?;
    let count: u16 = count
        .trim()
        .parse()
        .map_err(|e| format!("{count:?}: {e}"))?;
    if count == 0 {
        return Err("a count of zero".into());
    }
    Ok((number, count))
}

fn parse_size(s: &str) -> Result<(u32, u32), String> {
    let (w, h) = s.split_once('x').ok_or("expected WIDTHxHEIGHT")?;
    let parse = |v: &str| match v.parse::<u32>() {
        Ok(n) if (1..=8192).contains(&n) => Ok(n),
        _ => Err(format!("bad size {v:?}")),
    };
    Ok((parse(w)?, parse(h)?))
}

fn parse_pair(s: &str) -> Result<(f32, f32), String> {
    let (x, z) = s.split_once(',').ok_or("expected X,Z")?;
    Ok((
        x.trim().parse().map_err(|e| format!("{e}"))?,
        z.trim().parse().map_err(|e| format!("{e}"))?,
    ))
}

fn parse_fog(s: &str) -> Result<dq9_render::lighting::Fog, String> {
    let values: Vec<u32> = s
        .split(',')
        .map(|v| {
            let v = v.trim();
            match v.strip_prefix("0x") {
                Some(hex) => u32::from_str_radix(hex, 16),
                None => v.parse(),
            }
            .map_err(|e| format!("{v:?}: {e}"))
        })
        .collect::<Result<_, _>>()?;
    if values.len() != 35 {
        return Err("expected OFFSET,SHIFT,COLOR and 32 densities".into());
    }
    let mut table = [0u8; 32];
    for (slot, v) in table.iter_mut().zip(&values[3..]) {
        *slot = (*v & 0x7f) as u8;
    }
    Ok(dq9_render::lighting::Fog {
        color: dq9_render::lighting::rgb5(values[2] as u16),
        alpha_only: false,
        offset: (values[0] & 0x7fff) as u16,
        shift: (values[1] & 0xf) as u8,
        table,
    })
}

fn parse_vec3(s: &str) -> Result<Vec3, String> {
    let v: Vec<f32> = s
        .split(',')
        .map(|c| c.trim().parse::<f32>().map_err(|e| format!("{c:?}: {e}")))
        .collect::<Result<_, _>>()?;
    match v.as_slice() {
        &[x, y, z] => Ok(Vec3::new(x, y, z)),
        _ => Err("expected x,y,z".into()),
    }
}

fn find_rom() -> Result<PathBuf> {
    for dir in [Path::new("rom"), Path::new(".")] {
        let Ok(entries) = fs::read_dir(dir) else {
            continue;
        };
        let roms: Vec<PathBuf> = entries
            .filter_map(|e| e.ok().map(|e| e.path()))
            .filter(|p| p.extension().is_some_and(|e| e.eq_ignore_ascii_case("nds")))
            .collect();
        match roms.as_slice() {
            [one] => return Ok(one.clone()),
            [] => {}
            _ => bail!("several *.nds in {}; pass --rom", dir.display()),
        }
    }
    bail!("no *.nds found in rom/ or the current directory; pass --rom or set DQ9_ROM")
}

/// Reads a `--trace-inputs` JSONL file: the pad bits (bit 0 up, 1 down, 2 left, 3 right) and
/// the action key of each fixed step, in order.
fn read_inputs(path: &std::path::Path) -> anyhow::Result<Vec<(u8, bool)>> {
    let text =
        std::fs::read_to_string(path).with_context(|| format!("reading {}", path.display()))?;
    let mut frames = Vec::new();
    for line in text.lines() {
        let line = line.trim();
        if line.is_empty() {
            continue;
        }
        let pad = line
            .split("\"pad\":[")
            .nth(1)
            .and_then(|rest| rest.split(']').next())
            .unwrap_or_default();
        let mut bits = 0u8;
        for name in pad.split(',') {
            let name = name.trim().trim_matches('"');
            for (bit, known) in PAD_NAMES {
                if known == name {
                    bits |= bit;
                }
            }
        }
        frames.push((bits, line.contains("\"a\":true")));
    }
    Ok(frames)
}

pub fn main() -> Result<()> {
    let cli = Cli::parse();
    require_input_save(&cli)?;
    let path = match &cli.rom {
        Some(p) => p.clone(),
        None => find_rom()?,
    };
    let rom = fs::read(&path).with_context(|| format!("reading {}", path.display()))?;
    let save = cli
        .save
        .as_ref()
        .map(|p| fs::read(p).with_context(|| format!("reading save {}", p.display())))
        .transpose()?;
    if resumes_save_state(&cli)
        && let Some(bytes) = &save
    {
        consume_suspend_log(&cli, bytes)?;
    }
    if let Some(out) = &cli.screenshot {
        return screenshot(&cli, &rom, save.as_deref(), out);
    }
    if let Some(path) = &cli.play_record {
        return play_record(&cli, rom, save, path);
    }
    if let Some(script) = &cli.walk {
        let script = walk::parse_script(script)?;
        // The real application's fixed step, so a walk uses the same Hero/Field/door path as
        // the window (the old Walker dropped Request::OpenDoor and stayed blocked).
        let options = Options {
            map: cli.map.clone(),
            save,
            time: cli.time,
            clock: cli.clock,
            layout: screens::Layout::default(),
            mute: true,
            record_sound: false,
            trace_inputs: false,
            event: None,
            story: cli.story(),
            story_override: [None; 3],
            new_game: false,
            battle: None,
            play: Default::default(),
        };
        let mut app = App::new_headless(options, Some(rom));
        app.set_save_files(cli.save.clone(), cli.save_out.clone());
        app.set_suspend_out(cli.suspend_out.clone());
        app.walk_pose().context("cannot walk: no map loaded")?;
        if let Some((x, z)) = cli.start {
            app.place_hero(x, z)?;
        }
        let pose = |app: &App| match app.walk_pose() {
            Some((id, code, at, yaw)) => format!(
                "map {id} {code} hero ({:.3}, {:.3}, {:.3}) yaw {:.3}",
                at.x, at.y, at.z, yaw
            ),
            None => "no map".to_owned(),
        };
        println!("start: {}", pose(&app));
        for (index, part) in script.iter().enumerate() {
            let frames = (part.seconds / crate::app::STEP).round() as u32;
            println!("step {index}: {:?} for {frames} frames", part.direction);
            for _ in 0..frames {
                app.walk_step(part.direction);
            }
            println!("after step {index}: {}", pose(&app));
        }
        write_save_out(&cli, &app)?;
        return Ok(());
    }
    if let Some((major, first, last)) = cli.events_report {
        return report::report(&rom, major, first..=last, &cli.story());
    }
    let event = cli.event_id(&rom)?;
    // A recorded session is replayed from its seed: an explicit one, else one picked now.
    let seed = match (&cli.record, cli.seed) {
        (Some(_), None) => Some(fresh_seed()),
        (_, seed) => seed,
    };
    let recording = cli
        .record
        .as_ref()
        .map(|path| -> Result<record::Recorder> {
            let (rom_code, rom_version, rom_crc) =
                record::Header::rom_identity(&rom).map_err(anyhow::Error::msg)?;
            let header = record::Header {
                rom: rom_code,
                rom_version,
                rom_crc,
                new_game: cli.new_game,
                seed: seed.unwrap_or_default(),
                map: cli.map.clone(),
                save: save.as_deref().map(record::Header::save_hash),
                time: cli.time,
                clock: cli.clock,
                chapter: cli.chapter,
                step: cli.step,
                substep: cli.substep,
                night: cli.night,
                stage: cli.stage,
                event,
                battles: "show".to_owned(),
            };
            // A session of 50 minutes must not be lost to a missing folder: make it now.
            if let Some(dir) = path.parent().filter(|dir| !dir.as_os_str().is_empty()) {
                fs::create_dir_all(dir).with_context(|| format!("creating {}", dir.display()))?;
            }
            let recorder = record::Recorder::to_file(header, path.clone());
            fs::write(path, "").with_context(|| format!("writing {}", path.display()))?;
            Ok(recorder)
        })
        .transpose()?;
    let options = Options {
        record_sound: cli.sound_wav.is_some() && cli.headless_steps.is_some(),
        trace_inputs: cli.trace_inputs.is_some(),
        map: cli.map.clone(),
        save,
        time: cli.time,
        clock: cli.clock,
        mute: cli.mute,
        event,
        layout: cli.layout,
        story: cli.story(),
        story_override: [cli.chapter, cli.step, cli.substep],
        new_game: cli.new_game,
        battle: cli.battle_request(),
        play: crate::app::BattlePlay {
            fight: cli.fight,
            seed,
        },
    };
    // Headless runs have no window, GPU task or `UserEvent`: do not make them depend on
    // winit accepting an event loop. The visible window keeps its real proxy.
    let headless = cli.headless || cli.headless_steps.is_some();
    let event_loop = if headless {
        None
    } else {
        Some(EventLoop::<UserEvent>::with_user_event().build()?)
    };
    let mut app = match &event_loop {
        Some(event_loop) => App::new(event_loop.create_proxy(), options, Some(rom)),
        None => App::new_headless(options, Some(rom)),
    };
    app.set_save_files(cli.save.clone(), cli.save_out.clone());
    app.set_suspend_out(cli.suspend_out.clone());
    app.set_screens(cli.screens);
    app.set_text_speed(cli.text_speed);
    app.set_fx(cli.enhanced()?);
    if let Some(recorder) = recording {
        eprintln!(
            "recording to {} (seed {}); close the window to end",
            cli.record.as_deref().unwrap_or(Path::new("")).display(),
            seed.unwrap_or_default()
        );
        app.start_recording(recorder);
    }
    if let Some(path) = &cli.replay {
        let frames = read_inputs(path)?;
        for (bits, confirm) in &frames {
            app.replay_step(*bits, *confirm);
        }
        println!("replayed {} fixed steps", frames.len());
        if let Some(path) = &cli.checkpoints {
            std::fs::write(path, app.checkpoints_jsonl())
                .with_context(|| format!("writing {}", path.display()))?;
        }
        write_save_out(&cli, &app)?;
        return Ok(());
    }
    if cli.auto {
        let steps = u64::from(cli.headless_steps.unwrap_or(200_000));
        let stop = match cli.route {
            Some(event) => app.play_route(steps, event),
            None => app.play_auto(steps, cli.pilot),
        };
        print!("{}", app.auto_report(&stop));
        if let Some(battle) = app.last_battle() {
            println!(
                "battle scene built: stage {} ({} fighters)",
                battle.stage, battle.fighters
            );
        }
        if let Some(path) = &cli.checkpoints {
            std::fs::write(path, app.checkpoints_jsonl())
                .with_context(|| format!("writing {}", path.display()))?;
        }
        if let Some(path) = &cli.trace_inputs {
            std::fs::write(path, app.input_trace_jsonl())
                .with_context(|| format!("writing {}", path.display()))?;
        }
        write_save_out(&cli, &app)?;
        return Ok(());
    }
    if cli.headless || cli.headless_steps.is_some() {
        app.play_headless(cli.headless_steps.unwrap_or(200_000), cli.press_every);
        if let Some(battle) = app.last_battle() {
            println!(
                "battle scene built: stage {} ({} fighters)",
                battle.stage, battle.fighters
            );
        }
        if let (Some(path), Some((rate, samples))) = (&cli.sound_wav, app.take_recording()) {
            write_sound(path, rate, &samples)?;
        }
        write_save_out(&cli, &app)?;
        return Ok(());
    }
    if let (Some(eye), Some(target)) = (cli.eye, cli.target) {
        app.look_at(eye, target);
    }
    if let Some(event_loop) = event_loop {
        event_loop.run_app(&mut app)?;
    }
    write_save_out(&cli, &app)?;
    Ok(())
}

/// A seed for a recorded session that was not given one: the wall clock, stored in the record.
fn fresh_seed() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(7, |d| d.as_secs())
}

/// `--play-record`: replays a human session. The options come from the file; the ROM must be
/// the one it was played on, and so must a save it started from.
fn play_record(cli: &Cli, rom: Vec<u8>, save: Option<Vec<u8>>, path: &Path) -> Result<()> {
    let text = fs::read_to_string(path).with_context(|| format!("reading {}", path.display()))?;
    let record = record::Record::parse(&text)
        .map_err(anyhow::Error::msg)
        .with_context(|| format!("reading {}", path.display()))?;
    record
        .header
        .check_start(&rom, save.as_deref())
        .map_err(anyhow::Error::msg)?;
    // A replay's own audio never decides the logic (the record carries the jingle ends):
    // headless runs open no device.
    let options = Options::from_record(&record.header, save, cli.layout, cli.mute || !cli.window);
    if cli.window {
        let event_loop = EventLoop::<UserEvent>::with_user_event().build()?;
        let mut app = App::new(event_loop.create_proxy(), options, Some(rom));
        app.set_screens(cli.screens);
        app.set_text_speed(cli.text_speed);
        app.set_fx(cli.enhanced()?);
        app.start_replay(record);
        event_loop.run_app(&mut app)?;
        write_save_out(cli, &app)?;
        return Ok(());
    }
    let mut app = App::new_replay(options, Some(rom));
    app.start_replay(record);
    let stop = app.play_record(cli.expect_event);
    print!("{}", app.record_report(&stop));
    if let Some(path) = &cli.checkpoints {
        fs::write(path, app.checkpoints_jsonl())
            .with_context(|| format!("writing {}", path.display()))?;
    }
    match (&stop, cli.expect_event) {
        (RecordStop::Mismatch(why), _) => bail!("{why}"),
        (RecordStop::End, Some(event)) => bail!("event {event} did not end in the record"),
        _ => write_save_out(cli, &app),
    }
}

/// `--save-out`: the session's state into the file it names, at the end of any run that has
/// an application to read it from (`--walk`, `--headless`, `--auto`, `--replay`,
/// `--play-record`, the window). `--save` is only written by the game's own edits, the quick
/// save and the write after a resumed one.
fn write_save_out(cli: &Cli, app: &App) -> Result<()> {
    match &cli.save_out {
        Some(out) => app.write_save_out(out).map(|_| ()),
        None => Ok(()),
    }
}

/// `--save-out` updates the container of `--save`: without one there is nothing to update,
/// and a fresh container's opaque blocks (quest log, monsters, grotto maps, zone) are not
/// modelled, so writing them would zero real data. The same holds for `--suspend-out`, the
/// Quick Save's destination. Either output must be another file: `--save` is the cartridge a
/// session reads, not a destination.
fn require_input_save(cli: &Cli) -> Result<()> {
    for (option, out) in [
        ("--save-out", &cli.save_out),
        ("--suspend-out", &cli.suspend_out),
    ] {
        let Some(out) = out else {
            continue;
        };
        let Some(input) = &cli.save else {
            bail!(
                "{option} needs --save <file>: a fresh container's opaque blocks (quest log, \
                 monsters, grotto maps, zone) are not modelled yet, so writing one would zero them"
            );
        };
        if same_file(input, out) {
            bail!(
                "{option} must name another file than --save: that file is the cartridge a \
                 session reads, not a destination ({} is both)",
                input.display()
            );
        }
    }
    Ok(())
}

/// Whether two paths name the same file: the canonical forms when they exist (so a symlink or
/// a `./` spelling does not slip through), else the canonical parent plus the file name.
fn same_file(a: &Path, b: &Path) -> bool {
    fn normalized(path: &Path) -> Option<PathBuf> {
        if let Ok(resolved) = fs::canonicalize(path) {
            return Some(resolved);
        }
        let parent = path
            .parent()
            .filter(|parent| !parent.as_os_str().is_empty())
            .unwrap_or(Path::new("."));
        Some(fs::canonicalize(parent).ok()?.join(path.file_name()?))
    }
    normalized(a).is_some_and(|a| Some(a) == normalized(b))
}

/// Whether the run starts from the save's own state, so that the resume's deletion of the
/// quick save log applies: an explicit map or battle stage overrides the save's map
/// (`load::start`'s first branch), the events report reads no save, and a recorded run is
/// checked against the save's hash before it replays, so it must see the container as it was
/// recorded.
fn resumes_save_state(cli: &Cli) -> bool {
    cli.save.is_some()
        && cli.map.is_none()
        && cli.battle.is_none()
        && cli.battle_stage.is_none()
        && cli.events_report.is_none()
        && cli.play_record.is_none()
}

/// The original writes the quick save's slot once it has resumed it: the title screen's
/// quick-save entry calls `Save_WriteHeaderA` (`0x020aba6c`) on slot 1 after `Save_LoadSlot`
/// (`0x020aaf94`) has read it and its header C has been written back (`ov_004::0216e490`),
/// gated on the menu's confirmation byte (`*pcRam0216e5e0 == 1`, whose writer is not in the
/// corpus); a step of its own clears the slot before the field starts (`ov_004::0216e414`); a
/// new game clears both slots (`func_020abb74`). The menu's own message 58 says so ("When you
/// restart your adventure, the quick save log will be deleted."). But a container that also
/// holds a valid normal log ends differently: the resume writes that log as a normal save
/// ("Creating backup."), whose mirror step (`Save_WriteStep` state 2, `0x020aad2c`) leaves
/// slot 1 as slot 0's image (`docs/re/save.md` § "The suspend slot",
/// `build/evidence/v3-suspend-ds/after-normal-suspend.sav`).
///
/// The port has no title screen, so `--save` plays the cartridge: resuming an **intermission**
/// slot applies that write in the file (`Save::finish_suspend_resume`: the backup when slot 0
/// holds a valid log, the header A clear otherwise), through a temporary file and a rename. The
/// bytes the session was built from keep the log, as the game's `GameState` does. A slot the
/// state cannot be built from keeps its log too: the original writes the header only after
/// `Save_LoadSlot` has unpacked the slot.
fn consume_suspend_log(cli: &Cli, save: &[u8]) -> Result<()> {
    let Some(path) = &cli.save else {
        return Ok(());
    };
    let mut image = dq9_formats::save::Save::parse(save)
        .with_context(|| format!("parsing the save {}", path.display()))?;
    let Some(resumed) = image.resume_slot() else {
        return Ok(());
    };
    // The resumed slot is not necessarily slot 1: a normal save's mirror copy leaves slot 1
    // `Valid`, and that is an adventure log, not a quick save the resume deletes.
    let suspend = image
        .slot(resumed)
        .is_some_and(|slot| slot.status() == dq9_formats::save::SlotStatus::Intermission);
    if !suspend || dq9_core::state::GameState::from_save(&image).is_err() {
        return Ok(());
    }
    let backup = image.finish_suspend_resume(resumed);
    write_atomically(path, image.as_bytes())?;
    if backup {
        eprintln!(
            "resume: backed up slot 0 over the quick save log (slot {resumed} of {})",
            path.display()
        );
    } else {
        eprintln!(
            "resume: deleted the quick save log (slot {resumed} of {})",
            path.display()
        );
    }
    Ok(())
}

/// Writes `bytes` to `path` through a sibling temporary file and a rename: an interrupted
/// write leaves the container as it was (`app/headless.rs::write_atomically`, which is private
/// to its module).
fn write_atomically(path: &Path, bytes: &[u8]) -> Result<()> {
    let name = path.file_name().context("the path has no file name")?;
    let mut temp = path.to_path_buf();
    temp.set_file_name(format!("{}.tmp", name.to_string_lossy()));
    fs::write(&temp, bytes).with_context(|| format!("writing {}", temp.display()))?;
    fs::rename(&temp, path)
        .with_context(|| format!("renaming {} to {}", temp.display(), path.display()))
}

/// What `--screenshot` prepared before rendering: the loaded map, the hero after the inputs,
/// the day clock, and the event playback's effects on the frame.
struct Prepared {
    loaded: load::LoadedMap,
    hero: Hero,
    clock: DayClock,
    party: dq9_core::party::Party,
    event: Option<u16>,
    script: Option<Vec<walk::Walk>>,
    talk: Talk,
    hidden: bool,
    swapped: bool,
    event_environment: Option<Environment>,
    /// The hero is in his winged form at the map and story point (`dq9_core::state::hero_winged`).
    winged: bool,
}

/// Loads the map of a `--screenshot`, places the hero (`--start`), plays `--input`, and logs
/// the pose and the map summary.
fn prepare(cli: &Cli, rom: &[u8], save: Option<&[u8]>) -> Result<Prepared> {
    let event = cli.event_id(rom)?;
    let place = event.and_then(|e| crate::event::place(rom, e));
    let start = load::start(cli.map.as_deref(), save)?;
    let clock = lighting::day_clock(start.state.as_ref().map(|s| s.clock), cli.time, cli.clock);
    let time = clock.phase().index();
    // An event happens on the map its record names, the hero at its start.
    let (map, spawn) = match place {
        Some(place) => (place.map.to_string(), crate::event::spawn(&place)),
        None => (start.map.clone(), None),
    };
    let mut trigger_state = load::trigger_state(
        start.state.as_ref(),
        &cli.story(),
        [cli.chapter, cli.step, cli.substep],
    );
    let story = if start.state.is_some() {
        load::story_from_state(
            &cli.story(),
            &trigger_state,
            map.parse()
                .ok()
                .or_else(|| start.state.as_ref().map(|s| s.map)),
        )
    } else {
        cli.story()
    };
    // The party's other members, with their own looks, so a capture of a full party shows the
    // companions behind the leader (`docs/re/characters.md`).
    let companions: Vec<dq9_formats::hero::HeroLook> = start
        .party
        .members
        .iter()
        .skip(1)
        .map(|member| member.look.clone())
        .collect();
    let mut loaded = load::load_party(
        rom,
        &map,
        time,
        &story,
        spawn,
        start.state.as_ref(),
        &start.look,
        &companions,
    )?;
    let script = cli.walk.as_deref().map(walk::parse_script).transpose()?;
    let mut hero = loaded.hero;
    if let Some(at) = cli.start {
        hero = walk::start_hero(&loaded.collision, &start.map, at)?;
    }
    let mut talk = Talk::default();
    talk.set_identity(start.identity);
    if cli.layout.fills_window() || cli.input.is_some() {
        talk.set_rom(rom);
    }
    if let Some(input) = &cli.input {
        // The inputs start where `--start` puts the hero and leave it where they end.
        loaded.hero = hero;
        let steps = talk::parse_inputs(input)?;
        talk::play(&steps, &mut loaded, rom, &mut trigger_state, &mut talk)?;
        hero = loaded.hero;
    }
    println!(
        "hero: ({:.3}, {:.3}, {:.3}) yaw {:.3} ({})",
        hero.position().x,
        hero.position().y,
        hero.position().z,
        hero.yaw(),
        if loaded.placed {
            "from the save"
        } else {
            "computed"
        }
    );
    println!("{}", loaded.summary());
    let winged = dq9_core::state::hero_winged(
        loaded.entry.id,
        i32::from(story.chapter),
        i32::from(story.step),
    );
    Ok(Prepared {
        loaded,
        hero,
        clock,
        party: start.party,
        event,
        script,
        talk,
        hidden: false,
        swapped: false,
        event_environment: None,
        winged,
    })
}

/// Plays the cutscene of `--event` over `--frame` steps, or the `--walk` preview steps, and
/// leaves the hero instance at the pose the playback ended on.
fn play_event_or_walk(
    cli: &Cli,
    rom: &[u8],
    prepared: &mut Prepared,
    camera: &mut Camera,
) -> Result<()> {
    let Prepared {
        loaded,
        hero,
        clock,
        event,
        script,
        talk,
        hidden,
        swapped,
        event_environment,
        party,
        winged,
    } = prepared;
    // The same fixed steps as the window: the hero follows the `--walk` script (standing once
    // it has ended, or without one) and plays the motion its speed asks for; an event plays
    // its script instead.
    if let Some(event) = *event {
        talk.set_rom(rom);
        let state = dq9_core::field::initial_state(&cli.story());
        let mut player = EventPlayer::new();
        player.queue(event);
        let played = report::play(
            rom,
            loaded,
            hero,
            camera,
            talk,
            &mut player,
            &state,
            Some(cli.frame),
            &cli.press,
            cli.press_every,
        )?;
        if let Some(next) = played.elsewhere {
            println!("event {next} is on another map: the screenshot stops there");
        }
        println!("events started: {:?}", player.started());
        println!("waiting: {}", player.waiting());
        println!(
            "events: {} not executed: {:?}; natives without effect: {:?}",
            player.coverage().events,
            player.coverage().missing,
            player.unimplemented()
        );
        *hidden = player.hero_hidden();
        *swapped = player.screen_swapped();
        for command in player.take_clock_commands() {
            lighting::apply_clock_command(clock, command);
        }
        *event_environment = player.environment(loaded.lighting.as_ref(), *clock);
        // An explicit `--eye`/`--target` looks at the scene the script left, whatever its
        // camera did (to inspect the actors).
        if let (Some(eye), Some(target)) = (cli.eye, cli.target) {
            camera.look_at(eye, target);
        }
    } else {
        // Preview path only (`--screenshot`, no `App`, no field task): one `Hero::step` per
        // requested frame at `ticks = 1`, for inspecting poses and the animation clock. It
        // deliberately does not implement the game's 30 Hz field cadence; gameplay (window,
        // Web, pilot, replay) runs through `App::run_steps`, which gates it.
        //
        // The party's other members follow with the field's own rule (`0x020391ac`,
        // `PartyField`), one game update per requested frame, so a capture shows them walking
        // behind the leader.
        let mut field = dq9_core::party::PartyField::default();
        let companions = loaded.runtime.companion_count();
        field.place(hero.position_fx(), hero.angle(), companions);
        for index in 0..companions {
            let position = hero.position();
            let angle = dq9_core::field::angle_of_yaw(hero.yaw());
            loaded.runtime.set_companion_world(index, position, angle);
        }
        for frame in 0..cli.frame {
            let direction = script
                .as_deref()
                .map_or(Vec3::ZERO, |s| walk::direction_at(s, frame));
            let before = hero.position();
            hero.step(&loaded.collision, Input::from_direction(direction), 0, 1);
            if cli.eye.is_none() || cli.target.is_none() {
                camera.follow_hero(hero.position());
            }
            let moved = hero.position() - before;
            let speed = Vec3::new(moved.x, 0.0, moved.z).length() / crate::app::STEP;
            loaded.runtime.set_hero_gait(Gait::from_speed(speed));
            // The down flags the rule reads: bit 0 of each member's live word (`+0x130`),
            // leader first, seeded from the save's record flags by `func_02082d6c`.
            let down: Vec<bool> = party.members.iter().map(|m| m.status.is_down()).collect();
            field.step(
                &loaded.collision,
                hero.position_fx(),
                hero.is_walking(),
                hero.angle(),
                u8::from(hero.is_walking()),
                &down,
                1,
            );
            for (index, follower) in field.followers().iter().enumerate() {
                let position = follower.hero().position();
                let angle = dq9_core::field::angle_of_yaw(follower.hero().yaw());
                loaded.runtime.set_companion_world(index, position, angle);
                let speed = follower.moved() as f32 / 4096.0 / crate::app::STEP;
                loaded
                    .runtime
                    .set_companion_gait(index, Gait::from_speed(speed));
                loaded.runtime.set_companion_alpha(index, follower.alpha());
            }
            loaded.runtime.step(camera)?;
        }
    }
    let world = if *hidden {
        glam::Mat4::from_scale(Vec3::ZERO)
    } else {
        loaded
            .runtime
            .hero_world(hero.position(), dq9_core::field::angle_of_yaw(hero.yaw()))
    };
    loaded.runtime.scene.instances[loaded.hero_instance].world = world;
    // The winged form's palette, wings and halo, as the window draws them
    // (`App::sync_winged`); an event's script owns them.
    let pose = (!*hidden).then(|| (hero.position(), dq9_core::field::angle_of_yaw(hero.yaw())));
    App::winged_in_scene(
        &mut loaded.runtime,
        loaded.hero_instance,
        (*winged, event.is_some()),
        pose,
        Some(rom),
    )?;
    if script.is_some() || cli.start.is_some() {
        println!(
            "hero after {} steps: ({:.3}, {:.3}, {:.3}) yaw {:.3}, motion {:?}",
            cli.frame,
            hero.position().x,
            hero.position().y,
            hero.position().z,
            hero.yaw(),
            loaded.runtime.hero_gait()
        );
    }
    loaded.runtime.face_camera(camera)?;
    Ok(())
}

/// Renders the prepared scene offscreen, writes it as PNG and prints the camera it used.
fn write_png(
    cli: &Cli,
    prepared: &mut Prepared,
    camera: &Camera,
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    out: &Path,
) -> Result<()> {
    let Prepared {
        loaded,
        clock,
        party,
        talk,
        swapped,
        event_environment,
        ..
    } = prepared;
    let enhanced = cli.layout.fills_window();
    let fx = cli.enhanced()?;
    let format = wgpu::TextureFormat::Rgba8Unorm;
    let mut renderer = Renderer::new_with(
        device,
        queue,
        format,
        &loaded.runtime.scene,
        enhanced.then_some(fx),
    );
    renderer.set_reactive(cli.layout.is_reactive());
    renderer.environment = event_environment
        .take()
        .unwrap_or_else(|| lighting::environment(loaded.lighting.as_ref(), *clock));
    if let Some(fog) = cli.fog {
        renderer.environment.fog = Some(fog);
    }
    let (w, h) = cli.size;
    let shown = screens::screens(cli.layout, w, h);
    let field = shown.field_for(cli.screens, *swapped);
    let panel = Panel::new(device, format);
    let info = HudInfo {
        title: &loaded.label,
        code: &loaded.entry.code,
        time: crate::hud::time_label(clock.phase()),
        party: Some(party),
        glass: fx.glass,
    };
    let canvas = if cli.layout.is_reactive() {
        crate::hud::Canvas::for_window(field.width, field.height)
    } else {
        crate::hud::Canvas::ENHANCED
    };
    // The message window's balloon is projected with the frame's camera (`func_0202ec84`);
    // `present_frame` feeds it in the window and the Web, and the offscreen preview here.
    talk.set_view(camera, cli.layout.is_reactive());
    let rgba = renderer
        .render_to_rgba_with(device, queue, (w, h), field, camera, |encoder, view| {
            if let Some(overlay) = shown.overlay_for(cli.screens, *swapped) {
                panel.draw(encoder, view, overlay);
            }
            if enhanced {
                talk.draw_hud(device, queue, format, encoder, view, field, canvas, &info);
            } else {
                talk.draw(device, queue, format, encoder, view, field);
            }
        })
        .context("reading the frame back")?;
    if let Some(dir) = out.parent() {
        fs::create_dir_all(dir)?;
    }
    save_png(out, cli.size, &rgba)?;
    println!(
        "camera: eye {:.2},{:.2},{:.2} target {:.2},{:.2},{:.2}",
        camera.eye().x,
        camera.eye().y,
        camera.eye().z,
        camera.target.x,
        camera.target.y,
        camera.target.z
    );
    println!("wrote {}", out.display());
    Ok(())
}

/// Writes RGBA8 rows as a PNG, creating the directory.
fn save_png(out: &Path, (w, h): (u32, u32), rgba: &[u8]) -> Result<()> {
    if let Some(dir) = out.parent().filter(|d| !d.as_os_str().is_empty()) {
        fs::create_dir_all(dir)?;
    }
    let file = File::create(out).with_context(|| format!("creating {}", out.display()))?;
    let mut encoder = png::Encoder::new(BufWriter::new(file), w, h);
    encoder.set_color(png::ColorType::Rgba);
    encoder.set_depth(png::BitDepth::Eight);
    encoder.write_header()?.write_image_data(rgba)?;
    Ok(())
}

/// The party a battle is fought with, and the hero's look and name: the save's current slot
/// when `--save` is given — its levels, learned skill panels (`+0x11A`), MP and equipment,
/// exactly as `--map` + `--save` restores them — else a new game's. The battle's stage is the
/// explicit map `--map` would name, so the save's own position and story are not restored:
/// the scene places the hero itself.
pub(crate) fn battle_start(stage: u16, save: Option<&[u8]>) -> Result<load::Start> {
    load::start(Some(&stage.to_string()), save)
}

/// Renders one frame of a battle scene offscreen and writes it as PNG: what the window shows
/// after the transition, without one (`--battle 2 --screenshot …`, `docs/app/battle-scene.md`,
/// § "Battle scene").
fn battle_screenshot(
    cli: &Cli,
    rom: &[u8],
    save: Option<&[u8]>,
    request: crate::battle::Request,
    out: &Path,
) -> Result<()> {
    let clock = lighting::day_clock(None, cli.time, cli.clock);
    let time = clock.phase().index();
    let resolved = request.resolve(rom)?;
    let start = battle_start(resolved.stage, save)?;
    let mut scene =
        crate::battle::BattleScene::build(rom, &resolved, time, clock, &cli.story(), &start.look)?;
    println!(
        "battle{}: stage {} {} ({}), {:?} / {:?}, {} fighters, {} triangles",
        resolved
            .number
            .map_or_else(String::new, |n| format!(" {n}")),
        scene.stage(),
        scene.entry().code,
        scene.label(),
        scene.shot(),
        scene.formation(),
        scene.fighters().len(),
        scene.runtime().scene.triangle_count()
    );
    for placed in scene.fighters() {
        let Some(fighter) = scene.fighter(placed.fighter) else {
            continue;
        };
        let screen = scene
            .fighter_screen_pos(fighter.fighter)
            .map(|at| format!(" screen ({:.0}, {:.0})", at.x, at.y))
            .unwrap_or_default();
        println!(
            "  {:?} {} at ({:.3}, {:.3}, {:.3}) heading {:.3}{screen}",
            fighter.fighter,
            fighter
                .number
                .map_or_else(|| "hero".to_owned(), |n| format!("monster {n}")),
            fighter.position.x,
            fighter.position.y,
            fighter.position.z,
            fighter.heading
        );
    }
    let mut talk = Talk::default();
    let mut fight = None;
    if let Some(phase) = &cli.battle_capture {
        // The fight is played on the scene with the confirm key held, up to the phase asked.
        talk.set_rom(rom);
        talk.set_identity(start.identity);
        let data = crate::battle::data::Data::load(rom)?;
        let mut party = start.party;
        party.apply_level_tables(&data.levels);
        let mut world = crate::battle::fight::World::seeded(cli.seed.unwrap_or(7));
        let setup = crate::battle::fight::Setup {
            groups: resolved.monsters.clone(),
            set_battle: resolved.number.is_some(),
            surprise: resolved.surprise,
            names: member_names(&talk, &party),
        };
        let mut played = crate::battle::fight::Fight::new(data, &party, &setup, &mut world)?;
        let weapon = party
            .members
            .first()
            .and_then(|member| member.equipment.weapon);
        crate::app::run_to_phase(&mut played, &mut scene, &mut world, phase, rom, weapon)?;
        // The state the capture shows, in the run's log: the list's rows and whether each can
        // be chosen, the window's line, and every member's status (MP after a cast's round).
        let view = played.view();
        if let Some(menu) = &view.menu {
            println!("capture {phase}: menu, {} rows:", menu.rows.len());
            for (i, row) in menu.rows.iter().enumerate() {
                println!(
                    "  {i}: {:?} {}",
                    String::from_utf8_lossy(&row.0),
                    if row.1 { "enabled" } else { "greyed" }
                );
            }
        }
        if let Some(lines) = view.message {
            println!(
                "capture {phase}: {:?}",
                crate::battle::fight::lines_plain(lines)
            );
        }
        for row in &view.members {
            println!(
                "  {} Lv {} HP {}/{} MP {}/{}",
                String::from_utf8_lossy(&row.name),
                row.level,
                row.hp,
                row.max_hp,
                row.mp,
                row.max_mp
            );
        }
        fight = Some(played);
    }
    for _ in 0..cli.frame {
        scene.step()?;
    }
    let mut camera = *scene.camera();
    if let (Some(eye), Some(target)) = (cli.eye, cli.target) {
        camera.look_at(eye, target);
    }
    let (device, queue) = pollster::block_on(async {
        let instance = gpu::instance().await;
        let adapter = instance
            .request_adapter(&wgpu::RequestAdapterOptions::default())
            .await
            .context("no GPU adapter")?;
        let info = adapter.get_info();
        println!("adapter: {} ({:?})", info.name, info.backend);
        gpu::device(&adapter).await
    })?;
    let format = wgpu::TextureFormat::Rgba8Unorm;
    let mut renderer = Renderer::new_with(
        &device,
        &queue,
        format,
        &scene.runtime().scene,
        cli.layout
            .fills_window()
            .then(|| cli.enhanced())
            .transpose()?,
    );
    renderer.set_reactive(cli.layout.is_reactive());
    renderer.environment = scene.environment.clone();
    if let Some(fog) = cli.fog {
        renderer.environment.fog = Some(fog);
    }
    let shown = screens::screens(cli.layout, cli.size.0, cli.size.1);
    // A battle keeps the port's assignment whatever `--screens` says: the original's 3D view
    // is on the top LCD in a fight (`re/bottom-screen.md` § 3).
    let field = shown.field(false);
    let panel = Panel::new(&device, format);
    let rgba = renderer
        .render_to_rgba_with(
            &device,
            &queue,
            cli.size,
            field,
            &camera,
            |encoder, view| {
                if let Some(overlay) = shown.overlay(false) {
                    panel.draw(encoder, view, overlay);
                }
                if let Some(fight) = &fight {
                    let regions = crate::app::fight_regions(&talk, fight, &scene, &shown, 0);
                    talk.draw_screens(&device, &queue, format, encoder, view, &regions);
                }
            },
        )
        .context("reading the frame back")?;
    save_png(out, cli.size, &rgba)?;
    let fovy = if cli.layout.is_reactive() {
        camera.reactive_fovy(field.width as f32 / field.height.max(1) as f32)
    } else {
        camera.fovy
    };
    println!(
        "camera: eye {:.2},{:.2},{:.2} target {:.2},{:.2},{:.2} half-angle {:.1}°",
        camera.eye().x,
        camera.eye().y,
        camera.eye().z,
        camera.target.x,
        camera.target.y,
        camera.target.z,
        fovy.to_degrees() * 0.5
    );
    println!("wrote {}", out.display());
    Ok(())
}

/// The party's names as the message font draws them: the protagonist's from the save (or the
/// default), each companion's saved glyph indices (`+0x140`). The window's rule
/// (`App::member_names`), repeated here because this module cannot reach it.
fn member_names(talk: &Talk, party: &dq9_core::party::Party) -> Vec<Vec<u8>> {
    party
        .members
        .iter()
        .enumerate()
        .map(|(i, member)| {
            if i == 0 {
                return talk.hero_name();
            }
            talk.with_ui(|_, font| {
                let mut name = Vec::new();
                for &index in member.name().iter() {
                    match font.glyphs.get(usize::from(index)) {
                        Some(glyph) => name.extend_from_slice(glyph.text),
                        None => name.push(b'?'),
                    }
                }
                name
            })
            .unwrap_or_default()
        })
        .collect()
}

/// Renders one frame of the map offscreen and writes it as PNG.
fn screenshot(cli: &Cli, rom: &[u8], save: Option<&[u8]>, out: &Path) -> Result<()> {
    if let Some(request) = cli.battle_request() {
        return battle_screenshot(cli, rom, save, request, out);
    }
    let mut prepared = prepare(cli, rom, save)?;
    let (device, queue) = pollster::block_on(async {
        let instance = gpu::instance().await;
        let adapter = instance
            .request_adapter(&wgpu::RequestAdapterOptions::default())
            .await
            .context("no GPU adapter")?;
        let info = adapter.get_info();
        println!("adapter: {} ({:?})", info.name, info.backend);
        gpu::device(&adapter).await
    })?;
    let mut camera = Camera::field(
        prepared.hero.position(),
        if prepared.loaded.placed {
            prepared.hero.yaw()
        } else {
            0.0
        },
    );
    if let (Some(eye), Some(target)) = (cli.eye, cli.target) {
        camera.look_at(eye, target);
    }
    camera.far = camera.far.max(camera.distance * 4.0);
    prepared.loaded.runtime.face_camera(&camera)?;
    play_event_or_walk(cli, rom, &mut prepared, &mut camera)?;
    write_png(cli, &mut prepared, &camera, &device, &queue, out)
}

/// Writes the recorded sound as a WAV file and reports its length and level.
fn write_sound(path: &Path, rate: u32, samples: &[f32]) -> Result<()> {
    if let Some(dir) = path.parent().filter(|d| !d.as_os_str().is_empty()) {
        fs::create_dir_all(dir)?;
    }
    fs::write(path, dq9_audio::wav(samples, rate))
        .with_context(|| format!("writing {}", path.display()))?;
    let peak = samples.iter().fold(0f32, |m, s| m.max(s.abs()));
    println!(
        "sound: {:.2} s at {rate} Hz, peak {peak:.3}, written to {}",
        samples.len() as f64 / 2.0 / f64::from(rate),
        path.display()
    );
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn save_out_without_an_input_save_is_refused_with_a_message() {
        let cli = Cli::try_parse_from(["dq9-app", "--save-out", "out.sav"]).unwrap();
        assert!(cli.save.is_none());
        let error = require_input_save(&cli).unwrap_err().to_string();
        assert!(error.contains("--save-out needs --save"), "{error}");
        assert!(error.contains("opaque blocks"), "{error}");
    }

    #[test]
    fn save_out_with_an_input_save_is_accepted() {
        let cli =
            Cli::try_parse_from(["dq9-app", "--save", "in.sav", "--save-out", "out.sav"]).unwrap();
        assert!(require_input_save(&cli).is_ok());
    }

    /// `--save` is the cartridge a session reads, not a destination: the same file under two
    /// spellings is refused.
    #[test]
    fn save_out_may_not_name_the_input_file() {
        let dir = std::env::temp_dir().join(format!("dq9-save-alias-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let save = dir.join("in.sav");
        std::fs::write(&save, b"x").unwrap();
        for out in [
            save.clone(),
            dir.join("./in.sav"),
            dir.join(".").join("in.sav"),
        ] {
            let cli = Cli::try_parse_from([
                "dq9-app",
                "--save",
                save.to_str().unwrap(),
                "--save-out",
                out.to_str().unwrap(),
            ])
            .unwrap();
            let error = require_input_save(&cli).unwrap_err().to_string();
            assert!(error.contains("not a destination"), "{error}");
        }
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn suspend_out_follows_the_same_container_rules() {
        let cli = Cli::try_parse_from(["dq9-app", "--suspend-out", "out.sav"]).unwrap();
        let error = require_input_save(&cli).unwrap_err().to_string();
        assert!(error.contains("--suspend-out needs --save"), "{error}");
        assert!(error.contains("opaque blocks"), "{error}");
        let cli = Cli::try_parse_from(["dq9-app", "--save", "in.sav", "--suspend-out", "out.sav"])
            .unwrap();
        assert!(require_input_save(&cli).is_ok());
        let error = require_input_save(
            &Cli::try_parse_from(["dq9-app", "--save", "in.sav", "--suspend-out", "./in.sav"])
                .unwrap(),
        )
        .unwrap_err()
        .to_string();
        assert!(error.contains("not a destination"), "{error}");
    }

    /// The resume deletes the quick save log in the container (`Save_WriteHeaderA`, slot 1),
    /// and only when the start actually read it: a normal log wins the resume and `--map`
    /// never resumes the save's state.
    #[test]
    fn a_suspend_resume_deletes_the_log_in_the_container() {
        use dq9_formats::save::{FILE_SIZE, MAGIC, SUSPEND_SLOT, SlotStatus};
        let dir = std::env::temp_dir().join(format!("dq9-suspend-log-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("in.sav");

        // A suspend-only container, as the field menu's Quick Save leaves one behind.
        let mut bytes = vec![0; FILE_SIZE];
        bytes[..MAGIC.len()].copy_from_slice(MAGIC);
        let mut image = dq9_formats::save::Save::parse(&bytes).unwrap();
        {
            let mut slot = image.slot_mut(SUSPEND_SLOT).unwrap();
            slot.set_exists(true);
            slot.set_intermission(true);
            slot.set_warp(dq9_formats::save::Warp {
                map: 1112,
                angle: 4,
                position: [4096, 8192, -4096],
            });
            slot.seal();
        }
        let suspend_only = image.as_bytes().to_vec();
        std::fs::write(&path, &suspend_only).unwrap();
        let cli = Cli::try_parse_from(["dq9-app", "--save", path.to_str().unwrap()]).unwrap();
        assert!(resumes_save_state(&cli));
        consume_suspend_log(&cli, &suspend_only).unwrap();
        let read = std::fs::read(&path).unwrap();
        let written = dq9_formats::save::Save::parse(&read).unwrap();
        assert_eq!(
            written.slot(SUSPEND_SLOT).unwrap().status(),
            SlotStatus::Empty
        );
        assert_eq!(written.resume_slot(), None);
        assert!(
            !dir.join("in.sav.tmp").exists(),
            "no temporary file is left"
        );

        // A normal adventure log wins the resume: the suspend save stays in the file.
        let mut both = dq9_formats::save::Save::parse(&suspend_only).unwrap();
        {
            let mut slot = both.slot_mut(0).unwrap();
            slot.set_exists(true);
            slot.seal();
        }
        let both = both.as_bytes().to_vec();
        std::fs::write(&path, &both).unwrap();
        consume_suspend_log(&cli, &both).unwrap();
        assert_eq!(std::fs::read(&path).unwrap(), both);

        // `--map` ignores the save's state, so nothing is deleted; the events report reads
        // none either.
        let mapped =
            Cli::try_parse_from(["dq9-app", "--save", path.to_str().unwrap(), "--map", "M01"])
                .unwrap();
        assert!(!resumes_save_state(&mapped));
        let reported = Cli::try_parse_from([
            "dq9-app",
            "--save",
            path.to_str().unwrap(),
            "--events-report",
            "1.1-3",
        ])
        .unwrap();
        assert!(!resumes_save_state(&reported));
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// Two containers whose resumed slot is slot 1 but is **not** a quick save the resume may
    /// delete: a normal save's mirror copy (slot 0 empty, slot 1 `Valid` — `current_slot`
    /// takes it), and an intermission slot whose state cannot be built (five party members,
    /// which `Save_LoadSlot` unpacking would fail on, `Party::from_slot`). Both keep their
    /// bytes.
    #[test]
    fn a_resume_that_is_not_a_readable_quick_save_keeps_the_slot() {
        use dq9_formats::save::{FILE_SIZE, MAGIC, SUSPEND_SLOT};
        let dir = std::env::temp_dir().join(format!("dq9-suspend-keep-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("in.sav");
        let cli = Cli::try_parse_from(["dq9-app", "--save", path.to_str().unwrap()]).unwrap();
        let mut bytes = vec![0; FILE_SIZE];
        bytes[..MAGIC.len()].copy_from_slice(MAGIC);

        // A normal save's mirror: slot 0 empty, slot 1 `Valid`.
        let mut mirror = dq9_formats::save::Save::parse(&bytes).unwrap();
        {
            let mut slot = mirror.slot_mut(SUSPEND_SLOT).unwrap();
            slot.set_exists(true);
            slot.seal();
        }
        let mirror = mirror.as_bytes().to_vec();
        assert_eq!(
            dq9_formats::save::Save::parse(&mirror)
                .unwrap()
                .resume_slot(),
            Some(SUSPEND_SLOT),
            "the Valid mirror is the resume point"
        );
        std::fs::write(&path, &mirror).unwrap();
        consume_suspend_log(&cli, &mirror).unwrap();
        assert_eq!(std::fs::read(&path).unwrap(), mirror);

        // An intermission slot the state cannot be built from: five party members.
        let mut broken = dq9_formats::save::Save::parse(&bytes).unwrap();
        {
            let mut slot = broken.slot_mut(SUSPEND_SLOT).unwrap();
            slot.set_exists(true);
            slot.set_intermission(true);
            slot.set_party_count(5);
            slot.seal();
        }
        let broken = broken.as_bytes().to_vec();
        assert!(
            dq9_core::state::GameState::from_save(
                &dq9_formats::save::Save::parse(&broken).unwrap()
            )
            .is_err()
        );
        std::fs::write(&path, &broken).unwrap();
        consume_suspend_log(&cli, &broken).unwrap();
        assert_eq!(std::fs::read(&path).unwrap(), broken);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn save_out_conflicts_with_the_runs_that_have_no_field() {
        for extra in [
            ["--screenshot", "s.png"],
            ["--events-report", "1.1-3"],
            ["--battle", "2"],
        ] {
            let mut args = vec!["dq9-app", "--save", "in.sav", "--save-out", "out.sav"];
            args.extend(extra);
            assert!(Cli::try_parse_from(&args).is_err(), "{args:?}");
        }
    }
}
