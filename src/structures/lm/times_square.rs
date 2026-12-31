//! Times Square, New York (Q11259): a screen overlay at one block per metre, x east, y up, z south.
//!
//! The mapped OSM buildings around the bowtie (Broadway / 7th Avenue, 42nd to 48th Street) are KEPT. The model
//! hangs thin LED-screen layers on their street faces, replaces One Times Square (Q1139633, 1475 Broadway,
//! 110.6 m to the roof plus the 23 m flagpole and Times Square Ball, OSM parts 109285744 / 109285746 /
//! 266774911) with a tower wrapped in screens, and builds the TKTS red steps on Father Duffy Square (OSM way
//! 258619240, 5 m). Sources: OSM building outlines and heights (ODbL; centroids, walls and heights measured with
//! `osmfoot.py`/`osmdump.py` data), en.wikipedia.org/wiki/One_Times_Square (363 ft = 110.6 m), TKTS Red Steps.
//!
//! Matching: the model is registered under One Times Square's QID, not Times Square's: Q11259 also tags the
//! pedestrian plaza polygons, which the generator would otherwise delete. `SUPPRESS_HALF` is 0 so no neighbour
//! is removed by position. Screens stand 2.6 m clear of each outline and 2 m clear of every other outline (a world cell is 1.3 m at this
//! latitude, so no wall column is touched), start 7 m above the street and stop 6 m under the roof; only outline sides that
//! face open ground (not another building, not a carriageway) get a screen. All ad content is generic: text
//! (MINE, EARTH, NEON ...), globes, pickaxes, abstract patterns; no real brands or logos.
//!
//! Every screen run and corner stands on thin iron-bar posts (every 8 m, street to the screen foot): the screens float 2.6 m off the walls, so posts are the only way to ground them.
//!
//! Screens are one block-type slab per texel (3 m wide x 2 m tall), bands 14 m high with a 2 m frame, in coloured
//! concrete / terracotta / wool with sea lanterns, glowstone and shroomlights for the lit pixels.

use super::kit::*;

/// Site point: the middle of the bowtie (metres east/south of it are the model coordinates).
pub const LAT: f64 = 40.7577;
pub const LON: f64 = -73.9857;
/// One Times Square's untagged parts and the TKTS steps building, replaced by the model.
pub const OSM_IDS: &[(&str, u64)] = &[
    ("way", 109285744),
    ("way", 109285746),
    ("way", 266774911),
    ("way", 258619240),
];
/// Model cell of the site point.
const OX: i32 = 165;
const OZ: i32 = 240;
pub const ANCHOR_X: f64 = OX as f64;
pub const ANCHOR_Z: f64 = OZ as f64;
pub const GROUND_Y: i32 = 1;
pub const GROUND_OFFSET: i32 = 0;
pub const INTERIOR_MARKER: &[Block] = &[];
pub const GROUND_OVERLAP: i32 = 0;
pub const SUPPRESS_HALF_X: f64 = 0.0;
pub const SUPPRESS_HALF_Z: f64 = 0.0;
pub const REACH_M: i32 = 280;
pub const HEIGHT: i32 = 133;

