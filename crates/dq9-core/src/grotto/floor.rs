//! Grotto floor map generator: the translation of `src/Grotto/Main/FloorMapGenerator.cpp`
//! and `FloorMap.cpp` (`docs/re/grotto.md`).
//!
//! Deterministic from the map seed, the 1-based floor number and the floor dimensions: the
//! generator seeds the C library generator with `seed + floor`, partitions the interior,
//! carves rooms, reshapes them, connects rooms through S/Z corridors, places the stairs and
//! (from B3F) the chests, then computes the adjacency bytes.
//!
//! port: 0x0208fe78, 0x0208fee0, 0x0208ff6c, 0x02090410, 0x02090454, 0x0209061c,
//! 0x0209077c, 0x02090870, 0x02090884, 0x0209097c, 0x02090b9c, 0x02091458, 0x0209163c,
//! 0x02091bd0, 0x02092174, 0x0209230c, 0x020925c8, 0x02092624, 0x02092654, 0x0209268c,
//! 0x020926c8, 0x0209278c, 0x0209292c, 0x02092944, 0x02092960

use crate::battle::CRand;

/// Grid side of a floor buffer (tiles and adjacency are always 16 × 16 words).
pub const GRID: usize = 16;
/// Bytes of a floor's tile grid and adjacency grid (`16 << 4`).
pub const TILES: usize = GRID * GRID;

/// Tile values (`FloorMapGenerator.cpp`).
pub const TILE_FLOOR: u8 = 0;
pub const TILE_VOID: u8 = 1;
pub const TILE_CORRIDOR: u8 = 2;
pub const TILE_BOUNDARY_VOID: u8 = 3;
pub const TILE_STAIRS_UP: u8 = 4;
pub const TILE_STAIRS_DOWN: u8 = 5;
pub const TILE_CHEST: u8 = 6;
pub const TILE_JOIN: u8 = 8;

/// A tile coordinate (`GrottoTilePoint`, `char x, y`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct TilePoint {
    pub x: u8,
    pub y: u8,
}

/// One generated floor (`FloorMap`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FloorMap {
    pub width: u8,
    pub height: u8,
    /// 16 × 16 tiles, `tiles[(y << 4) + x]`; cells outside `width × height` stay void.
    pub tiles: [u8; TILES],
    /// 16 × 16 adjacency bytes, `adjacency[(y << 4) + x]`.
    pub adjacency: [u8; TILES],
    pub stairs_up: TilePoint,
    pub stairs_down: TilePoint,
    /// Chests in generation order (`FloorMap.chests`, `chest_count` of them).
    pub chests: Vec<TilePoint>,
    pub chest_count: u8,
}

impl FloorMap {
    /// The tile at `(x, y)`, or [`TILE_VOID`] outside the 16 × 16 grid.
    pub fn tile(&self, x: u8, y: u8) -> u8 {
        if usize::from(x) < GRID && usize::from(y) < GRID {
            self.tiles[usize::from(y) * GRID + usize::from(x)]
        } else {
            TILE_VOID
        }
    }

    /// The adjacency byte at `(x, y)`, or `0xff` outside the 16 × 16 grid.
    pub fn adjacency_at(&self, x: u8, y: u8) -> u8 {
        if usize::from(x) < GRID && usize::from(y) < GRID {
            self.adjacency[usize::from(y) * GRID + usize::from(x)]
        } else {
            0xff
        }
    }
}

/// Floor width and height from the seed and 1-based floor number
/// (`CalculateAndStoreFloorWidth`/`Height`, `GetMapDimensionFromRange`).
///
/// Floors 1–4 use 10–14, 5–8 use 12–15, 9–12 use 14–16 and 13–16 are 16 × 16; the draw is
/// `min + (seed + floor) % (max − min + 1)` with no RNG.
pub fn floor_dimensions(seed: u16, floor: u8) -> (u8, u8) {
    let (min, max) = match floor {
        0..=4 => (10u8, 14u8),
        5..=8 => (12, 15),
        9..=12 => (14, 16),
        _ => (16, 16),
    };
    let side = if min == max {
        min
    } else {
        let span = u32::from(max - min) + 1;
        min + ((u32::from(seed) + u32::from(floor)) % span) as u8
    };
    (side, side)
}

