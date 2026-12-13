//! `dq9re`: command-line tooling for reverse engineering the Dragon Quest IX ROM.

mod battle;
mod battle_text;
mod cast;
mod coverage;
mod doors;
mod extract;
mod font;
mod hero;
mod inspect;
mod map;
mod maps;
mod minimap;
mod model;
mod msg;
mod region;
mod save;
mod script;
mod sdat;
mod sseq;
mod state;
mod statediff;
mod states;
mod statewatch;
mod stb;
mod talk;
mod text;
mod triggers;

use std::fs;
use std::path::PathBuf;

use anyhow::{Context, Result, bail};
use clap::{Parser, Subcommand};
use nds_rom::{Rom, compress};

#[derive(Parser)]
#[command(version, about)]
struct Cli {
    /// ROM image. Defaults to the only `*.nds` file in `rom/` or the current directory.
    #[arg(long, global = true, env = "DQ9_ROM")]
    rom: Option<PathBuf>,
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    /// Header, banner, binaries and overlay summary.
    Info,
    /// List filesystem entries: id, size, leading magic, path.
    Ls {
        /// Only paths starting with this prefix (e.g. `data/map/`).
        prefix: Option<String>,
    },
    /// Per-extension file counts, sizes and leading magics.
    Stats,
    /// Extract binaries (decompressed), overlays, filesystem and a `layout.json` memory map.
    Extract {
        #[arg(long, default_value = "build/rom")]
        out: PathBuf,
        /// Skip the 7.5k data files; only binaries, overlays and layout.
        #[arg(long)]
        code_only: bool,
        /// Also unpack every `.gp2` archive (decompressed) into `<out>/gp2/<archive>/`.
        #[arg(long, conflicts_with = "code_only")]
        unpack: bool,
    },
    /// List (and optionally extract, decompressed) the members of a GPC2 archive (`.gp2`).
    Gp2 {
        /// Path inside the ROM filesystem, e.g. `data/scenario/M02M0.gp2`.
        path: String,
        #[arg(long)]
        out: Option<PathBuf>,
    },
    /// Print the records of a record-table member (`.bin`/`.bmmp`/`.bcfg`) of a `.gp2`.
    Table {
        /// Archive inside the ROM, e.g. `data/scenario/M02M0.gp2`.
        archive: String,
        /// Member name, e.g. `018_en.bin`.
        member: String,
    },
    /// Dump every string of the record tables of one language to text files.
    Text {
        /// Language suffix of the members (`en`, `fr`, `de`, `it`, `es`).
        #[arg(long, default_value = "en")]
        lang: String,
        #[arg(long, default_value = "build/text")]
        out: PathBuf,
    },
    /// Render a game font to PNG: the glyph sheet, or one line of text with `--text`.
    Font {
        /// `me` (message font) or `s7` (small font).
        #[arg(default_value = "me")]
        font: String,
        /// Markup to lay out, e.g. "Caract<'e>ristiques".
        #[arg(long)]
        text: Option<String>,
        #[arg(long, default_value = "build/font.png")]
        out: PathBuf,
        #[arg(long, default_value_t = 4)]
        scale: usize,
    },
    /// Run one dialogue string through the message pipeline and render its pages to PNG.
    Msg {
        /// Archive inside the ROM, e.g. `data/scenario/M02M0.gp2`.
        archive: String,
        /// Member name, e.g. `018_en.bin`.
        member: String,
        /// Record index in the table.
        #[arg(default_value_t = 0)]
        record: usize,
        #[arg(long, default_value = "build/msg.png")]
        out: PathBuf,
    },
    /// Decode an NPC dialogue file and show the line chosen for a given game state.
    Talk(talk::TalkArgs),
    /// Disassemble the event script of an event archive, with its texts next to the
    /// message natives.
    Stb {
        /// Event archive inside the ROM, e.g. `data/event/ev03030.gp2`.
        path: String,
        /// Language of the texts shown.
        #[arg(long, default_value = "en")]
        lang: String,
    },
    /// Count the natives called by event scripts: every script, or those of the scenes of a
    /// story stage range (`--stage 1.1-3`), from the event lists.
    StbNatives {
        /// Story stage `MAJOR.MINOR` or `MAJOR.MIN-MAX` of the scenes to keep.
        #[arg(long)]
        stage: Option<String>,
        /// Only list natives without a name in `dq9_formats::stb::native_name`.
        #[arg(long)]
        unnamed: bool,
    },
    /// Run event scripts headless with a fake application that completes every wait at
    /// once, and print the event trace: an archive (`data/event/ev01130.gp2`), an event
    /// number or a story stage (`1.1-3`).
    Script {
        target: String,
        /// Language of the message texts.
        #[arg(long, default_value = "en")]
        lang: String,
        /// Only the per-script summary and the unimplemented natives.
        #[arg(long)]
        quiet: bool,
    },
    /// List the rules of a scenario trigger file, filtered by event type, room, story point or
    /// a number they mention (what an event or a battle chains to).
    Triggers(triggers::TriggersArgs),
    /// One monster's battle data (`mon_btldata.nat`), names and grammar (`mon_data`), list
    /// entry (`mon_list`), six ways with their action names, drops and resistances.
    Monster(battle::MonsterArgs),
    /// One action's fields (`actdt_a`/`actdt_b`) and its range (`actdamage_*`).
    Action {
        /// The action's number (`1` is the plain attack).
        number: u16,
    },
    /// One battle message as the message window draws it: articles, plurals, genders and
    /// numbers resolved from the name records and `article.gp2`.
    BattleText(battle_text::BattleTextArgs),
    /// A map's encounter zones, roamers with their field data, and the company of each zone
    /// (`encfld.bin`, `encbtl.bin`, `fld_mondata.bin`).
    Encounters {
        /// Map code (`F01`) or id (`20001`).
        map: String,
    },
    /// List the scenes of a story stage (`1.1`, `1.1-3`) with the map each happens on.
    StageEvents { stage: String },
    /// List (and optionally extract) the members of a NARC file in the ROM.
    Narc {
        /// Path inside the ROM filesystem, e.g. `data/map/F01M01.ambl`.
        path: String,
        #[arg(long)]
        out: Option<PathBuf>,
        /// Decompress members that start with a Nintendo compression header; members that
        /// fail to decode are kept raw and flagged `raw`.
        #[arg(long, short)]
        decompress: bool,
    },
    /// Write one ROM file to disk, decompressing it if requested.
    Cat {
        path: String,
        #[arg(long)]
        out: PathBuf,
        /// Decompress a stream with a Nintendo compression header (LZ10/LZ11/Huffman/RLE).
        #[arg(long, short)]
        decompress: bool,
    },
    /// List the maps of `data/map/maplist9.bin` as the game loads them, or check them
    /// against the copy in a melonDS state's RAM and show the state's current map.
    Maps {
        #[arg(long)]
        state: Option<PathBuf>,
    },
    /// The field's map screen data (`minimap.gp2`): counts over the cartridge, or one map's
    /// layout (picture, scale, corner, marks, party strip) and its picture as a PNG.
    Minimap(minimap::MinimapArgs),
    /// The files a map loads (`<code>.ambl`, lighting, `<code>.amdj`) and how the game
    /// assembles them: blocks, parts with their files, instances with world transforms.
    /// With `--state`, compares the result with the map loaded in a melonDS state.
    Map(map::MapArgs),
    /// The region records (`0x72`, `0x73`/`0x74`: doors, doorways, areas) of a map's `.bmbl`.
    Doors(doors::DoorsArgs),
    /// What a character archive (`.chr`) holds: members by role, model, motion table with
    /// each motion's frames, speed and animation files.
    Chr(cast::ChrArgs),
    /// Who stands where on a map at a story point (`<area>.npc`): NPCs with what they are
    /// drawn with, position, facing and initial motion. With `--state`, uses the state's
    /// story point and compares with its NPC table.
    Cast(cast::CastArgs),
    /// The parts the hero (new game, or a save's) is drawn with: look, items, part names.
    Hero(hero::HeroArgs),
    /// Renders a music sequence of `bgm.sdat` (or a map's music) to a WAV file and reports its
    /// tempo, duration and levels; without an id, lists the sequences.
    Sseq(sseq::SseqArgs),
    /// The record lists, players, groups and sequence archives of a sound archive
    /// (`bgm`, `se_norm`, `se_btl`).
    Sdat(sdat::SdatArgs),
    /// Renders one sound effect of a sequence archive of `se_norm.sdat` (or `se_btl.sdat`) to
    /// a WAV file and reports its duration and levels.
    Se(sdat::SeArgs),
    /// Export the textures (PNG) and models (OBJ + MTL, model space) of G3D files: a
    /// `.nsbmd`/`.nsbtx` file or the members of a NARC such as `data/map/M01.amdj`. With
    /// `--anim`, models are posed (joints), retextured (texture SRT) and recoloured (material)
    /// by that animation member of the same NARC at `--frame`.
    Model {
        /// Path inside the ROM filesystem.
        path: String,
        /// Only this NARC member, e.g. `M01M0003.nsbmd`.
        #[arg(long)]
        member: Option<String>,
        /// Animation member of the same NARC (`.nsbca`, `.nsbta`, `.nsbma`, `.nsbtp`).
        #[arg(long)]
        anim: Option<String>,
        /// Frame of `--anim`.
        #[arg(long, default_value_t = 0)]
        frame: u16,
        #[arg(long, default_value = "build/g3d")]
        out: PathBuf,
    },
    /// Build `re/functions.txt` from a checkout of the USA decompilation (DQIX/dqix-decomp):
    /// every function, at European addresses, classified game / platform / excluded.
    Functions {
        /// Root of the dqix-decomp checkout.
        decomp: PathBuf,
        #[arg(long, default_value = "re/functions.txt")]
        out: PathBuf,
    },
    /// Porting progress: game functions cited by `port:` markers in the port crates.
    /// Needs no ROM.
    Coverage {
        #[arg(long, default_value = "re/functions.txt")]
        functions: PathBuf,
        /// Directory of the crates to scan (tool crates are skipped).
        #[arg(long, default_value = "crates")]
        crates: PathBuf,
        /// Rewrite the progress block of this README (between the coverage markers).
        #[arg(long)]
        readme: Option<PathBuf>,
        /// With --readme: fail instead of writing when the block is out of date.
        #[arg(long, requires = "readme")]
        check: bool,
    },
    /// Summarize a DS save file (`.sav`) and verify its checksums. The ROM is optional: when
    /// found, character names are decoded with its message font. `--set` edits a field and
    /// `--out` writes the sealed image (`docs/re/save.md` § "Writing").
    Save {
        path: PathBuf,
        /// Also list levels, equipment and appearance.
        #[arg(long, short)]
        verbose: bool,
        /// Set a field, repeatable (`NAME=VALUE`, or `seal` alone); needs `--out`.
        #[arg(long = "set", value_name = "NAME=VALUE")]
        sets: Vec<String>,
        /// Write the (edited) image here; without `--set` it is a byte-identical copy.
        #[arg(long)]
        out: Option<PathBuf>,
    },
    /// Inspect a melonDS savestate (`.ml1`): sections, frame, scenario, resident code compared
    /// with the ROM when one is found, or `--peek ADDR[:LEN]` (hex) bytes of main RAM / TCM.
    /// `--json` prints the checkpoint a differential run compares (event block, map, frame).
    /// `state diff` compares two states; `state watch` reads a harness watch log.
    #[command(subcommand_negates_reqs = true, subcommand_precedence_over_arg = true)]
    State {
        /// Savestate to read (`.ml1`).
        #[arg(conflicts_with = "ram", required_unless_present = "ram")]
        path: Option<PathBuf>,
        /// Raw main-RAM image instead (4 MiB from `0x02000000`, as `--dump-ram` writes):
        /// the same story readers apply, without the TCMs or the ROM comparison.
        #[arg(long)]
        ram: Option<PathBuf>,
        #[arg(long, num_args = 1..)]
        peek: Vec<String>,
        /// Compare the RAM with the `.sav` the game was loaded from (`SAVE_COPIES`).
        #[arg(long)]
        save: Option<PathBuf>,
        /// Print the story checkpoint as JSON (no ROM or save comparison).
        #[arg(long)]
        json: bool,
        #[command(subcommand)]
        action: Option<StateAction>,
    },
    /// Catalogue of oracle states (`.ml1` and raw main-RAM images), to find which file holds
    /// a story point without loading each one.
    States {
        #[command(subcommand)]
        action: StatesAction,
    },
}