/// First screen layer above the street, and the highest a screen reaches.
const BASE: i32 = 7;
const CAP: i32 = 96;
/// A screen band is 14 m (seven 2 m texel rows) plus a 2 m frame.
const BAND_H: i32 = 14;
const PITCH: i32 = 16;
/// Texel width along a street facade, m (the narrow tower faces use 2 m).
const TEXEL: f32 = 3.0;
/// Clear distance between an outline and its screen, m.
const GAP: f32 = 2.6;
/// Facade runs: (x0, z0, x1, z1) metres east/south of the site point along a building outline, outward side
/// (+1 = right of the direction, -1 = left), building height m, screen thickness in tenths of a metre, arc offset m, id.
#[allow(clippy::type_complexity)]
const RUNS: &[(f32, f32, f32, f32, i8, u8, u8, f32, u8)] = &[
    (-99.8, 208.1, -91.0, 212.8, 1, 209, 26, 5.0, 0),
    (9.3, 141.2, -22.9, 123.1, 1, 25, 15, 83.0, 1),
    (-23.1, 122.9, -19.2, 109.5, 1, 25, 26, 120.0, 2),
    (-16.9, 101.8, -5.9, 64.4, 1, 25, 26, 83.0, 3),
    (-2.6, 63.9, 30.7, 82.2, 1, 25, 26, 83.0, 4),
    (84.8, -193.0, 80.1, -185.4, 1, 18, 26, 15.0, 5),
    (79.7, -184.8, 70.1, -190.2, 1, 18, 20, 24.0, 6),
    (69.7, -190.5, 73.0, -197.8, 1, 18, 26, 35.0, 7),
    (91.9, -200.6, 89.3, -194.1, 1, 94, 26, 73.0, 8),
    (72.0, -200.3, 73.8, -206.0, 1, 18, 26, 57.0, 9),
    (-43.0, 21.3, -70.3, 6.8, 1, 32, 26, 42.0, 10),
    (-42.2, -49.4, -13.3, -33.5, 1, 32, 26, 42.0, 11),
    (-13.1, -33.4, -15.2, -23.6, 1, 25, 26, 63.0, 12),
    (-9.8, -20.5, -32.3, 20.8, 1, 25, 26, 63.0, 13),
    (-27.3, 214.1, -34.8, 209.2, 1, 35, 26, 66.0, 14),
    (-43.2, 189.7, -34.3, 153.7, 1, 35, 26, 66.0, 15),
    (80.6, -2.5, 31.3, -29.0, 1, 20, 26, 65.0, 16),
    (30.8, -29.3, 56.3, -76.9, 1, 20, 26, 121.0, 17),
    (-99.8, 208.1, -91.0, 212.8, 1, 185, 26, 75.0, 18),
    (14.4, -107.9, 10.8, -95.4, 1, 35, 26, 86.0, 19),
    (1.3, -63.1, -2.3, -50.6, 1, 35, 26, 33.0, 20),
    (-2.3, -50.5, -8.4, -54.0, 1, 35, 26, 46.0, 21),
    (-10.8, -53.3, -38.8, -68.7, 1, 160, 26, 43.0, 22),
    (-91.8, 127.0, -98.8, 139.2, 1, 169, 26, 20.0, 23),
    (-110.6, 95.3, -85.2, 109.2, 1, 169, 26, 20.0, 24),
    (-83.4, 113.8, -90.1, 126.1, 1, 169, 26, 20.0, 25),
    (19.9, -126.1, -5.9, -141.4, 1, 19, 26, 84.0, 26),
    (22.5, -135.9, 19.9, -126.2, 1, 19, 26, 84.0, 27),
    (-1.0, -207.9, 35.6, -187.4, 1, 160, 26, 20.0, 28),
    (36.2, -187.0, 32.9, -174.5, 1, 160, 26, 62.0, 29),
    (122.9, -195.8, 129.6, -208.0, 1, 113, 26, 74.0, 30),
    (150.7, -145.4, 108.8, -168.8, 1, 157, 26, 25.0, 31),
    (108.2, -169.2, 122.7, -195.5, 1, 157, 26, 73.0, 32),
    (8.8, 48.6, 7.7, 37.7, 1, 18, 26, 33.0, 33),
    (8.5, 34.2, 13.4, 20.1, 1, 18, 26, 33.0, 34),
    (13.6, 19.5, 21.2, -2.2, 1, 18, 26, 48.0, 35),
    (21.5, -3.0, 24.8, -12.4, 1, 18, 26, 33.0, 36),
    (25.0, -13.1, 41.5, -3.7, 1, 18, 26, 43.0, 37),
    (74.8, -110.3, 83.3, -126.2, 1, 57, 26, 1.0, 38),
    (-68.9, 26.9, -43.5, 40.9, 1, 59, 26, 70.0, 39),
    (-43.3, 41.0, -63.5, 77.8, 1, 59, 15, 99.0, 40),
    (-63.7, 78.0, -69.4, 88.6, 1, 59, 26, 141.0, 41),
    (-69.6, 88.9, -72.5, 94.1, 1, 59, 26, 153.0, 42),
    (-72.8, 94.6, -91.2, 84.4, 1, 59, 26, 159.0, 43),
    (84.2, -126.6, 93.4, -143.2, 1, 20, 26, 47.0, 44),
    (111.3, -146.5, 116.5, -143.6, 1, 20, 26, 47.0, 45),
    (-130.5, 195.7, -140.6, 214.1, 1, 100, 26, 83.0, 46),
    (-144.3, 181.2, -132.9, 187.5, 1, 163, 26, 30.0, 47),
    (-110.6, 95.3, -85.2, 109.2, 1, 95, 26, 77.0, 48),
    (-83.4, 113.8, -90.1, 126.1, 1, 95, 26, 77.0, 49),
    (-91.8, 127.0, -98.8, 139.2, 1, 134, 26, 66.0, 50),
];

