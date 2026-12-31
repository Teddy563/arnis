//! Giotto's Campanile (Florence, Q1140023) at one block per metre, x east, y up, z south.
//!
//! 84.7 m tall and 14.45 m square (Wikipedia; OSM part 251650638 says 84.75), five storeys: two lower ones
//! with relief panels and niches, two with twin Gothic windows and a top one with tall triple windows,
//! polygonal corner buttresses and a projecting cornice and terrace at the top. Same green, white and pink
//! marble panels as the cathedral. The OSM outline (way 251650632, about 14.6 x 14.3 m) is square to the
//! grid within 1.2 degrees, so the tower is built straight on the world grid, 14 cells across.

use super::kit::*;

/// OSM outline centroid (the anchor cell pivot is the middle of the 14 x 14 plan).
pub const LAT: f64 = 43.772849;
pub const LON: f64 = 11.255699;
/// The tower's untagged parts.
pub const OSM_IDS: &[(&str, u64)] = &[("way", 251650632), ("way", 251650638), ("way", 251650630)];
/// Model XZ that lands on (`LAT`, `LON`): the middle of the plan.
pub const ANCHOR_X: f64 = 7.0;
pub const ANCHOR_Z: f64 = 7.0;
/// Model layer at ground level (layers below are dug in) and the shift against the sampled ground.
pub const GROUND_Y: i32 = 1;
pub const GROUND_OFFSET: i32 = 0;
/// Blocks marking the interior that is dug out; empty digs out every column the model covers.
pub const INTERIOR_MARKER: &[Block] = &[];
pub const GROUND_OVERLAP: i32 = 0;
/// The mapped parts are replaced by id; neighbours stay.
pub const SUPPRESS_HALF_X: f64 = 0.0;
pub const SUPPRESS_HALF_Z: f64 = 0.0;
/// Farthest the model reaches from the anchor (m), and its height above `GROUND_Y` (top layer + 1 - GROUND_Y).
pub const REACH_M: i32 = 10;
pub const HEIGHT: i32 = 85;

const N: i32 = 14;
/// Storey boundaries (metres above ground): plinth, then five storeys, then the cornice.
const BOUNDS: [i32; 6] = [3, 19, 34, 49, 64, 80];
const CORNICE: i32 = 80;
const TERRACE_TOP: i32 = 81;

const WHITE: Block = SMOOTH_QUARTZ;
const GREEN: Block = GREEN_STAINED_HARDENED_CLAY;
const PINK: Block = PINK_TERRACOTTA;
const GLASS_DARK: Block = DEEPSLATE;

/// Whether a plan cell is a corner pier (3 x 3 at each corner, the outermost cell cut: an octagonal turret).
fn pier(x: i32, z: i32) -> bool {
    let (a, c) = (x.min(N - 1 - x), z.min(N - 1 - z));
    a <= 2 && c <= 2 && !(a == 0 && c == 0)
}

/// Whether the shaft occupies the plan cell at this height.
fn filled(x: i32, z: i32, m: i32) -> bool {
    let (a, c) = (x.min(N - 1 - x), z.min(N - 1 - z));
    let corner = a == 0 && c == 0;
    if m < BOUNDS[0] {
        !corner
    } else if m < CORNICE {
        pier(x, z) || (a >= 1 && c >= 1)
    } else if m <= TERRACE_TOP {
        true
    } else {
        // Parapet: the outer ring only.
        a == 0 || c == 0
    }
}

/// Storey index and row within it for a height.
fn storey(m: i32) -> Option<(usize, i32, i32)> {
    (0..5)
        .find(|&i| m >= BOUNDS[i] && m < BOUNDS[i + 1])
        .map(|i| (i, m - BOUNDS[i], BOUNDS[i + 1] - BOUNDS[i]))
}