#[derive(Subcommand)]
enum StateAction {
    /// Compare two states (`.ml1` or 4 MiB main-RAM images): map, area, story, hero pose,
    /// tracks, global flags and quests, then the other changed main-RAM ranges.
    /// Exit status: 0 identical, 1 differences, 2 unreadable input.
    Diff {
        /// First state.
        a: PathBuf,
        /// Second state.
        b: PathBuf,
        /// Print the whole comparison as JSON.
        #[arg(long)]
        json: bool,
    },
    /// Name the changes of a host watch log (`scripts/melondsds_host.py --watch-out`):
    /// global flags, track flags and progress, quests, current track, other RAM bytes.
    Watch {
        /// JSONL written by the host's `--watch-out`.
        #[arg(long)]
        file: PathBuf,
        /// Print the named changes as a JSON array.
        #[arg(long)]
        json: bool,
    },
}

#[derive(Subcommand)]
enum StatesAction {
    /// Scan a directory and write the catalogue as JSON (default: standard output).
    Index {
        /// Directory of `.ml1` states and 4 MiB RAM images.
        dir: PathBuf,
        /// Where to write the JSON catalogue.
        #[arg(long)]
        out: Option<PathBuf>,
    },
    /// Filter a catalogue by story point and map.
    Find {
        /// Story point, `CHAPTER.STEP.SUBSTEP` (`1.1.2`).
        #[arg(long)]
        story: Option<String>,
        /// Only entries of this map (`maplist9.bin` id, `4101`).
        #[arg(long)]
        map: Option<u16>,
        /// Catalogue to read.
        #[arg(long, default_value = "build/oracle/index.json")]
        index: PathBuf,
    },
}