/// Convex corners where two runs meet: vertex (x, z), the two outward normals, height m, thickness tenths m, arc offset m.
#[allow(clippy::type_complexity)]
const CORNERS: &[(f32, f32, f32, f32, f32, f32, u8, u8, f32)] = &[
    (-23.1, 122.9, -0.490, 0.872, -0.959, -0.282, 25, 15, 120.0),
    (79.7, -184.8, 0.849, 0.528, -0.489, 0.872, 18, 20, 24.0),
    (69.7, -190.5, -0.489, 0.872, -0.908, -0.418, 18, 20, 35.0),
    (30.8, -29.3, -0.474, 0.881, -0.881, -0.472, 20, 26, 121.0),
    (-2.3, -50.5, 0.960, 0.280, -0.493, 0.870, 35, 26, 46.0),
    (36.2, -187.0, 0.488, -0.873, 0.966, 0.259, 160, 26, 62.0),
    (108.2, -169.2, -0.488, 0.873, -0.876, -0.483, 157, 26, 73.0),
    (25.0, -13.1, -0.944, -0.329, 0.499, -0.867, 18, 26, 43.0),
    (-43.3, 41.0, 0.483, -0.876, 0.876, 0.482, 59, 15, 99.0),
    (-72.8, 94.6, 0.875, 0.485, -0.485, 0.874, 59, 26, 159.0),
];

fn m_y(m: i32) -> i32 {
    GROUND_Y + m
}

fn cell_centre(i: i32, j: i32) -> (f32, f32) {
    ((i - OX) as f32 + 0.5, (j - OZ) as f32 + 0.5)
}

fn hash(a: i32, b: i32, c: u32) -> u32 {
    let mut h = (a as u32).wrapping_mul(0x9E37_79B1)
        ^ (b as u32).wrapping_mul(0x85EB_CA77)
        ^ c.wrapping_mul(0xC2B2_AE3D);
    h ^= h >> 15;
    h = h.wrapping_mul(0x2C1B_3C6D);
    h ^ (h >> 12)
}

/// Pixel ink codes: lit pixels are glowing blocks, the rest coloured concrete, terracotta and wool.
fn ink(c: u8) -> Block {
    match c {
        0 => BLACK_CONCRETE,
        1 => SEA_LANTERN,
        2 => RED_CONCRETE,
        3 => SHROOMLIGHT,
        4 => GLOWSTONE,
        5 => LIME_CONCRETE,
        6 => GREEN_CONCRETE,
        7 => CYAN_CONCRETE,
        8 => LIGHT_BLUE_CONCRETE,
        9 => BLUE_CONCRETE,
        10 => PURPLE_CONCRETE,
        11 => MAGENTA_CONCRETE,
        12 => GRAY_CONCRETE,
        13 => PINK_CONCRETE,
        14 => BLUE_TERRACOTTA,
        15 => ORANGE_CONCRETE,
        16 => YELLOW_CONCRETE,
        17 => WHITE_CONCRETE,
        18 => RED_WOOL,
        19 => YELLOW_WOOL,
        20 => BLUE_WOOL,
        21 => CYAN_TERRACOTTA,
        22 => ORANGE_TERRACOTTA,
        23 => BROWN_CONCRETE,
        _ => BLACK_CONCRETE,
    }
}

