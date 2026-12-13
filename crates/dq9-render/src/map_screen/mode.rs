//! The map screen's draw modes (`docs/re/minimap.md` § 4.2, § 4.3): which of the original's
//! per-frame draws a map uses and what each does to the picture and the dots.
//!
//! The mode (`+0x14` of the map-screen object) is chosen by the loader. The field's mode-0
//! loader (`0x02021578`, step 2) reads the map record's kind (`+0xc` bits 0..3): kind 0 → mode 3,
//! kind 7 → mode 1, every other kind → mode 0. The per-frame dispatch is `0x020235d8`
//! (`func_020235c8`) and the sub-BG0 scroll registers are written every field frame by
//! `0x02027448` (`func_02027438`, called from `ov_017::0218b688`):
//!
//! | mode | draw | picture on sub BG0 | `BG0HOFS`, `BG0VOFS` |
//! |---|---|---|---|
//! | 0 | `0x02024528` | scrolls with the leader ([`follow`](super::follow)) | `scroll mod 8 + (128, 32)` |
//! | 1 | `0x02024e88` | once, at the `0x68` entry's tile (0, 0): no corner, no scroll | `(0, 0)` |
//! | 3 | `0x0202556c` | at tile `(entry x, corner z + entry z − pan/8 + 16)`: vertical pan only | `(0, pan mod 8 + 32)` |
//!
//! Mode 1 therefore keeps the picture at the screen's top-left and the dots on their picture
//! pixels; mode 3 does the same horizontally and pans vertically by [`pan_step`].
//!
//! Every pixel the original derives from a position is `ffix(fx32 product / 4096.0)`: the fixed
//! multiplication `position × scale` with its `+0x800` rounding, then a float conversion that
//! **truncates** toward zero (`0x0200c5fc`). [`object_pixel`] is that; the mode-0 path of the port
//! (`project`) rounds instead and stays as it was.

use super::{ANCHOR, Content, Frame, follow, project};

/// Fixed-point fraction bits of the game's `fx32` (`FX_Div`, `0x020c2c04`).
const FX_ONE: i32 = 0x1000;

/// Mode 3's pan keeps the leader at most this many pixels below the screen's anchor row
/// (`0x0202556c`: `cmp r7, #0x1e`, `sub r0, sb, #0x1e`).
pub const PAN_BELOW: i32 = 30;
/// … and at most this many above it (`0x37`).
pub const PAN_ABOVE: i32 = 55;
/// A picture whose top tile row sits this far under the corner is at its rest position
/// (`adds r1, r1, #0xe`, `0x02025768`): every kind-0 layout is 224 pixels tall with its corner
/// at tile row −14, so the rest has the picture 16 pixels above the screen, centred.
pub const PAN_REST_ROWS: i32 = 14;

/// One of the original's per-frame map-screen draws.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mode {
    /// Mode 0 (`0x02024528`): the picture follows the leader past a dead zone.
    Scroll,
    /// Mode 1 (`0x02024e88`): the picture stays at the screen's top-left.
    Fixed,
    /// Mode 3 (`0x0202556c`): the picture stays at the left and pans vertically.
    Pan,
}

impl Mode {
    /// The draw mode the mode-0 loader picks for a map kind (`0x02021578`, step 2).
    pub const fn of_kind(kind: u8) -> Self {
        match kind & 0xf {
            0 => Self::Pan,
            7 => Self::Fixed,
            _ => Self::Scroll,
        }
    }
}

/// A position or distance in the game's `fx32` (12 fraction bits) from the port's `f32`.
pub fn fx(value: f32) -> i32 {
    (value * FX_ONE as f32).round() as i32
}

/// The layout's scale as the `0x69` handler stores it (`0x0201f610`: `ffix(scale × 4096.0)`).
pub fn scale_fx(scale: f32) -> i32 {
    (scale * FX_ONE as f32) as i32
}

/// `FX_Div(a, b)` (`0x020c2c04`): `(a << 12) / b` on the 64/32 divider, truncated toward zero.
fn fx_div(a: i32, b: i32) -> i32 {
    (i64::from(a) << 12).checked_div(i64::from(b)).unwrap_or(0) as i32
}

/// A map position in screen pixels: `ffix((position × scale + 0x800) >> 12) / 4096.0)`
/// (`0x02025600`..`0x02025628`). The result is truncated toward zero.
pub fn object_pixel(position: i32, scale: i32) -> i32 {
    let product = ((i64::from(position) * i64::from(scale) + 0x800) >> 12) as i32;
    (product as f32 / FX_ONE as f32) as i32
}

/// The tile row of a pixel row as the original computes it (`0x02025728`): floor division by 8,
/// except that a negative multiple of 8 is one row lower.
fn tile_row(pixel: i32) -> i32 {
    let bias = ((pixel >> 2) as u32 >> 29) as i32;
    if pixel < 0 {
        ((pixel + bias) >> 3) - 1
    } else {
        (pixel + bias) >> 3
    }
}

