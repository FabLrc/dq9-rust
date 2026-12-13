//! The party's companions on the battle scene: one assembled hero rig per member behind the
//! leader, on the party's own grid/row places, with the hero's motion sets and each member's
//! weapon set (`docs/app/battle-scene.md`, § "Models and motions").
//!
//! The scene is built with the leader alone (`BattleScene::build`); the party is known once
//! the fight starts (`App::make_fight`), which adds the other members here. The party holds
//! four (`0x02183108`'s four byte rows): a fifth member has no place.

use std::f32::consts::PI;

use anyhow::{Context as _, Result};
use dq9_formats::hero::HeroLook;
use glam::Vec3;
use nds_rom::Rom;

use super::{BattleScene, FIGHTER_HEIGHT, Fighter, PARTY_HEIGHT, PARTY_WIDTH, PlacedFighter, Rig};
use crate::battle::{grid_position, motion, party_slots};

/// The party's places, `0x02183108`'s four rows (`party_slots`): the party holds four.
pub const PARTY_MAX: usize = 4;

impl BattleScene {
    /// Adds the party's other members (`looks`: the leader first, whose rig is the scene's
    /// hero and is left as it is) and puts the whole party on its places for the new count,
    /// reframing the camera. Call once, before the fight's first step: the fighters' places
    /// and the party's side extents change with the count (`ov_000::02164d74`,
    /// `func_ov000::021675a0`).
    pub fn set_party(&mut self, rom: &[u8], looks: &[HeroLook]) -> Result<()> {
        debug_assert!(
            self.timelines.iter().all(Option::is_none),
            "the party is set before the fight's first step"
        );
        if looks.len() > PARTY_MAX {
            crate::app::status(&format!(
                "battle: {} party members, the party's places hold {PARTY_MAX} (`0x02183108`)",
                looks.len()
            ));
        }
        let count = looks.len().clamp(1, PARTY_MAX);
        for (rank, look) in looks.iter().enumerate().take(count).skip(1) {
            if self.fighter(Fighter::party(rank)).is_some() {
                continue;
            }
            self.add_companion(rom, rank, look)?;
        }
        self.place();
        // The camera's extents are the party's row, not the drawn places
        // (`func_ov000::021675a0`); a running opening is re-framed, never restarted.
        if self.approach.is_some() {
            self.refresh_approach();
        } else {
            self.set_shot(self.shot);
        }
        Ok(())
    }

    /// Gives party member `member` (0 the leader) the motion set of the weapon it carries
    /// (`itemdt_w`, `0x02072c9c`): `None` is bare-handed (`mp0200`). A no-op for the set
    /// already loaded, and for a member the scene does not hold.
    pub fn set_member_weapon(
        &mut self,
        rom: &[u8],
        member: usize,
        weapon: Option<u16>,
    ) -> Result<()> {
        if member == 0 {
            return self.set_hero_weapon(rom, weapon);
        }
        let Some(index) = self
            .fighters
            .iter()
            .position(|placed| placed.fighter == Fighter::party(member))
        else {
            return Ok(());
        };
        let Rig::Companion(companion) = self.rigs[index] else {
            return Ok(());
        };
        let set = weapon
            .and_then(|item| motion::weapon_set(rom, item))
            .unwrap_or(0);
        if self.companion_sets.get(companion).copied().unwrap_or(0) == set {
            return Ok(());
        }
        let pack = motion::attack_pack(set);
        let Some(bytes) = motion::hero_pack(rom, &pack)? else {
            crate::app::status(&format!(
                "battle motion: companion {member}: the ROM has no {pack}"
            ));
            return Ok(());
        };
        self.runtime.companion_package(companion, &bytes)?;
        let Some(packs) = self.companion_packs.get_mut(companion) else {
            return Ok(());
        };
        packs.push(bytes);
        self.companion_sets[companion] = set;
        self.spans[index] =
            motion::motion_spans(&packs.iter().map(Vec::as_slice).collect::<Vec<&[u8]>>());
        crate::app::status(&format!(
            "battle motion: companion {member} set {set} ({pack})"
        ));
        Ok(())
    }

    /// Adds one companion (`rank >= 1`) as the party's `rank`th fighter: its assembled rig
    /// (`AnimatedScene::add_companion`, the hero's own parts and recolours), the hero's battle
    /// motion sets and its arrays' entry in party order.
    fn add_companion(&mut self, rom: &[u8], rank: usize, look: &HeroLook) -> Result<()> {
        let files = Rom::parse(rom).context("parsing the ROM")?;
        let companion = self
            .runtime
            .add_companion(look, |path| dq9_formats::map::rom_file(&files, path))
            .with_context(|| format!("companion {rank}: model"))?;
        let instance = self
            .runtime
            .companion_instance(companion)
            .with_context(|| format!("companion {rank}: no polygons"))?;
        // The hero's own battle packs, per member: reactions (`mp0200b`: `damage`, `death`,
        // `guard`, `escape`), the blows bare-handed (`mp0200be`; a weapon's set loads through
        // [`BattleScene::set_member_weapon`]) and casting (`mp0200bm`).
        let mut packs: Vec<Vec<u8>> = Vec::new();
        for pack in [
            "mp0200b.chr".to_owned(),
            motion::attack_pack(0),
            "mp0200bm.chr".to_owned(),
        ] {
            match motion::hero_pack(rom, &pack) {
                Ok(Some(bytes)) => {
                    if let Err(e) = self.runtime.companion_package(companion, &bytes) {
                        crate::app::status(&format!(
                            "battle motion: companion {rank} {pack}: {e:#}"
                        ));
                    }
                    packs.push(bytes);
                }
                Ok(None) => crate::app::status(&format!(
                    "battle motion: the ROM has no {pack} for companion {rank}"
                )),
                Err(e) => {
                    crate::app::status(&format!("battle motion: companion {rank} {pack}: {e:#}"))
                }
            }
        }
        let spans = motion::motion_spans(&packs.iter().map(Vec::as_slice).collect::<Vec<&[u8]>>());
        // The initial place: `set_party` re-places the whole party for the final count.
        let slot = party_slots(rank + 1).get(rank).copied().unwrap_or(0);
        let position = grid_position(slot) + Vec3::Y * FIGHTER_HEIGHT;
        self.fighters.insert(
            rank,
            PlacedFighter {
                fighter: Fighter::party(rank),
                number: None,
                kind: None,
                position,
                heading: PI,
                alive: true,
            },
        );
        self.instances.insert(rank, instance);
        self.rigs.insert(rank, Rig::Companion(companion));
        self.heights.insert(rank, PARTY_HEIGHT);
        self.widths.insert(rank, PARTY_WIDTH);
        self.spans.insert(rank, spans);
        self.bacts.insert(rank, None);
        self.timelines.insert(rank, None);
        if self.companion_packs.len() <= companion {
            self.companion_packs.resize(companion + 1, Vec::new());
            self.companion_sets.resize(companion + 1, 0);
        }
        self.companion_packs[companion] = packs;
        Ok(())
    }
}