const PALS: [[u8; 4]; 6] = [
    [8, 7, 9, 10],
    [2, 3, 4, 15],
    [10, 11, 13, 2],
    [5, 6, 7, 8],
    [4, 3, 2, 11],
    [9, 8, 10, 7],
];
const BGS: [u8; 6] = [9, 10, 2, 6, 15, 14];
const WORDS: [&str; 16] = [
    "MINEPLUS", "GLOBE", "EARTH", "PIXEL", "ORBIT", "MINE", "PLUS", "NOVA", "ZETA", "LIVE", "SHOW",
    "AURA", "NEON", "PLAY", "NYC", "NEW",
];

/// 3x5 (4 wide for M, N, W) pixel glyphs.
fn glyph(c: char) -> [&'static str; 5] {
    match c {
        'A' => ["010", "101", "111", "101", "101"],
        'B' => ["110", "101", "110", "101", "110"],
        'C' => ["011", "100", "100", "100", "011"],
        'E' => ["111", "100", "110", "100", "111"],
        'G' => ["011", "100", "101", "101", "011"],
        'H' => ["101", "101", "111", "101", "101"],
        'I' => ["111", "010", "010", "010", "111"],
        'L' => ["100", "100", "100", "100", "111"],
        'M' => ["1001", "1111", "1111", "1001", "1001"],
        'N' => ["1001", "1101", "1011", "1001", "1001"],
        'O' => ["111", "101", "101", "101", "111"],
        'P' => ["110", "101", "110", "100", "100"],
        'R' => ["110", "101", "110", "101", "101"],
        'S' => ["011", "100", "010", "001", "110"],
        'T' => ["111", "010", "010", "010", "010"],
        'U' => ["101", "101", "101", "101", "111"],
        'V' => ["101", "101", "101", "101", "010"],
        'W' => ["1001", "1001", "1111", "1111", "0110"],
        'X' => ["101", "101", "010", "101", "101"],
        'Y' => ["101", "101", "010", "010", "010"],
        'Z' => ["111", "001", "010", "100", "111"],
        _ => ["000"; 5],
    }
}

fn word_width(w: &str) -> i32 {
    w.chars().map(|c| glyph(c)[0].len() as i32 + 1).sum::<i32>() - 1
}

/// Whether the word has a lit pixel at texel (col, row) with the word's origin at (0, 0).
fn word_pixel(w: &str, col: i32, row: i32) -> bool {
    let mut x = 0;
    for c in w.chars() {
        let g = glyph(c);
        let gw = g[0].len() as i32;
        if col >= x && col < x + gw && (0..5).contains(&row) {
            return g[row as usize].as_bytes()[(col - x) as usize] == b'1';
        }
        x += gw + 1;
    }
    false
}