/// Generates one floor of size `width × height` (8 to 16) for `seed` and 1-based `floor`.
///
/// Returns `None` when the dimensions are outside 8..=16 (`FloorMap::Initialize` refuses
/// them). The map's adjacency bytes are computed (`ComputeAdjacencyData`).
pub fn generate_floor(seed: u16, floor: u8, width: u8, height: u8) -> Option<FloorMap> {
    if !(8..=16).contains(&width) || !(8..=16).contains(&height) {
        return None;
    }
    let map = FloorMap {
        width,
        height,
        tiles: [TILE_VOID; TILES],
        adjacency: [0xff; TILES],
        stairs_up: TilePoint::default(),
        stairs_down: TilePoint::default(),
        chests: Vec::new(),
        chest_count: 0,
    };
    let rng_seed = u32::from(seed) + u32::from(floor);
    let mut generator = Generator {
        map,
        rng: CRand::new(rng_seed),
        floor,
        partition_rects: [PartitionRect::default(); 16],
        boundaries: [BoundaryRect::default(); 16],
        rooms: [Room::default(); 16],
        partition_rect_count: 1,
        boundary_count: 0,
        room_count: 0,
        main_room_assigned: false,
    };
    generator.calculate();
    Some(generator.map)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
struct Rect {
    left: i32,
    top: i32,
    right: i32,
    bottom: i32,
}

impl Rect {
    fn height(self) -> i32 {
        self.bottom - self.top + 1
    }

    fn width(self) -> i32 {
        self.right - self.left + 1
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
struct PartitionRect {
    bounds: Rect,
    cut_x: bool,
    cut_y: bool,
    room: Option<usize>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
enum CutType {
    #[default]
    Horizontal,
    Vertical,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
struct BoundaryRect {
    bounds: Rect,
    left_or_top: usize,
    right_or_bottom: usize,
    cut_type: CutType,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
struct Room {
    bounds: Rect,
    join_points: [TilePoint; 8],
}

struct Generator {
    map: FloorMap,
    rng: CRand,
    floor: u8,
    partition_rects: [PartitionRect; 16],
    boundaries: [BoundaryRect; 16],
    rooms: [Room; 16],
    partition_rect_count: usize,
    boundary_count: usize,
    room_count: usize,
    main_room_assigned: bool,
}

impl Generator {
    fn get(&self, x: i32, y: i32) -> i32 {
        if x < 0 || y < 0 {
            -1
        } else if x >= GRID as i32 || y >= GRID as i32 {
            i32::from(TILE_VOID)
        } else {
            i32::from(self.map.tiles[(y as usize) * GRID + x as usize])
        }
    }

    fn write(&mut self, x: i32, y: i32, value: u8) {
        // `FloorMap::WriteTile` only guards negative coordinates; every reachable call stays
        // inside the 16 x 16 buffer.
        if x >= 0 && y >= 0 && x < GRID as i32 && y < GRID as i32 {
            self.map.tiles[(y as usize) * GRID + x as usize] = value;
        }
    }

    fn write_rectangle(&mut self, left: i32, top: i32, width: i32, height: i32, value: u8) {
        if left < 0 || top < 0 || width < 1 || height < 1 {
            return;
        }
        for y in 0..height {
            for x in 0..width {
                self.write(left + x, top + y, value);
            }
        }
    }

    /// `FloorMapGenerator::RandRange` (`0x02092624`): `min + rand() % (max - min + 1)`,
    /// returning `min` without drawing when `min == max`. A span of zero (one impossible
    /// range from `RoutineC`'s width-3 branch) consumes the draw and returns `min`, as the
    /// reference tool does.
    fn rand_range(&mut self, min: i32, max: i32) -> i32 {
        if min == max {
            return min;
        }
        let draw = self.rng.rand() as i32;
        let span = max.wrapping_sub(min).wrapping_add(1);
        if span == 0 {
            return min;
        }
        min.wrapping_add(draw % span)
    }

    /// `FloorMap::ComputeSingleAdjacencyDataPoint` (`0x0209278c`).
    fn adjacency_point(&self, x: i32, y: i32, out: u8) -> u8 {
        let this_tile = self.get(x, y);
        if this_tile == 1 || this_tile == 3 {
            return 0xff;
        }
        if this_tile != 0 && this_tile != 2 && (this_tile as u8).wrapping_sub(4) > 4 {
            return out;
        }
        let void = |value: i32| value == 1 || value == 3;
        let nw = void(self.get(x - 1, y - 1));
        let n = void(self.get(x, y - 1));
        let ne = void(self.get(x + 1, y - 1));
        let e = void(self.get(x + 1, y));
        let se = void(self.get(x + 1, y + 1));
        let s = void(self.get(x, y + 1));
        let sw = void(self.get(x - 1, y + 1));
        let w = void(self.get(x - 1, y));
        let mut result = 0u8;
        if nw || n || w {
            result |= 0x80;
        }
        if n {
            result |= 0x40;
        }
        if ne || n || e {
            result |= 0x20;
        }
        if e {
            result |= 0x10;
        }
        if se || e || s {
            result |= 0x08;
        }
        if s {
            result |= 0x04;
        }
        if sw || s || w {
            result |= 0x02;
        }
        if w {
            result |= 0x01;
        }
        result
    }

    /// `FloorMap::ComputeAdjacencyData` (`0x020926c8`).
    fn compute_adjacency_data(&mut self) {
        for y in 1..15 {
            for x in 1..15 {
                let index = y * GRID + x;
                let previous = self.map.adjacency[index];
                let value = self.adjacency_point(x as i32, y as i32, previous);
                self.map.adjacency[index] = value;
            }
        }
        for y in 0..usize::from(self.map.height) {
            self.map.adjacency[y * GRID] = 0xff;
            self.map.adjacency[y * GRID + usize::from(self.map.width) - 1] = 0xff;
        }
        for x in 0..usize::from(self.map.width) {
            self.map.adjacency[x] = 0xff;
            self.map.adjacency[(usize::from(self.map.height) - 1) * GRID + x] = 0xff;
        }
    }

    /// `FloorMapGenerator::Calculate` (`0x02090454`).
    fn calculate(&mut self) {
        let width = i32::from(self.map.width);
        let height = i32::from(self.map.height);
        self.partition_rects[0] = PartitionRect {
            bounds: Rect {
                left: 1,
                top: 1,
                right: width - 2,
                bottom: height - 2,
            },
            cut_x: false,
            cut_y: false,
            room: None,
        };
        self.routine_f(0);
        for index in 0..self.partition_rect_count {
            let room_idx = self.room_count;
            if self.routine_c(index, room_idx) {
                self.room_count += 1;
            }
        }
        for index in 0..self.partition_rect_count {
            self.reshape_room(index);
        }
        for index in 0..self.boundary_count {
            let boundary = self.boundaries[index];
            self.routine_g(&boundary);
        }
        for rx in 0..self.map.width as i32 {
            self.write(rx, 0, TILE_VOID);
            self.write(rx, self.map.height as i32 - 1, TILE_VOID);
        }
        for ry in 0..self.map.height as i32 {
            self.write(0, ry, TILE_VOID);
            self.write(self.map.width as i32 - 1, ry, TILE_VOID);
        }
        self.routine_j();
        if self.floor > 2 {
            self.routine_k();
        } else {
            self.map.chest_count = 0;
        }
        self.compute_adjacency_data();
    }

    /// `FloorMapGenerator::RoutineF` (`0x0209061c`).
    fn routine_f(&mut self, part_idx: usize) {
        if self.partition_rect_count >= 15 {
            return;
        }
        let new_idx = self.partition_rect_count;
        let boundary_idx = self.boundary_count;
        let part = self.partition_rects[part_idx];
        let split = if part.cut_y {
            self.routine_a(part_idx, new_idx, boundary_idx)
        } else if part.cut_x || self.rand_range(0, 1) != 0 {
            self.routine_e(part_idx, new_idx, boundary_idx)
        } else {
            self.routine_a(part_idx, new_idx, boundary_idx)
        };
        if !split {
            return;
        }
        let next_idx = self.partition_rect_count;
        self.partition_rect_count += 1;
        self.boundary_count += 1;
        if self.rand_range(0, 1) != 0 {
            self.routine_f(part_idx);
            self.routine_f(next_idx);
        } else {
            self.routine_f(next_idx);
            self.routine_f(part_idx);
        }
    }

    /// `FloorMapGenerator::RoutineE` (`0x0209077c`, vertical cut).
    fn routine_e(&mut self, old_idx: usize, new_idx: usize, boundary_idx: usize) -> bool {
        let old = self.partition_rects[old_idx];
        if old.bounds.width() < 7 || old.cut_y {
            return false;
        }
        let cut_pos =
            old.bounds.left + 3 + self.rand_range(0, old.bounds.right - old.bounds.left - 6);
        for ry in 0..old.bounds.height() {
            self.write(cut_pos, old.bounds.top + ry, TILE_BOUNDARY_VOID);
        }
        self.partition_rects[new_idx] = PartitionRect {
            bounds: Rect {
                left: cut_pos + 1,
                top: old.bounds.top,
                right: old.bounds.right,
                bottom: old.bounds.bottom,
            },
            cut_x: false,
            cut_y: false,
            room: None,
        };
        let mut updated = self.partition_rects[old_idx];
        updated.bounds.right = cut_pos - 1;
        updated.cut_y = true;
        self.partition_rects[old_idx] = updated;
        self.boundaries[boundary_idx] = BoundaryRect {
            bounds: Rect {
                left: cut_pos,
                top: old.bounds.top,
                right: cut_pos,
                bottom: old.bounds.bottom,
            },
            left_or_top: old_idx,
            right_or_bottom: new_idx,
            cut_type: CutType::Vertical,
        };
        true
    }

    /// `FloorMapGenerator::RoutineA` (`0x02090884`, horizontal cut).
    fn routine_a(&mut self, old_idx: usize, new_idx: usize, boundary_idx: usize) -> bool {
        let old = self.partition_rects[old_idx];
        if old.bounds.height() < 7 || old.cut_x {
            return false;
        }
        let cut_pos = old.bounds.top + 3 + self.rand_range(0, old.bounds.height() - 7);
        for rx in 0..old.bounds.width() {
            self.write(old.bounds.left + rx, cut_pos, TILE_BOUNDARY_VOID);
        }
        self.partition_rects[new_idx] = PartitionRect {
            bounds: Rect {
                left: old.bounds.left,
                top: cut_pos + 1,
                right: old.bounds.right,
                bottom: old.bounds.bottom,
            },
            cut_x: false,
            cut_y: false,
            room: None,
        };
        let mut updated = self.partition_rects[old_idx];
        updated.bounds.bottom = cut_pos - 1;
        updated.cut_x = true;
        self.partition_rects[old_idx] = updated;
        self.boundaries[boundary_idx] = BoundaryRect {
            bounds: Rect {
                left: old.bounds.left,
                top: cut_pos,
                right: old.bounds.right,
                bottom: cut_pos,
            },
            left_or_top: old_idx,
            right_or_bottom: new_idx,
            cut_type: CutType::Horizontal,
        };
        true
    }

    /// `FloorMapGenerator::RoutineC` (`0x0209097c`).
    fn routine_c(&mut self, part_idx: usize, room_idx: usize) -> bool {
        let bounds = self.partition_rects[part_idx].bounds;
        let part_width = bounds.width();
        let part_height = bounds.height();
        if part_width < 3 || part_height < 3 {
            return false;
        }
        let (room_left, room_top) = if self.rand_range(0, 1) != 0 {
            let left = self.rand_range(bounds.left, bounds.left + part_width / 3);
            let top = self.rand_range(bounds.top, bounds.top + part_height / 3);
            (left, top)
        } else {
            let left = self.rand_range(bounds.left + 1, bounds.left + part_width / 3);
            let top = self.rand_range(bounds.top + 1, bounds.top + part_height / 3);
            (left, top)
        };
        let (room_right, room_bottom) = if self.rand_range(0, 1) != 0 {
            let right = self.rand_range(bounds.left + part_width / 3 * 2, bounds.right);
            let bottom = self.rand_range(bounds.top + part_height / 3 * 2, bounds.bottom);
            (right, bottom)
        } else {
            let right = self.rand_range(bounds.left + part_width / 3 * 2, bounds.right - 1);
            let bottom = self.rand_range(bounds.top + part_height / 3 * 2, bounds.bottom - 1);
            (right, bottom)
        };
        self.write_rectangle(
            room_left,
            room_top,
            room_right - room_left + 1,
            room_bottom - room_top + 1,
            0,
        );
        self.rooms[room_idx] = Room {
            bounds: Rect {
                left: room_left,
                top: room_top,
                right: room_right,
                bottom: room_bottom,
            },
            join_points: [TilePoint::default(); 8],
        };
        self.partition_rects[part_idx].room = Some(room_idx);
        self.routine_d(room_idx);
        true
    }

    /// `FloorMapGenerator::RoutineD` (`0x0209230c`).
    fn routine_d(&mut self, room_idx: usize) {
        let mut room = self.rooms[room_idx];
        let b = room.bounds;
        if b.left == 0 || b.top == 0 || b.right == 0 || b.bottom == 0 {
            return;
        }
        if b.width() < 5 {
            let x = self.rand_range(b.left, b.right);
            room.join_points[4].x = x as u8;
            room.join_points[4].y = b.top as u8;
            let x = self.rand_range(b.left, b.right);
            room.join_points[6].x = x as u8;
            room.join_points[6].y = b.bottom as u8;
            self.write(
                i32::from(room.join_points[4].x),
                i32::from(room.join_points[4].y),
                TILE_JOIN,
            );
            self.write(
                i32::from(room.join_points[6].x),
                i32::from(room.join_points[6].y),
                TILE_JOIN,
            );
        } else {
            let middle = b.left + b.width() / 2 - 1;
            let x = self.rand_range(b.left, middle);
            room.join_points[4].x = x as u8;
            room.join_points[4].y = b.top as u8;
            let x = self.rand_range(middle + 1, b.right);
            room.join_points[5].x = x as u8;
            room.join_points[5].y = b.top as u8;
            let x = self.rand_range(b.left, middle);
            room.join_points[6].x = x as u8;
            room.join_points[6].y = b.bottom as u8;
            let x = self.rand_range(middle + 1, b.right);
            room.join_points[7].x = x as u8;
            room.join_points[7].y = b.bottom as u8;
            for index in 4..=7 {
                let point = room.join_points[index];
                self.write(i32::from(point.x), i32::from(point.y), TILE_JOIN);
            }
        }
        if b.height() < 5 {
            let y = self.rand_range(b.top, b.bottom);
            room.join_points[0].x = b.left as u8;
            room.join_points[0].y = y as u8;
            let y = self.rand_range(b.top, b.bottom);
            room.join_points[2].x = b.right as u8;
            room.join_points[2].y = y as u8;
            self.write(
                i32::from(room.join_points[0].x),
                i32::from(room.join_points[0].y),
                TILE_JOIN,
            );
            self.write(
                i32::from(room.join_points[2].x),
                i32::from(room.join_points[2].y),
                TILE_JOIN,
            );
        } else {
            let middle = b.top + b.height() / 2 - 1;
            let y = self.rand_range(b.top, middle);
            room.join_points[0].x = b.left as u8;
            room.join_points[0].y = y as u8;
            let y = self.rand_range(middle + 1, b.bottom);
            room.join_points[1].x = b.left as u8;
            room.join_points[1].y = y as u8;
            let y = self.rand_range(b.top, middle);
            room.join_points[2].x = b.right as u8;
            room.join_points[2].y = y as u8;
            let y = self.rand_range(middle + 1, b.bottom);
            room.join_points[3].x = b.right as u8;
            room.join_points[3].y = y as u8;
            for index in 0..=3 {
                let point = room.join_points[index];
                self.write(i32::from(point.x), i32::from(point.y), TILE_JOIN);
            }
        }
        self.rooms[room_idx] = room;
    }

    /// `FloorMapGenerator::ReshapeRoom` (`0x02090b9c`).
    fn reshape_room(&mut self, part_idx: usize) {
        let part = self.partition_rects[part_idx];
        let Some(room_idx) = part.room else {
            return;
        };
        let bounds = self.rooms[room_idx].bounds;
        let half_width = bounds.width() / 2;
        let half_height = bounds.height() / 2;
        let (top_margin, bottom_margin, left_margin, right_margin) =
            if self.main_room_assigned || self.rand_range(0, 15) != 0 {
                (
                    bounds.top - part.bounds.top,
                    part.bounds.bottom - bounds.bottom,
                    bounds.left - part.bounds.left,
                    part.bounds.right - bounds.right,
                )
            } else {
                self.main_room_assigned = true;
                (
                    bounds.top - 1,
                    i32::from(self.map.height) - bounds.bottom - 1,
                    bounds.left - 1,
                    i32::from(self.map.width) - bounds.right - 1,
                )
            };

        let left = bounds.left;
        let right = bounds.right;
        let top = bounds.top;
        let bottom = bounds.bottom;

        // Top edge.
        for rx in left..=right {
            let top_tile = self.get(rx, top);
            if top_tile == 1 || top_tile == 3 {
                continue;
            }
            if self.rand_range(0, 1) != 0 {
                let yexpand = self.rand_range(0, top_margin) as u8;
                for ry in 0..yexpand {
                    let y = top - 1 - i32::from(ry);
                    if self.get(rx, y) != 8 {
                        self.write(rx, y, 0);
                    }
                }
            } else {
                if top_tile == 8 {
                    continue;
                }
                let outer = self.get(rx, top - 1);
                if outer == 1 || outer == 8 {
                    continue;
                }
                let yreduce = self.rand_range(0, half_height) as u8;
                for ry in 0..yreduce {
                    let y = top + i32::from(ry);
                    if self.get(rx, y) == 8 {
                        break;
                    }
                    if self.get(rx, y + 1) == 1 {
                        break;
                    }
                    if self.get(rx + 1, y) != 1 && self.get(rx + 1, y + 1) == 1 {
                        break;
                    }
                    if self.get(rx - 1, y) != 1 && self.get(rx - 1, y + 1) == 1 {
                        break;
                    }
                    self.write(rx, y, 1);
                }
            }
        }

        // Bottom edge.
        for rx in left..=right {
            let bottom_tile = self.get(rx, bottom);
            if bottom_tile == 1 || bottom_tile == 3 {
                continue;
            }
            if self.rand_range(0, 1) != 0 {
                let yexpand = self.rand_range(0, bottom_margin) as u8;
                for ry in 0..yexpand {
                    let y = bottom + 1 + i32::from(ry);
                    if self.get(rx, y) != 8 {
                        self.write(rx, y, 0);
                    }
                }
            } else {
                if bottom_tile == 8 {
                    continue;
                }
                let outer = self.get(rx, bottom + 1);
                if outer == 1 || outer == 8 {
                    continue;
                }
                let yreduce = self.rand_range(0, half_height) as u8;
                for ry in 0..yreduce {
                    let y = bottom - i32::from(ry);
                    if self.get(rx, y) == 8 {
                        break;
                    }
                    if self.get(rx, y - 1) == 1 {
                        break;
                    }
                    if self.get(rx + 1, y) != 1 && self.get(rx + 1, y - 1) == 1 {
                        break;
                    }
                    if self.get(rx - 1, y) != 1 && self.get(rx - 1, y - 1) == 1 {
                        break;
                    }
                    self.write(rx, y, 1);
                }
            }
        }

        // Left edge.
        for ry in top..=bottom {
            let edge_tile = self.get(left, ry);
            if edge_tile == 1 || edge_tile == 3 {
                continue;
            }
            if self.rand_range(0, 1) != 0 {
                let xexpand = self.rand_range(0, left_margin) as u8;
                for rx in 0..xexpand {
                    let x = left - 1 - i32::from(rx);
                    if self.get(x, ry) != 8 {
                        self.write(x, ry, 0);
                    }
                }
            } else {
                if edge_tile == 8 {
                    continue;
                }
                let outer = self.get(left - 1, ry);
                if outer == 1 || outer == 8 {
                    continue;
                }
                let xreduce = self.rand_range(0, half_width) as u8;
                for rx in 0..xreduce {
                    let x = left + i32::from(rx);
                    if self.get(x, ry) == 8 {
                        break;
                    }
                    if self.get(x + 1, ry) == 1 {
                        break;
                    }
                    if self.get(x, ry + 1) != 1 && self.get(x + 1, ry + 1) == 1 {
                        break;
                    }
                    if self.get(x, ry - 1) != 1 && self.get(x + 1, ry - 1) == 1 {
                        break;
                    }
                    self.write(x, ry, 1);
                }
            }
        }

        // Right edge (the `outer` probe uses `bounds.top + 1` as the x coordinate, as the
        // original does: `FloorMapGenerator.cpp` marks it a likely bug).
        for ry in top..=bottom {
            let edge_tile = self.get(right, ry);
            if edge_tile == 1 || edge_tile == 3 {
                continue;
            }
            if self.rand_range(0, 1) != 0 {
                let xexpand = self.rand_range(0, right_margin) as u8;
                for rx in 0..xexpand {
                    let x = right + 1 + i32::from(rx);
                    if self.get(x, ry) != 8 {
                        self.write(x, ry, 0);
                    }
                }
            } else {
                if edge_tile == 8 {
                    continue;
                }
                let outer = self.get(top + 1, ry);
                if outer == 1 || outer == 8 {
                    continue;
                }
                let xreduce = self.rand_range(0, half_width) as u8;
                for rx in 0..xreduce {
                    let x = right - i32::from(rx);
                    if self.get(x, ry) == 8 {
                        break;
                    }
                    if self.get(x - 1, ry) == 1 {
                        break;
                    }
                    if self.get(x, ry + 1) != 1 && self.get(x - 1, ry + 1) == 1 {
                        break;
                    }
                    if self.get(x, ry - 1) != 1 && self.get(x - 1, ry - 1) == 1 {
                        break;
                    }
                    self.write(x, ry, 1);
                }
            }
        }
    }

    /// `FloorMapGenerator::RoutineG` (`0x02091458`).
    fn routine_g(&mut self, boundary: &BoundaryRect) {
        let Some(room_a_idx) = self
            .partition_rects
            .get(boundary.left_or_top)
            .and_then(|part| part.room)
        else {
            return;
        };
        let Some(room_b_idx) = self
            .partition_rects
            .get(boundary.right_or_bottom)
            .and_then(|part| part.room)
        else {
            return;
        };
        match boundary.cut_type {
            CutType::Horizontal => {
                let top = self.rooms[room_a_idx];
                let bottom = self.rooms[room_b_idx];
                let extend = self.rand_range(0, 7) == 0;
                self.routine_h(top.join_points[6], bottom.join_points[4], boundary, extend);
                let extend = self.rand_range(0, 7) == 0;
                self.routine_h(top.join_points[7], bottom.join_points[4], boundary, extend);
                let extend = self.rand_range(0, 7) == 0;
                self.routine_h(top.join_points[6], bottom.join_points[5], boundary, extend);
                let extend = self.rand_range(0, 7) == 0;
                self.routine_h(top.join_points[7], bottom.join_points[5], boundary, extend);
            }
            CutType::Vertical => {
                let left = self.rooms[room_a_idx];
                let right = self.rooms[room_b_idx];
                let extend = self.rand_range(0, 7) == 0;
                self.routine_h(left.join_points[2], right.join_points[0], boundary, extend);
                let extend = self.rand_range(0, 7) == 0;
                self.routine_h(left.join_points[3], right.join_points[0], boundary, extend);
                let extend = self.rand_range(0, 7) == 0;
                self.routine_h(left.join_points[2], right.join_points[1], boundary, extend);
                let extend = self.rand_range(0, 7) == 0;
                self.routine_h(left.join_points[3], right.join_points[1], boundary, extend);
            }
        }
    }

    /// `FloorMapGenerator::RoutineH` (`0x0209163c`).
    fn routine_h(
        &mut self,
        p1: TilePoint,
        p2: TilePoint,
        boundary: &BoundaryRect,
        extend: bool,
    ) -> bool {
        if p1.x == 0 || p1.y == 0 || p2.x == 0 || p2.y == 0 {
            return false;
        }
        let x1 = i32::from(p1.x);
        let y1 = i32::from(p1.y);
        let x2 = i32::from(p2.x);
        let y2 = i32::from(p2.y);
        let b = boundary.bounds;
        match boundary.cut_type {
            CutType::Horizontal => {
                let top = b.top;
                let mut ry = y1 + 1;
                while ry < top + 1 {
                    self.write(x1, ry, TILE_CORRIDOR);
                    ry += 1;
                }
                let mut ry = y2 - 1;
                while ry > top {
                    self.write(x2, ry, TILE_CORRIDOR);
                    ry -= 1;
                }
                if x1 < x2 {
                    for rx in x1..=x2 {
                        self.write(rx, top, TILE_CORRIDOR);
                    }
                } else if x1 > x2 {
                    for rx in x2..=x1 {
                        self.write(rx, top, TILE_CORRIDOR);
                    }
                }
                if extend {
                    if x1 < x2 {
                        for limit in x2 + 1..GRID as i32 {
                            let tile = self.get(limit, top);
                            if tile == 1 || tile == 3 {
                                continue;
                            }
                            for rx in x2 + 1..limit {
                                self.write(rx, top, TILE_CORRIDOR);
                            }
                            break;
                        }
                        let mut limit = x1 - 1;
                        while limit >= 0 {
                            let tile = self.get(limit, top);
                            if tile == 1 || tile == 3 {
                                limit -= 1;
                                continue;
                            }
                            let mut rx = x1 - 1;
                            while rx > limit {
                                self.write(rx, top, TILE_CORRIDOR);
                                rx -= 1;
                            }
                            break;
                        }
                    } else {
                        for limit in x1 + 1..GRID as i32 {
                            let tile = self.get(limit, top);
                            if tile == 1 || tile == 3 {
                                continue;
                            }
                            for rx in x1 + 1..limit {
                                self.write(rx, top, TILE_CORRIDOR);
                            }
                            break;
                        }
                        let mut limit = x2 - 1;
                        while limit >= 0 {
                            let tile = self.get(limit, top);
                            if tile == 1 || tile == 3 {
                                limit -= 1;
                                continue;
                            }
                            let mut rx = x2 - 1;
                            while rx > limit {
                                self.write(rx, top, TILE_CORRIDOR);
                                rx -= 1;
                            }
                            break;
                        }
                    }
                }
            }
            CutType::Vertical => {
                let left = b.left;
                let mut rx = x1 + 1;
                while rx < left + 1 {
                    self.write(rx, y1, TILE_CORRIDOR);
                    rx += 1;
                }
                let mut rx = x2 - 1;
                while rx > left {
                    self.write(rx, y2, TILE_CORRIDOR);
                    rx -= 1;
                }
                if y1 < y2 {
                    for ry in y1..=y2 {
                        self.write(left, ry, TILE_CORRIDOR);
                    }
                } else if y1 > y2 {
                    for ry in y2..=y1 {
                        self.write(left, ry, TILE_CORRIDOR);
                    }
                }
                if extend {
                    if y1 < y2 {
                        for limit in y2 + 1..GRID as i32 {
                            let tile = self.get(left, limit);
                            if tile == 1 || tile == 3 {
                                continue;
                            }
                            for ry in y2 + 1..limit {
                                self.write(left, ry, TILE_CORRIDOR);
                            }
                            break;
                        }
                        let mut limit = y1 - 1;
                        while limit >= 0 {
                            let tile = self.get(left, limit);
                            if tile == 1 || tile == 3 {
                                limit -= 1;
                                continue;
                            }
                            let mut ry = y1 - 1;
                            while ry > limit {
                                self.write(left, ry, TILE_CORRIDOR);
                                ry -= 1;
                            }
                            break;
                        }
                    } else {
                        for limit in y1 + 1..GRID as i32 {
                            let tile = self.get(left, limit);
                            if tile == 1 || tile == 3 {
                                continue;
                            }
                            for ry in y1 + 1..limit {
                                self.write(left, ry, TILE_CORRIDOR);
                            }
                            break;
                        }
                        let mut limit = y2 - 1;
                        while limit >= 0 {
                            let tile = self.get(left, limit);
                            if tile == 1 || tile == 3 {
                                limit -= 1;
                                continue;
                            }
                            let mut ry = y2 - 1;
                            while ry > limit {
                                self.write(left, ry, TILE_CORRIDOR);
                                ry -= 1;
                            }
                            break;
                        }
                    }
                }
            }
        }
        true
    }

    /// `FloorMapGenerator::RoutineJ` (`0x02091bd0`): the up and down stairs.
    fn routine_j(&mut self) {
        let mut num_up_attempts = 0i32;
        let mut num_down_attempts = 0i32;
        let pos_x;
        let pos_y;
        loop {
            let up_room_idx = self.rand_range(0, self.room_count as i32 - 1) as usize;
            let room = self.rooms[up_room_idx];
            let mut x = self.rand_range(room.bounds.left, room.bounds.right);
            let mut y = self.rand_range(room.bounds.top, room.bounds.bottom);
            if num_up_attempts < 100 {
                let n = self.get(x, y - 1);
                let s = self.get(x, y + 1);
                let w = self.get(x - 1, y);
                let e = self.get(x + 1, y);
                let n_block = n == 1 || n == 3;
                let s_block = s == 1 || s == 3;
                let w_block = w == 1 || w == 3;
                let e_block = e == 1 || e == 3;
                if n_block && s_block && w_block && e_block {
                    num_up_attempts += 1;
                    continue;
                }
                if (n_block && e_block)
                    || (n_block && w_block)
                    || (s_block && e_block)
                    || (s_block && w_block)
                {
                    num_up_attempts += 1;
                    continue;
                }
                let adjacency = self.adjacency_point(x, y, 0);
                if matches!(
                    adjacency,
                    0xEA | 0xAB
                        | 0xAE
                        | 0xBA
                        | 0xA3
                        | 0x8E
                        | 0x3A
                        | 0xE8
                        | 0xB8
                        | 0xE2
                        | 0x8B
                        | 0x2E
                ) {
                    num_up_attempts += 1;
                    continue;
                }
            }
            self.write(x, y, TILE_STAIRS_UP);
            self.map.stairs_up = TilePoint {
                x: x as u8,
                y: y as u8,
            };
            let old_up_x = x;
            let old_up_y = y;
            loop {
                let down_room_idx = self.rand_range(0, self.room_count as i32 - 1) as usize;
                if up_room_idx == down_room_idx && num_down_attempts < 25 {
                    num_down_attempts += 1;
                    continue;
                }
                let down_room = self.rooms[down_room_idx];
                x = self.rand_range(down_room.bounds.left, down_room.bounds.right);
                y = self.rand_range(down_room.bounds.top, down_room.bounds.bottom);
                if down_room_idx == up_room_idx && x == old_up_x && y == old_up_y {
                    continue;
                }
                break;
            }
            let n = self.get(x, y - 1);
            let s = self.get(x, y + 1);
            let w = self.get(x - 1, y);
            let e = self.get(x + 1, y);
            let n_block = n == 1 || n == 3;
            let s_block = s == 1 || s == 3;
            let w_block = w == 1 || w == 3;
            let e_block = e == 1 || e == 3;
            if (n_block || s_block) && (w_block || e_block) {
                num_up_attempts = 1;
                continue;
            }
            pos_x = x;
            pos_y = y;
            break;
        }
        self.write(pos_x, pos_y, TILE_STAIRS_DOWN);
        self.map.stairs_down = TilePoint {
            x: pos_x as u8,
            y: pos_y as u8,
        };
    }

    /// `FloorMapGenerator::RoutineK` (`0x02092174`): the floor's chests.
    fn routine_k(&mut self) {
        // The decompiled routine reads r4..r7 without setting them; its caller left the
        // floor in r4 (and a `REDUCE_TILEVALUE` makes the 100-attempt gate active on B3 only).
        let num_chests = self.rand_range(1, 3) as u8;
        self.map.chest_count = num_chests;
        let mut chests = Vec::with_capacity(usize::from(num_chests));
        let mut num_attempts = 0i32;
        for _ in 0..num_chests {
            loop {
                let room_idx = self.rand_range(0, self.room_count as i32 - 1) as usize;
                let room = self.rooms[room_idx];
                let x = self.rand_range(room.bounds.left, room.bounds.right);
                let y = self.rand_range(room.bounds.top, room.bounds.bottom);
                let current = self.get(x, y);
                if num_attempts < 100 && (self.floor == 3 || self.floor == 1) {
                    num_attempts += 1;
                    continue;
                }
                if current == 6 {
                    continue;
                }
                if current == 4 || current == 5 {
                    num_attempts += 1;
                    continue;
                }
                self.write(x, y, TILE_CHEST);
                chests.push(TilePoint {
                    x: x as u8,
                    y: y as u8,
                });
                break;
            }
        }
        self.map.chests = chests;
    }
}