/// Marble of a wall cell: `u` along the face (0..=7 between the piers), `m` metres above ground.
fn face_block(u: i32, m: i32) -> Block {
    let Some((i, ly, len)) = storey(m) else {
        return WHITE;
    };
    if ly >= len - 2 {
        return WHITE;
    }
    if u == 0 || u == 7 || ly == 0 || ly == len - 3 {
        return GREEN;
    }
    if [PINK, WHITE, WHITE, PINK, WHITE][i] == PINK {
        PINK
    } else {
        WHITE
    }
}

/// Dark openings on a face: niches in the second storey, twin windows in the third and fourth,
/// tall triple windows in the top one. Returns true where the cell is a window.
fn window(u: i32, m: i32) -> bool {
    let Some((i, ly, _)) = storey(m) else {
        return false;
    };
    match i {
        1 => (3..=9).contains(&ly) && matches!(u, 1 | 2 | 5 | 6),
        2 | 3 => (2..=11).contains(&ly) && matches!(u, 1 | 2 | 5 | 6),
        4 => (2..=12).contains(&ly) && matches!(u, 0 | 1 | 3 | 4 | 6 | 7),
        _ => false,
    }
}

pub fn build() -> PalettizedSchematic {
    let ny = GROUND_Y + HEIGHT + 1;
    let idx = |x: i32, y: i32, z: i32| ((y * N + z) * N + x) as usize;
    let mut solid = vec![false; (N * N * ny) as usize];
    for y in 0..ny {
        let m = y - GROUND_Y;
        for z in 0..N {
            for x in 0..N {
                if (y < GROUND_Y || filled(x, z, m)) && !(y >= GROUND_Y + HEIGHT) {
                    solid[idx(x, y, z)] = true;
                }
            }
        }
    }
    let has = |s: &[bool], x: i32, y: i32, z: i32| {
        x >= 0 && y >= 0 && z >= 0 && x < N && y < ny && z < N && s[idx(x, y, z)]
    };
    // Hollow to a two block skin (floor and terrace stay).
    let mut keep = solid.clone();
    for y in GROUND_Y + 1..ny {
        for z in 0..N {
            for x in 0..N {
                let deep = [
                    (1, 0, 0),
                    (-1, 0, 0),
                    (0, 1, 0),
                    (0, -1, 0),
                    (0, 0, 1),
                    (0, 0, -1),
                ]
                .iter()
                .all(|&(a, bb, c)| {
                    has(&solid, x + a, y + bb, z + c)
                        && has(&solid, x + 2 * a, y + 2 * bb, z + 2 * c)
                });
                if deep {
                    keep[idx(x, y, z)] = false;
                }
            }
        }
    }
    let mut g = Grid::default();
    for y in 0..ny {
        let m = y - GROUND_Y;
        for z in 0..N {
            for x in 0..N {
                if !keep[idx(x, y, z)] {
                    continue;
                }
                let open = |dx: i32, dz: i32| !has(&solid, x + dx, y, z + dz);
                let (north, south) = (open(0, -1), open(0, 1));
                let mut blk = WHITE;
                if m >= BOUNDS[0] && m < CORNICE && !pier(x, z) {
                    // Along-face coordinate between the piers.
                    let u = if north || south { x - 3 } else { z - 3 };
                    if (0..8).contains(&u) {
                        blk = face_block(u, m);
                        if window(u, m) {
                            // Recess: the outer skin cell is left out, the inner one is dark glass.
                            let outer = x == 1 || x == N - 2 || z == 1 || z == N - 2;
                            if outer {
                                continue;
                            }
                            blk = GLASS_DARK;
                        }
                    }
                } else if m >= BOUNDS[0] && m < CORNICE {
                    // Corner turrets: white with green courses at the storey ends.
                    if let Some((_, ly, len)) = storey(m) {
                        if ly >= len - 2 {
                            blk = GREEN;
                        }
                    }
                } else if m == TERRACE_TOP {
                    blk = GREEN;
                }
                g.set(x, y, z, b(blk));
            }
        }
    }
    finish(&g)
}