/// Pixel of a generic ad (no brands): `cols` x `rows` texels, row 0 on top.
fn art(kind: u32, col: i32, row: i32, cols: i32, rows: i32, seed: u32) -> u8 {
    let pal = PALS[(seed % 6) as usize];
    let bg = BGS[((seed >> 3) % 6) as usize];
    let rb = rows - 1 - row;
    match kind {
        // A word, centred, on a dark ground with an accent underline.
        0 | 1 => {
            let fits: Vec<&str> = WORDS
                .iter()
                .copied()
                .filter(|w| word_width(w) <= cols - 2)
                .collect();
            if fits.is_empty() || rows < 5 {
                return pal[((col + row) / 2 % 4) as usize];
            }
            let w = fits[(hash(cols, rows, seed) as usize) % fits.len().min(6)];
            let x0 = (cols - word_width(w)) / 2;
            let y0 = (rows - 5) / 2;
            let lit = [1u8, 4, 3][((seed >> 5) % 3) as usize];
            if word_pixel(w, col - x0, row - y0) {
                lit
            } else if row == rows - 1 || row == 0 {
                pal[1]
            } else {
                bg
            }
        }
        // Diagonal stripes.
        2 => pal[(((col + row) / 2 + seed as i32).rem_euclid(4)) as usize],
        // Globes on a star field.
        3 => {
            let tile = rows + 3;
            let t = col / tile;
            let x = (col % tile) as f32 - (rows as f32 - 1.0) / 2.0 - 1.5;
            let y = row as f32 - (rows as f32 - 1.0) / 2.0;
            if x * x + y * y <= (rows as f32 / 2.0) * (rows as f32 / 2.0) - 0.4 {
                if hash(col / 2, row / 2, seed ^ t as u32).is_multiple_of(3) {
                    if x < 0.0 {
                        5
                    } else {
                        6
                    }
                } else if x < 0.0 {
                    8
                } else {
                    9
                }
            } else if hash(col, row, seed).is_multiple_of(17) {
                1
            } else {
                0
            }
        }
        // Equaliser bars.
        4 => {
            let h =
                1 + ((((col as f32) * 0.8 + seed as f32).sin().abs() * (rows as f32 - 1.0)) as i32);
            if rb < h {
                [5, 5, 4, 3, 2, 2, 2][rb.clamp(0, 6) as usize]
            } else {
                14
            }
        }
        // Waves on a dark gradient.
        5 => {
            let y = (rows as f32 - 1.0) / 2.0
                + (rows as f32 / 2.2) * ((col as f32) * 0.55 + seed as f32).sin();
            let d = (row as f32 - y).abs();
            if d < 0.7 {
                1
            } else if d < 1.7 {
                pal[(col / 6 % 2) as usize]
            } else if row > rows / 2 {
                14
            } else {
                9
            }
        }
        // Pickaxes (generic tool icons) on blue.
        6 => {
            const PICK: [&str; 7] = [
                ".SSSS..", "S...SS.", "....BS.", "...B..S", "..B....", ".B.....", "B......",
            ];
            let tile = 12;
            let x = col % tile - 2;
            let y = row - (rows - 7) / 2;
            if (0..7).contains(&x) && (0..7).contains(&y) {
                match PICK[y as usize].as_bytes()[x as usize] {
                    b'S' => 17,
                    b'B' => 23,
                    _ => 9,
                }
            } else if hash(col, row, seed).is_multiple_of(11) {
                8
            } else {
                9
            }
        }
        // Concentric squares.
        7 => {
            let tile = 7;
            let dx = (col % tile - tile / 2).abs();
            let dy = (row - rows / 2).abs();
            pal[(dx.max(dy) as usize) % 4]
        }
        // Diamonds.
        8 => {
            let dd = (col % 6 - 3).abs() + (row % 6 - 3).abs();
            if dd < 2 {
                pal[0]
            } else if dd < 4 {
                pal[2]
            } else {
                0
            }
        }
        // Rainbow.
        _ => [2u8, 15, 16, 5, 7, 9, 10][((col + row + seed as i32).rem_euclid(7)) as usize],
    }
}

/// Every third bright pixel of a screen is a glowing block of its hue, so the screen lights the street.
fn lit(c: u8, col: i32, row: i32, seed: u32) -> u8 {
    if !hash(col, row, seed).is_multiple_of(3) {
        return c;
    }
    match c {
        2 | 15 | 18 | 22 => 3,
        5 | 16 | 19 => 4,
        7 | 8 | 11 | 13 | 17 => 1,
        _ => c,
    }
}

