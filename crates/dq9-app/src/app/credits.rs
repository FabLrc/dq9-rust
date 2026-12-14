//! The end credits: the staff roll of `data/evspt_lv5/staffroll.bin`, started by the scenario.
//!
//! The ending's last set battle chains `ev29300` → … → `ev29350` (native 538, `docs/re/stb.md`
//! § "Prologue chaining"), whose script calls native 811: `ov_028::021d96bc` pages the roll in
//! and starts its clock, and `ev29373`'s native 812 stops it at 268.55 s
//! (`docs/re/stb-natives.md` § 811/812). The roll itself is overlay 28's state 1/2
//! (`021d9208`, `021d942c`): a line of the group of the one before is placed at once at the
//! same height, any other group waits until it enters the screen and starts `gap` pixels under
//! the previous group; the text scrolls up at the file's speed until the last line is 16
//! pixels past the top, then the roll stands (state 3).
//!
//! The port enters the roll when the scenario starts `ev29350` ([`dq9_core::scenario::
//! starts_credits`]): the cutscene layer does not surface native 811 (it is an unimplemented
//! native, `Event::Unimplemented`), so the small script section that precedes the call is not
//! played here. The display follows the original's layers: the roll on the screen the field
//! uses (the original's sub screen BG1 bitmap), the lines at `top - scroll` with the file's
//! size, alignment and colour (`docs/app/credits.md`, limits).
//!
//! port: ov_028::021d8a74, ov_028::021d9208, ov_028::021d942c

use super::App;
use super::status;
use dq9_formats::Font;
use dq9_formats::FontId;
use dq9_formats::staffroll::StaffRoll;
use dq9_render::ui::Atlas;
use dq9_render::ui::Quad;
use nds_rom::Rom;

/// The DS screen the roll scrolls on.
pub(super) const SCREEN: (i32, i32) = (256, 192);

/// Frames of the set-up's brightness fade before the clock starts (`SetBrightness(..., 0,
/// 0x1E)`, `021d8dd0`), at 60 Hz.
pub const FADE_FRAMES: u32 = 30;

/// Stand-in ground (colour 1) and ink: the original's window colours come from
/// `GameResources+0x2C` and are **[unknown]** (`tools/wiki/Staff-Roll.md`, "Not established").
const GROUND: [f32; 4] = [0.02, 0.03, 0.10, 1.0];
const NAME: [f32; 4] = [1.0, 1.0, 1.0, 1.0];
/// Colour 5, the headings' (names use 15).
const HEADING: [f32; 4] = [0.93, 0.87, 0.60, 1.0];

/// The roll's state: the set-up fade, the scroll, then the standing roll.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Phase {
    /// Frames of the 30-frame fade done.
    Fade(u32),
    Roll,
    Parked,
}

/// The staff roll, parsed once from the ROM and advanced one fixed step at a time.
#[derive(Debug, Clone)]
pub(super) struct Credits {
    /// The parsed roll (tests read its lines, speed and end).
    pub(super) roll: StaffRoll,
    /// Left x of each line of [`Credits::roll`], from its alignment and its width.
    x: Vec<i32>,
    /// Pixels scrolled since the fade ended.
    pub(super) scroll: f32,
    phase: Phase,
}

impl Credits {
    /// Parses the roll and measures its lines with the message font the port draws them with.
    pub(super) fn new(rom: &[u8]) -> Result<Self, String> {
        let parsed = Rom::parse(rom).map_err(|e| format!("ROM: {e}"))?;
        let data = parsed
            .file_by_path(dq9_formats::staffroll::PATH)
            .map_err(|e| format!("{}: {e}", dq9_formats::staffroll::PATH))?;
        let roll =
            StaffRoll::parse(data).map_err(|e| format!("{}: {e}", dq9_formats::staffroll::PATH))?;
        let name = FontId::Message.name();
        let font = Font::parse(
            parsed
                .file_by_path(&format!("data/pack_lv5/fi_{name}.bin"))
                .map_err(|e| format!("the message font: {e}"))?,
            parsed
                .file_by_path(&format!("data/pack_lv5/fd_{name}.bin"))
                .map_err(|e| format!("the message font: {e}"))?,
            FontId::Message,
        )
        .map_err(|e| format!("the message font: {e}"))?;
        let x = roll
            .lines
            .iter()
            .map(|line| placement(line.align(), font.measure(&line.text)))
            .collect();
        Ok(Self {
            roll,
            x,
            scroll: 0.0,
            phase: Phase::Fade(0),
        })
    }