/// Mode 3's pan at load: the leader's z through `0x0202445c`'s mode-3 branch. `leader_z` and the
/// result are `fx32` world units, `scale` the layout's [`scale_fx`].
///
/// A leader between `−55/scale` and `30/scale` starts at 0, one further south at
/// `z − 30/scale`; one further north gets `−z − 55/scale` — the code's sign, positive (`rsb r0,
/// r0, #0`, `0x020244dc`), which the first [`pan_step`] replaces.
pub fn pan_seed(leader_z: i32, scale: i32) -> i32 {
    let above = fx_div(0x37000, scale);
    let below = fx_div(0x1e000, scale);
    if leader_z < 0 {
        if leader_z < -above {
            -(above + leader_z)
        } else {
            0
        }
    } else if leader_z > below {
        leader_z - below
    } else {
        0
    }
}

/// The pan after one frame of mode 3 (`0x0202556c`, from `0x0202562c` on). `pan` and `leader_z`
/// are `fx32` world units, `scale` the layout's [`scale_fx`] and `corner_row` its corner's tile
/// row (`+0x1c`).
///
/// In pixels (`P` the pan, `Z` the leader, both `ffix(× scale)`):
///
/// 1. The dead zone: `Z − P > 30` moves the pan by `Z − P − 30`, `P − Z > 55` by `55 − (P − Z)`
///    (`0x02025690`..`0x020256d8`).
/// 2. A pan that changed sign goes to 0 (`0x020256e4`: `old × new < 0`).
/// 3. Unless the picture is at its rest (`corner_row − tile_row(P) + 14 == 0` and `P mod 8 == 0`,
///    `0x02025760`..`0x0202577c`), the pan is set to follow the leader at the zone's edge, from
///    the **previous** frame's `Z − P`: a leader below the pan puts the pan at `Z − 30`, one above
///    it at `Z + 55` (`0x02025780`..`0x020257b8`). The dead zone therefore holds only at the rest
///    position; anywhere else the pan tracks the leader every frame.
pub fn pan_step(pan: i32, leader_z: i32, scale: i32, corner_row: i32) -> i32 {
    let leader = object_pixel(leader_z, scale);
    let before = object_pixel(pan, scale);
    let below = leader - before;
    let above = before - leader;
    let mut next = pan;
    if below > PAN_BELOW {
        next = pan + fx_div((below - PAN_BELOW) * FX_ONE, scale);
    } else if above > PAN_ABOVE {
        next = pan - fx_div((above - PAN_ABOVE) * FX_ONE, scale);
    }
    if (i64::from(pan) * i64::from(next) + 0x800) >> 12 < 0 {
        next = 0;
    }
    let row = object_pixel(next, scale);
    let at_rest = corner_row - tile_row(row) + PAN_REST_ROWS == 0 && row % 8 == 0;
    if !at_rest {
        if below > 0 {
            next = fx_div((leader - PAN_BELOW) * FX_ONE, scale);
        } else if above > 0 {
            next = fx_div((leader + PAN_ABOVE) * FX_ONE, scale);
        }
    }
    next
}

/// The map screen's state across frames: the mode's own scroll or pan, advanced once per field
/// frame and turned into a [`Frame`].
#[derive(Debug, Clone, PartialEq)]
pub struct View {
    mode: Mode,
    /// Mode 0: the scroll in picture pixels ([`follow`]).
    scroll: (f32, f32),
    /// Mode 3: the pan in `fx32` world units, the leader's z through the layout's scale.
    pan: i32,
}

impl View {
    /// The view at map load for `leader` (map position `x, z`): mode 0 starts with the leader on
    /// the anchor (`0x0202445c`), mode 3 at [`pan_seed`], mode 1 has no state.
    pub fn new(mode: Mode, content: &Content, leader: (f32, f32)) -> Self {
        let pan = match mode {
            Mode::Pan => pan_seed(fx(leader.1), scale_fx(content.scale)),
            _ => 0,
        };
        Self {
            mode,
            scroll: project(leader, content.scale, content.corner),
            pan,
        }
    }

    /// The mode this view draws.
    pub fn mode(&self) -> Mode {
        self.mode
    }

    /// Mode 3's pan in `fx32` world units (0 in the other modes).
    pub fn pan(&self) -> i32 {
        self.pan
    }

    /// Mode 0's scroll in picture pixels; the other modes have none.
    pub fn scroll(&self) -> Option<(f32, f32)> {
        (self.mode == Mode::Scroll).then_some(self.scroll)
    }