/// Block ink of a facade at arc position `pos` m along a `len` m run and `m` m above the street, between `base`
/// and `top` (exclusive); `None` where there is no screen.
fn facade_ink(
    pos: f32,
    len: f32,
    m: i32,
    base: i32,
    top: i32,
    seed: u32,
    texel: f32,
) -> Option<u8> {
    if m < base || m >= top {
        return None;
    }
    let k = (m - base) / PITCH;
    let r = (m - base) % PITCH;
    let rows = ((top - (base + k * PITCH)).min(BAND_H)) / 2;
    if r >= BAND_H || rows < 3 {
        return Some(12);
    }
    let cols = ((len / texel) as i32).max(1);
    let lead = (len - cols as f32 * texel) / 2.0;
    let col = (((pos - lead) / texel).floor() as i32).clamp(0, cols - 1);
    let row = rows - 1 - r / 2;
    if row < 0 || row >= rows {
        return Some(12);
    }
    let band_seed = hash(k, seed as i32, 7);
    // A short side gets a plain pattern; a long one a framed ad with lit edges.
    if cols < 6 {
        return Some(art(
            2 + band_seed % 4 * 2,
            col,
            row,
            cols,
            rows,
            band_seed >> 4,
        ));
    }
    let kind = if cols < 12 {
        2 + band_seed % 8
    } else {
        band_seed % 10
    };
    if col == 0 || col == cols - 1 {
        // Lit edge on word ads, the pattern's own colour elsewhere.
        return Some(if kind < 2 {
            1
        } else {
            PALS[((band_seed >> 4) % 6) as usize][0]
        });
    }
    Some(lit(
        art(kind, col - 1, row, cols - 2, rows, band_seed >> 4),
        col,
        row,
        band_seed,
    ))
}

/// Steel post under a screen: a thin bar column from the street to the screen's foot (the screens are free-standing frames).
fn post(g: &mut Grid, i: i32, j: i32, on: bool) {
    if on {
        for m in 0..BASE {
            g.set(i, m_y(m), j, Part::Joined(IRON_BARS));
        }
    }
}

/// One straight screen along a building side.
fn run(g: &mut Grid, r: &(f32, f32, f32, f32, i8, u8, u8, f32, u8)) {
    let (x0, z0, x1, z1, side, h, thick, _s0, id) = *r;
    let (dx, dz) = (x1 - x0, z1 - z0);
    let len = dx.hypot(dz);
    let (ux, uz) = (dx / len, dz / len);
    let (nx, nz) = (f32::from(side) * uz, -f32::from(side) * ux);
    let t = f32::from(thick) / 10.0;
    let top = (i32::from(h) - 6).min(CAP);
    if top - BASE < 6 || len < 9.0 {
        return;
    }
    let reach = GAP + t + 1.0;
    let xs = [x0, x1, x0 + nx * reach, x1 + nx * reach];
    let zs = [z0, z1, z0 + nz * reach, z1 + nz * reach];
    let (xa, xb) = (
        xs.iter().cloned().fold(f32::MAX, f32::min),
        xs.iter().cloned().fold(f32::MIN, f32::max),
    );
    let (za, zb) = (
        zs.iter().cloned().fold(f32::MAX, f32::min),
        zs.iter().cloned().fold(f32::MIN, f32::max),
    );
    for j in (za.floor() as i32 + OZ)..=(zb.ceil() as i32 + OZ) {
        for i in (xa.floor() as i32 + OX)..=(xb.ceil() as i32 + OX) {
            let (cx, cz) = cell_centre(i, j);
            let (px, pz) = (cx - x0, cz - z0);
            let tt = px * ux + pz * uz;
            let d = px * nx + pz * nz;
            if tt < 0.0 || tt >= len || d < GAP || d >= GAP + t {
                continue;
            }
            // Text reads left to right for a viewer facing the wall.
            let pos = if side > 0 { len - tt } else { tt };
            post(g, i, j, tt % 8.0 < 1.5);
            for m in BASE..top {
                if let Some(c) = facade_ink(pos, len, m, BASE, top, u32::from(id), TEXEL) {
                    g.set(i, m_y(m), j, b(ink(c)));
                }
            }
        }
    }
}