    /// One fixed step (1/60 s): the fade, then the scroll, then the standing roll.
    pub(super) fn step(&mut self) {
        match self.phase {
            Phase::Fade(frames) if frames + 1 >= FADE_FRAMES => self.phase = Phase::Roll,
            Phase::Fade(frames) => self.phase = Phase::Fade(frames + 1),
            Phase::Roll => {
                self.scroll += self.roll.speed;
                if self.scroll >= self.roll.end() as f32 {
                    self.scroll = self.roll.end() as f32;
                    self.phase = Phase::Parked;
                }
            }
            Phase::Parked => {}
        }
    }

    /// The roll scrolled past its last line: it stands, as state 3 does.
    pub(super) fn done(&self) -> bool {
        self.phase == Phase::Parked
    }

    /// The frame on the 256×192 screen: the ground and the lines that are visible at the
    /// current scroll. The fade multiplies their alpha.
    pub(super) fn quads(&self, atlas: &Atlas, font: &Font<'_>) -> Vec<Quad> {
        let alpha = match self.phase {
            Phase::Fade(frames) => (frames + 1) as f32 / FADE_FRAMES as f32,
            _ => 1.0,
        };
        let mut out = Vec::with_capacity(32);
        out.push(atlas.solid([0, 0, SCREEN.0, SCREEN.1], with_alpha(GROUND, alpha)));
        let height = i32::from(font.height);
        for (line, &x) in self.roll.lines.iter().zip(&self.x) {
            let y = (line.top as f32 - self.scroll).round() as i32;
            if y + height <= 0 || y >= SCREEN.1 {
                continue;
            }
            let (glyphs, _) = font.layout(&line.text);
            let color = with_alpha(ink(line.color()), alpha);
            atlas.text(&glyphs, x, y, color, &mut out);
        }
        out
    }
}

/// Left x of a line from its alignment and measured width: 0 at x 0, 1 centred, 2 ending at
/// x 120, 3 starting at x 136 (`021d9208`).
fn placement(align: u8, width: i32) -> i32 {
    match align {
        1 => (SCREEN.0 - width) / 2,
        2 => 120 - width,
        3 => 136,
        _ => 0,
    }
}

/// The ink of a colour index; only 5 (headings) and 15 (names) occur on the EU file.
fn ink(color: u8) -> [f32; 4] {
    match color {
        5 => HEADING,
        _ => NAME,
    }
}

fn with_alpha(color: [f32; 4], alpha: f32) -> [f32; 4] {
    [color[0], color[1], color[2], color[3] * alpha]
}

impl App {
    /// Enters the roll when the scenario starts the credits event, advances it once per fixed
    /// step, and, in the window, shows the title when the standing roll is all that is left of
    /// the ending (the original returns there after `ev29373`).
    pub(super) fn step_credits(&mut self) {
        if !self.credits_played
            && let Some(rom) = self.rom.as_deref()
            && self
                .events
                .started()
                .iter()
                .any(|event| dq9_core::scenario::starts_credits(*event))
        {
            self.credits_played = true;
            match Credits::new(rom) {
                Ok(credits) => {
                    status(&format!(
                        "credits: {} lines in {} groups, speed {:.2} px/frame, {} px to scroll",
                        credits.roll.lines.len(),
                        credits.roll.groups(),
                        credits.roll.speed,
                        credits.roll.end()
                    ));
                    self.credits = Some(credits);
                }
                Err(e) => status(&format!("credits: not played: {e}")),
            }
        }
        if let Some(credits) = &mut self.credits {
            credits.step();
        }
        if self.interactive
            && self.credits.as_ref().is_some_and(Credits::done)
            && self.events.pending_start().is_none()
            && !self.events.is_active()
        {
            self.credits = None;
            self.show_title();
            status("credits: the roll stands, the title screen is back");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_line_is_placed_by_its_alignment() {
        assert_eq!(placement(0, 40), 0);
        assert_eq!(placement(1, 40), 108);
        assert_eq!(placement(2, 40), 80);
        assert_eq!(placement(3, 40), 136);
    }

    #[test]
    fn the_ink_only_splits_the_headings_from_the_names() {
        assert_eq!(ink(5), HEADING);
        assert_eq!(ink(15), NAME);
        assert_eq!(ink(0), NAME);
    }
}