fn main() -> Result<()> {
    let cli = Cli::parse();
    // Commands that do not read the ROM, so that they also run in CI.
    match &cli.command {
        Command::Functions { decomp, out } => return coverage::run_functions(decomp, out),
        Command::Coverage {
            functions,
            crates,
            readme,
            check,
        } => return coverage::run_coverage(functions, crates, readme.as_deref(), *check),
        Command::Save {
            path,
            verbose,
            sets,
            out,
        } => return save::run(path, *verbose, cli.rom.as_deref(), sets, out.as_deref()),
        Command::State {
            path,
            ram,
            peek,
            save,
            json,
            action,
        } => {
            if let Some(StateAction::Diff { a, b, json }) = action {
                return match statediff::run(a, b, *json) {
                    Ok(true) => Ok(()),
                    Ok(false) => std::process::exit(1),
                    Err(error) => exit_unreadable(error),
                };
            }
            if let Some(StateAction::Watch { file, json }) = action {
                return match statewatch::run(file, *json) {
                    Ok(()) => Ok(()),
                    Err(error) => exit_unreadable(error),
                };
            }
            return state::run(
                path.as_deref(),
                ram.as_deref(),
                peek,
                save.as_deref(),
                cli.rom.as_deref(),
                *json,
            );
        }
        Command::States { action } => {
            return match action {
                StatesAction::Index { dir, out } => states::run_index(dir, out.as_deref()),
                StatesAction::Find { story, map, index } => {
                    states::run_find(index, story.as_deref(), *map)
                }
            };
        }
        _ => {}
    }
    let rom_path = match cli.rom {
        Some(path) => path,
        None => find_rom()?,
    };
    let bytes = fs::read(&rom_path).with_context(|| format!("reading {}", rom_path.display()))?;
    let header = nds_rom::Header::parse(&bytes).context("parsing ROM header")?;
    region::check(&rom_path, &header)?;
    let rom = Rom::parse(&bytes).context("parsing ROM")?;
    match cli.command {
        Command::Info => inspect::info(&rom),
        Command::Ls { prefix } => inspect::ls(&rom, prefix.as_deref().unwrap_or("")),
        Command::Stats => inspect::stats(&rom),
        Command::Extract {
            out,
            code_only,
            unpack,
        } => extract::run(&rom, &out, code_only, unpack),
        Command::Gp2 { path, out } => inspect::gp2(&rom, &path, out.as_deref()),
        Command::Table { archive, member } => text::table(&rom, &archive, &member),
        Command::Text { lang, out } => text::dump(&rom, &lang, &out),
        Command::Font {
            font,
            text,
            out,
            scale,
        } => {
            let id = match font.as_str() {
                "me" => dq9_formats::FontId::Message,
                "s7" => dq9_formats::FontId::Small,
                other => bail!("unknown font {other:?} (expected me or s7)"),
            };
            font::run(&rom, id, text.as_deref(), &out, scale)
        }
        Command::Msg {
            archive,
            member,
            record,
            out,
        } => msg::run(&rom, &archive, &member, record, &out),
        Command::Talk(args) => talk::run(&rom, &args),
        Command::Stb { path, lang } => stb::run(&rom, &path, &lang),
        Command::StbNatives { stage, unnamed } => stb::natives(&rom, stage.as_deref(), unnamed),
        Command::Script {
            target,
            lang,
            quiet,
        } => script::run(&rom, &target, &lang, quiet),
        Command::Triggers(args) => triggers::run(&rom, &args),
        Command::Monster(args) => battle::run_monster(&rom, &args),
        Command::Action { number } => battle::run_action(&rom, number),
        Command::BattleText(args) => battle_text::run(&rom, &args),
        Command::Encounters { map } => battle::run_encounters(&rom, &map),
        Command::StageEvents { stage } => triggers::stage_events(&rom, &stage),
        Command::Narc {
            path,
            out,
            decompress,
        } => inspect::narc(&rom, &path, out.as_deref(), decompress),
        Command::Maps { state } => maps::run(&rom, state.as_deref()),
        Command::Minimap(args) => minimap::run(&rom, &args),
        Command::Map(args) => map::run(&rom, &args),
        Command::Doors(args) => doors::run(&rom, &args),
        Command::Chr(args) => cast::run_chr(&rom, &args),
        Command::Cast(args) => cast::run_cast(&rom, &args),
        Command::Hero(args) => hero::run(&rom, &args),
        Command::Sseq(args) => sseq::run(&rom, &args),
        Command::Sdat(args) => sdat::run(&rom, &args),
        Command::Se(args) => sdat::run_se(&rom, &args),
        Command::Model {
            path,
            member,
            anim,
            frame,
            out,
        } => model::run(&rom, &path, member.as_deref(), anim.as_deref(), frame, &out),
        Command::Cat {
            path,
            out,
            decompress,
        } => {
            let data = rom.file_by_path(&path)?;
            let data = if decompress {
                compress::decompress(data)?
            } else {
                data.to_vec()
            };
            fs::write(&out, data).with_context(|| format!("writing {}", out.display()))
        }
        // Handled above, before the ROM is read.
        Command::Functions { .. }
        | Command::Coverage { .. }
        | Command::Save { .. }
        | Command::State { .. }
        | Command::States { .. } => Ok(()),
    }
}

/// Prints an unreadable-input error and exits with status 2 (`state diff`, `state watch`).
fn exit_unreadable(error: anyhow::Error) -> ! {
    eprintln!("{error:#}");
    std::process::exit(2);
}

fn find_rom() -> Result<PathBuf> {
    for dir in ["rom", "."] {
        let Ok(entries) = fs::read_dir(dir) else {
            continue;
        };
        let found: Vec<PathBuf> = entries
            .filter_map(|e| e.ok().map(|e| e.path()))
            .filter(|p| p.extension().is_some_and(|e| e.eq_ignore_ascii_case("nds")))
            .collect();
        match found.as_slice() {
            [] => continue,
            [one] => return Ok(one.clone()),
            many => bail!("several ROMs in {dir}/, pick one with --rom: {many:?}"),
        }
    }
    bail!("no *.nds found in rom/ or the current directory; pass --rom or set DQ9_ROM")
}

/// Leading 4 bytes, printable ASCII kept, others as `.`.
pub(crate) fn magic(data: &[u8]) -> String {
    data.iter()
        .take(4)
        .map(|&b| {
            if b.is_ascii_graphic() {
                char::from(b)
            } else {
                '.'
            }
        })
        .collect()
}