/// A convex building corner: a wedge of screen that carries the bands round it.
fn corner(g: &mut Grid, c: &(f32, f32, f32, f32, f32, f32, u8, u8, f32)) {
    let (vx, vz, n0x, n0z, n1x, n1z, h, thick, s) = *c;
    let t = f32::from(thick) / 10.0;
    let top = (i32::from(h) - 6).min(CAP);
    if top - BASE < 6 {
        return;
    }
    let cr = |ax: f32, az: f32, bx: f32, bz: f32| ax * bz - az * bx;
    let turn = cr(n0x, n0z, n1x, n1z);
    let reach = GAP + t + 1.0;
    for j in ((vz - reach).floor() as i32 + OZ)..=((vz + reach).ceil() as i32 + OZ) {
        for i in ((vx - reach).floor() as i32 + OX)..=((vx + reach).ceil() as i32 + OX) {
            let (cx, cz) = cell_centre(i, j);
            let (rx, rz) = (cx - vx, cz - vz);
            let d = rx.hypot(rz);
            if d < GAP || d >= GAP + t {
                continue;
            }
            if cr(n0x, n0z, rx, rz) * turn < 0.0 || cr(rx, rz, n1x, n1z) * turn < 0.0 {
                continue;
            }
            post(g, i, j, (rx.atan2(rz) * 4.0).rem_euclid(1.0) < 0.35);
            for m in BASE..top {
                let k = (m - BASE) / PITCH;
                let r = (m - BASE) % PITCH;
                let band = hash(k, s as i32, 11);
                let c = if r >= BAND_H {
                    12
                } else if ((m - BASE) / 2) % 2 == 0 {
                    PALS[(band % 6) as usize][0]
                } else {
                    1
                };
                g.set(i, m_y(m), j, b(ink(c)));
            }
        }
    }
}

fn inside(poly: &[(f32, f32)], x: f32, z: f32) -> bool {
    let mut c = false;
    for i in 0..poly.len() {
        let (x1, z1) = poly[i];
        let (x2, z2) = poly[(i + 1) % poly.len()];
        if (z1 > z) != (z2 > z) && x < (x2 - x1) * (z - z1) / (z2 - z1) + x1 {
            c = !c;
        }
    }
    c
}

/// One Times Square: the 110.6 m shaft and its 80 m neighbour part (OSM 109285744 / 109285746).
const TALL: [(f32, f32); 4] = [
    (-85.8, 179.2),
    (-75.6, 162.9),
    (-64.1, 168.2),
    (-69.2, 188.7),
];
const LOW: [(f32, f32); 4] = [
    (-64.1, 168.2),
    (-58.3, 145.8),
    (-64.1, 142.5),
    (-75.6, 162.9),
];
const OUTLINE: [(f32, f32); 6] = [
    (-69.2, 188.7),
    (-85.8, 179.2),
    (-75.6, 162.9),
    (-64.1, 142.5),
    (-58.3, 145.8),
    (-64.1, 168.2),
];
const TALL_TOP: i32 = 110;
const LOW_TOP: i32 = 80;
const POLE_TOP: i32 = 130;

fn tower_top(x: f32, z: f32) -> Option<i32> {
    if inside(&TALL, x, z) {
        Some(TALL_TOP)
    } else if inside(&LOW, x, z) {
        Some(LOW_TOP)
    } else {
        None
    }
}

/// Nearest outline side to a point: its index, arc position along it (reading direction) and length.
fn outline_side(x: f32, z: f32) -> (usize, f32, f32) {
    let mut best = (0, f32::MAX, 0.0, 1.0);
    for e in 0..OUTLINE.len() {
        let (ax, az) = OUTLINE[e];
        let (bx, bz) = OUTLINE[(e + 1) % OUTLINE.len()];
        let (dx, dz) = (bx - ax, bz - az);
        let len = dx.hypot(dz);
        let u = (((x - ax) * dx + (z - az) * dz) / (len * len)).clamp(0.0, 1.0);
        let d = (x - ax - u * dx).hypot(z - az - u * dz);
        if d < best.1 {
            best = (e, d, u * len, len);
        }
    }
    // The OSM way runs with the interior on the right, so the outside reads against the way direction.
    (best.0, best.3 - best.2, best.3)
}