    /// One field frame with the leader at `leader`.
    pub fn step(&mut self, content: &Content, leader: (f32, f32)) {
        match self.mode {
            Mode::Scroll => {
                let at = project(leader, content.scale, content.corner);
                self.scroll = follow(self.scroll, at);
            }
            Mode::Fixed => {}
            Mode::Pan => {
                self.pan = pan_step(
                    self.pan,
                    fx(leader.1),
                    scale_fx(content.scale),
                    content.corner.1 as i32,
                );
            }
        }
    }

    /// The pan in screen pixels (`+0x48` of the map-screen object: `ffix(pan × scale)`).
    fn pan_pixels(&self, content: &Content) -> i32 {
        object_pixel(self.pan, scale_fx(content.scale))
    }

    /// The frame for the party at `party` (map positions `x, z`), hero first.
    pub fn frame(&self, content: &Content, party: &[(f32, f32)]) -> Frame {
        let scale = scale_fx(content.scale);
        let corner = (content.corner.0 * 8.0, content.corner.1 * 8.0);
        match self.mode {
            Mode::Scroll => Frame::new(content, party, Some(self.scroll)),
            Mode::Fixed => Frame::assemble(content, party, (0.0, 0.0), |(x, z)| {
                (
                    object_pixel(fx(x), scale) as f32 - corner.0,
                    object_pixel(fx(z), scale) as f32 - corner.1,
                )
            }),
            Mode::Pan => {
                // The picture's row is `8 × (corner row + 16 − pan row) − (pan mod 8 + 32)`
                // (`0x0202556c` blit, `0x02027448` VOFS): `8 × corner + 96 − pan`.
                let pan = self.pan_pixels(content) as f32;
                let top = corner.1 + ANCHOR.1 - pan;
                Frame::assemble(content, party, (0.0, top), |(x, z)| {
                    (
                        object_pixel(fx(x), scale) as f32 - corner.0,
                        object_pixel(fx(z), scale) as f32 - pan + ANCHOR.1,
                    )
                })
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::map_screen::Image;

    /// A kind-0 layout's numbers: a 256×224 picture, scale 1, corner (−16, −14).
    fn field() -> Content {
        Content {
            picture: Image {
                width: 256,
                height: 224,
                rgba: vec![0; 256 * 224 * 4],
            },
            backdrop: None,
            sprites: Image {
                width: 256,
                height: 32,
                rgba: vec![0; 256 * 32 * 4],
            },
            strip: (64, 16),
            scale: 1.0,
            corner: (-16.0, -14.0),
            marks: Vec::new(),
            tab: None,
        }
    }

    #[test]
    fn the_kind_picks_the_draw_mode() {
        // `0x02021578`: kind 0 → 3, kind 7 → 1, every other kind 0; the kind is the low nibble.
        assert_eq!(Mode::of_kind(0), Mode::Pan);
        assert_eq!(Mode::of_kind(7), Mode::Fixed);
        assert_eq!(Mode::of_kind(0x17), Mode::Fixed);
        for kind in [1, 2, 3, 4, 5, 6, 8, 15] {
            assert_eq!(Mode::of_kind(kind), Mode::Scroll, "{kind}");
        }
    }

    #[test]
    fn a_pixel_truncates_toward_zero() {
        let one = scale_fx(1.0);
        assert_eq!(object_pixel(fx(10.9), one), 10);
        assert_eq!(object_pixel(fx(-10.9), one), -10);
        // The scale is stored truncated: 0.666 × 4096 = 2727.9 → 2727.
        assert_eq!(scale_fx(0.666), 2727);
        assert_eq!(object_pixel(fx(100.0), scale_fx(3.2)), 319);
    }

    #[test]
    fn the_pan_starts_at_the_zones_edge() {
        let one = scale_fx(1.0);
        // Between −55 and 30 pixels: 0. South of it: the leader less 30. North of it: the
        // code's positive `−z − 55` (`0x020244dc`).
        for z in [-55.0, -1.0, 0.0, 30.0] {
            assert_eq!(pan_seed(fx(z), one), 0, "{z}");
        }
        assert_eq!(pan_seed(fx(100.0), one), fx(70.0));
        assert_eq!(pan_seed(fx(-100.0), one), fx(45.0));
        // At scale 2 the 30 pixels are 15 world units.
        assert_eq!(pan_seed(fx(100.0), scale_fx(2.0)), fx(85.0));
    }

    #[test]
    fn the_rest_holds_the_pan_inside_the_zone() {
        let one = scale_fx(1.0);
        for z in [-55.0, -20.0, 0.0, 29.0, 30.0] {
            assert_eq!(pan_step(0, fx(z), one, -14), 0, "{z}");
        }
        // One pixel past it the pan follows: the leader 30 pixels below the anchor.
        assert_eq!(pan_step(0, fx(31.0), one, -14), fx(1.0));
        assert_eq!(pan_step(0, fx(-56.0), one, -14), fx(-1.0));
    }

    #[test]
    fn away_from_the_rest_the_pan_tracks_the_leader() {
        let one = scale_fx(1.0);
        // The pan at 70 with the leader at 100: Z − P = 30, so the pan stays at Z − 30; a leader
        // moving up by 5 *drags the pan with it* (no dead zone off the rest, `0x02025780`).
        assert_eq!(pan_step(fx(70.0), fx(100.0), one, -14), fx(70.0));
        assert_eq!(pan_step(fx(70.0), fx(95.0), one, -14), fx(65.0));
        assert_eq!(pan_step(fx(70.0), fx(105.0), one, -14), fx(75.0));
        // Above the pan it keeps the leader 55 above the anchor.
        assert_eq!(pan_step(fx(-45.0), fx(-100.0), one, -14), fx(-45.0));
        assert_eq!(pan_step(fx(-45.0), fx(-95.0), one, -14), fx(-40.0));
        // A corner that is not the 224-pixel layouts' has no rest at 0: the pan follows at once.
        assert_eq!(pan_step(0, fx(10.0), one, -12), fx(-20.0));
    }

    #[test]
    fn walking_back_into_the_zone_recentres_the_picture() {
        let one = scale_fx(1.0);
        // Down to 100, then back up one pixel a frame: the pan follows to 0 and holds there
        // (`P mod 8 == 0` and the row is the rest's), then the zone holds the picture again.
        let mut pan = pan_seed(fx(100.0), one);
        pan = pan_step(pan, fx(100.0), one, -14);
        assert_eq!(pan, fx(70.0));
        for z in (20..100).rev() {
            pan = pan_step(pan, fx(z as f32), one, -14);
        }
        assert_eq!(pan, 0);
        assert_eq!(pan_step(pan, fx(-40.0), one, -14), 0);
    }

    #[test]
    fn a_pan_that_changes_sign_goes_to_zero() {
        let one = scale_fx(1.0);
        // The pan 20 with the leader at −100: step 1 gives −45, step 2 clamps it to 0 and the
        // rest holds it there for the frame (`0x020256e4`); the next frame follows.
        assert_eq!(pan_step(fx(20.0), fx(-100.0), one, -14), 0);
        assert_eq!(pan_step(0, fx(-100.0), one, -14), fx(-45.0));
    }

    #[test]
    fn mode_3_puts_the_leader_30_pixels_below_the_anchor() {
        let content = field();
        let mut view = View::new(Mode::Pan, &content, (0.0, 100.0));
        view.step(&content, (0.0, 100.0));
        let frame = view.frame(&content, &[(0.0, 100.0), (20.5, 90.9)]);
        // Pan 70: the picture's top is 8 × −14 + 96 − 70 = −86 and the leader's dot centred on
        // (128, 126); the second member's x and z truncate (20 and 90).
        assert_eq!(frame.picture_offset, (0.0, -86.0));
        assert_eq!(frame.sprites[1].dst, [124.0, 122.0, 8.0, 8.0]);
        assert_eq!(
            frame.sprites[3].dst,
            [(20 + 128 - 4) as f32, (90 - 70 + 96 - 4) as f32, 8.0, 8.0]
        );
    }

    #[test]
    fn mode_3_at_rest_centres_the_picture() {
        let content = field();
        let view = View::new(Mode::Pan, &content, (10.0, 10.0));
        let frame = view.frame(&content, &[(10.0, 10.0)]);
        assert_eq!(frame.picture_offset, (0.0, -16.0));
        assert_eq!(
            frame.sprites[1].dst,
            [(10 + 128 - 4) as f32, (10 + 96 - 4) as f32, 8.0, 8.0]
        );
    }

    #[test]
    fn mode_1_keeps_the_picture_and_truncates_the_dots() {
        let mut content = field();
        content.corner = (-16.0, -12.0);
        let mut view = View::new(Mode::Fixed, &content, (0.0, 0.0));
        view.step(&content, (50.0, 50.0));
        let frame = view.frame(&content, &[(-3.9, 7.9)]);
        assert_eq!(frame.picture_offset, (0.0, 0.0));
        // (−3 + 128, 7 + 96) centred: 4 up and left.
        assert_eq!(frame.sprites[1].dst, [121.0, 99.0, 8.0, 8.0]);
    }

    #[test]
    fn mode_0_is_the_existing_scroll() {
        let content = field();
        let leader = (30.0, 40.0);
        let mut view = View::new(Mode::Scroll, &content, leader);
        let at = project(leader, content.scale, content.corner);
        assert_eq!(view.scroll(), Some(at));
        assert_eq!(
            view.frame(&content, &[leader]),
            Frame::new(&content, &[leader], Some(at))
        );
        view.step(&content, (leader.0 + 40.0, leader.1));
        assert_eq!(view.scroll(), Some((at.0 + 10.0, at.1)));
    }
}