/// The tower: a hollow shell whose walls are the screens, a lit storefront base, roof, flagpole and ball.
fn tower(g: &mut Grid) {
    let (xa, xb, za, zb) = (-87.0, -57.0, 141.0, 190.0);
    for j in (za as i32 + OZ)..=(zb as i32 + OZ) {
        for i in (xa as i32 + OX)..=(xb as i32 + OX) {
            let (cx, cz) = cell_centre(i, j);
            let Some(top) = tower_top(cx, cz) else {
                continue;
            };
            let nb = [(1.0, 0.0), (-1.0, 0.0), (0.0, 1.0), (0.0, -1.0)]
                .map(|(a, b)| tower_top(cx + a, cz + b).unwrap_or(-1));
            let (side, pos, len) = outline_side(cx, cz);
            g.set(i, m_y(-1), j, b(STONE));
            for m in 0..=top {
                let wall = nb.iter().any(|&t| t < m);
                let block = if m == top {
                    b(LIGHT_GRAY_CONCRETE)
                } else if !wall {
                    if m == 0 || m == 8 || m % 24 == 0 {
                        b(GRAY_CONCRETE)
                    } else {
                        continue;
                    }
                } else if m < 7 {
                    // Storefront: glass between light piers every 4 m.
                    if m == 0 || (pos as i32) % 4 == 0 {
                        b(LIGHT_GRAY_CONCRETE)
                    } else {
                        b(GRAY_STAINED_GLASS)
                    }
                } else if m < 9 {
                    b(GRAY_CONCRETE)
                } else {
                    match facade_ink(pos, len, m, 9, top, side as u32 * 17 + 3, 2.0) {
                        Some(c) => b(ink(c)),
                        None => b(GRAY_CONCRETE),
                    }
                };
                g.set(i, m_y(m), j, block);
            }
        }
    }
    // Flagpole and the Times Square Ball (3.7 m crystal sphere) on the shaft's roof.
    let (px, pz) = (-75.4, 173.3);
    let (pi, pj) = (
        (px as f32).floor() as i32 + OX,
        (pz as f32).floor() as i32 + OZ,
    );
    for m in (TALL_TOP + 1)..=POLE_TOP {
        g.set(pi, m_y(m), pj, Part::Joined(IRON_BARS));
    }
    for dy in -3..=3i32 {
        for dz in -3..=3i32 {
            for dx in -3..=3i32 {
                let d = ((dx * dx + dy * dy + dz * dz) as f32).sqrt();
                if d <= 2.5 {
                    let blk = if dy == 0 { GLOWSTONE } else { SEA_LANTERN };
                    g.set(pi + dx, m_y(POLE_TOP + dy), pj + dz, b(blk));
                }
            }
        }
    }
}

/// TKTS red steps on Father Duffy Square: four glowing red-glass treads rising to 5 m toward NNE.
const STEPS: [(f32, f32); 6] = [
    (73.9, -166.0),
    (67.0, -169.9),
    (61.1, -173.2),
    (56.4, -155.4),
    (60.8, -152.9),
    (65.5, -150.3),
];
const UPHILL: (f32, f32) = (0.469, -0.883);

fn steps(g: &mut Grid) {
    let proj = |p: &(f32, f32)| p.0 * UPHILL.0 + p.1 * UPHILL.1;
    let lo = STEPS.iter().map(proj).fold(f32::MAX, f32::min);
    let hi = STEPS.iter().map(proj).fold(f32::MIN, f32::max);
    for j in (-176 + OZ)..=(-148 + OZ) {
        for i in (54 + OX)..=(76 + OX) {
            let (cx, cz) = cell_centre(i, j);
            if !inside(&STEPS, cx, cz) {
                continue;
            }
            let s = ((proj(&(cx, cz)) - lo) / (hi - lo)).clamp(0.0, 0.999);
            let h = 2 + (s * 4.0) as i32;
            g.set(i, m_y(-1), j, b(STONE));
            for m in 0..h {
                let blk = if m == h - 1 {
                    RED_STAINED_GLASS
                } else if m == h - 2 {
                    SHROOMLIGHT
                } else {
                    RED_CONCRETE
                };
                g.set(i, m_y(m), j, b(blk));
            }
        }
    }
}

pub fn build() -> PalettizedSchematic {
    let mut g = Grid::default();
    for r in RUNS {
        run(&mut g, r);
    }
    for c in CORNERS {
        corner(&mut g, c);
    }
    tower(&mut g);
    steps(&mut g);
    finish(&g)
}
