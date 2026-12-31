//! Hidrocentrala Porțile de Fier I / Hidroelectrana Đerdap I (Iron Gates I) on the Danube, Romania / Serbia
//! (Wikidata Q1289417) at one block per metre, x east, y up, z south.
//!
//! Real: gravity dam with a central spillway of 14 bays (25 m wide, on 7 m piers: 14 x 25 + 13 x 7 = 441 m), a powerhouse on
//! each bank (6 Kaplan units of 194-201 MW each, unit spacing about 32 m, OSM outline 193-210 m x 64-70 m), and a two-step
//! navigation lock per bank (chambers 310 m x 34 m), total dam length 1 278 m, height 60 m, built 1964-1972, reservoir
//! and tailwater about 32-35 m apart. The DN6A / DN6 (E70) road crosses over the crest into Serbia (OSM ways 34749816,
//! 122094359). Sources: en.wikipedia "Iron Gate I Hydroelectric Power Station" (1 278 m, 60 m, 12 units, 1972), Hidroelectrica
//! and HE Djerdap technical pages / ICOLD notes for the 14 bays, the 25 m bay and 7 m pier widths and the 310 x 34 m
//! two-chamber locks; layout from OSM way 28270536 (outline), the power=generator ways 342979123 and 342979125 and the
//! lock canal ways 1206104558 / 111513599 / 877890859.
//!
//! Frame (from the OSM ways): the dam axis runs from the Serbian bank (south-west) to the Romanian bank (north-east) at
//! bearing -50 deg (east toward south); `t` is metres along it from the spillway centre (positive toward Romania), `v` is
//! metres downstream (south-east); the crest road centre line is `v = 0` (2.5 m downstream of the mapped DN6A vertex).
//! Along the axis: Serbian lock |t| 436-477, powerhouse 228.5-436 (6 units over 200 m), abutment 220.5-228.5, spillway |t| <= 220.5.
//! Across: intake blocks v -6.5..18 (crest road on top), machine halls 18..58, tail decks 58..90, the spillway chute to 48
//! (OSM outline: upstream edge -5, spillway to 45, powerhouses to 89-92, lock middle head -28..8).
//!
//! Heights (BEFORE run; model layer = generator layer + 20, GROUND_Y 39 is the first air layer over the pool): the pool top
//! block is 38 (generator 18), the tailwater top block 29 (generator 9 near the dam, 8 further down), the road deck top block
//! 43 (generator 23, the OSM road at the Romanian end; the Serbian road is 20-21), the generator's bed about 35 upstream and
//! 26 downstream.
//! The map's terrain is compressed (head 10 blocks instead of the real 32-35 m), so the structure follows the map's two
//! water levels and keeps real heights above the pool (crest 5 m over it); the real tailwater is not dug out.
//!
//! Size limit: the model cell grid is the world-aligned bounding box (a dense column table, 8 bytes per column), and the
//! diagonal 980 m crest alone fills 630k columns, so only a window of v -50..100 across the dam is modelled: the locks
//! keep their outer walls, middle head (where the road crosses) and about 40 m of the upper and 90 m of the lower chamber,
//! closed by a gate at the window edge instead of the real 310 m chambers. Hollow shells everywhere.
//! Not modelled: the gantry crane, the switchyard, the lock approach channels, the fish pass.

use super::kit::*;

/// Crest road centre at the spillway centre (OSM way 34749816 / 122094359 vertex, moved 2.5 m downstream).
pub const LAT: f64 = 44.671277;
pub const LON: f64 = 22.529055;
/// OSM elements the model replaces besides those tagged `wikidata=Q1289417` (the dam outline).
pub const OSM_IDS: &[(&str, u64)] = &[];
/// Model XZ of the crest centre (t = 0, v = 0).
pub const ANCHOR_X: f64 = AX as f64;
pub const ANCHOR_Z: f64 = AZ as f64;
/// First air layer over the pool (the pool's top water block is layer 38).
pub const GROUND_Y: i32 = 39;
/// The sampled ground at the crest is the OSM road deck (top block, world layer 23 over this map's datum), so model layer 43 lands on it.
pub const GROUND_OFFSET: i32 = -1;
pub const INTERIOR_MARKER: &[Block] = &[];
pub const GROUND_OVERLAP: i32 = 0;
/// Small box on the crest road so the sampled ground is the road deck.
pub const SUPPRESS_HALF_X: f64 = 3.0;
pub const SUPPRESS_HALF_Z: f64 = 3.0;
pub const REACH_M: i32 = 520;
/// Top layer 46 (lantern on the lamp posts) + 1 - `GROUND_Y`.
pub const HEIGHT: i32 = 8;

/// Bearing of the dam axis, degrees clockwise from east.
const TURN_DEG: f64 = -50.0;
/// Grid and the cell of the crest centre.
const W: i32 = 764;
const D: i32 = 866;
const AX: i32 = 362;
const AZ: i32 = 414;

/// Window along the axis (end of the road ramps) and across it.
const T_MAX: f64 = 490.0;
const V_MIN: f64 = -50.0;
const V_MAX: f64 = 100.0;

/// Pool top block, tailwater top block, middle lock level (top water block), road deck top block.
const POOL: i32 = 38;
const TAIL: i32 = 29;
const MID: i32 = 33;
const DECK: i32 = 43;

/// Along-axis layout (metres from the spillway centre).
const SPILL_HALF: f64 = 220.5;
const ABUT_END: f64 = 228.5;
const PH_END: f64 = 436.0;
const LOCK_END: f64 = 477.0;
/// Downstream end of the spillway piers and basin (OSM outline edge at 45-48).
const SPILL_END: f64 = 48.0;
/// Downstream end of the powerhouses (OSM outline 89-92).
const PH_DOWN: f64 = 90.0;
const BAY: f64 = 25.0;
const PIER: f64 = 7.0;
/// Units per powerhouse and the length they take from the spillway side; the rest is the end wall against the lock.
const UNITS: f64 = 6.0;
const UNITS_LEN: f64 = 200.0;

/// Crest road: half width, carriageway half width.
const ROAD_HW: f64 = 6.5;
const LANES_HW: f64 = 4.5;

/// Footing layer: under the 35 bed at the dam, stepping down to under the 25 bed downstream.
fn foot(v: f64) -> i32 {
    if v < 20.0 {
        33
    } else if v < 35.0 {
        27
    } else {
        22
    }
}

/// Spillway floor layer at `v`: sill 35 under the gates and the deck, an ogee-like drop to the stilling basin at 25, end sill 27.
fn chute(v: f64) -> i32 {
    if v <= 4.0 {
        35
    } else if v >= 44.0 {
        27
    } else {
        (35.0 - 0.35 * (v - 4.0)).round().max(25.0) as i32
    }
}

/// Top layer of the spillway piers: level with the walkways at the crest, then stepping down with the chute.
fn pier_top(v: f64) -> i32 {
    if v <= ROAD_HW {
        41
    } else {
        (chute(v) + 8).clamp(33, 41)
    }
}

/// Top layer of the powerhouse block at `v`: intake 41, machine hall 40 (monitor above), tail deck 33.
fn ph_top(v: f64) -> i32 {
    if v < 18.0 {
        41
    } else if v < 58.0 {
        40
    } else {
        33
    }
}

/// Concrete face with a lift joint every six layers.
fn face(y: i32) -> Part {
    if y % 6 == 0 {
        b(LIGHT_GRAY_CONCRETE)
    } else {
        b(SMOOTH_STONE)
    }
}

fn put(g: &mut Grid, x: i32, z: i32, y0: i32, y1: i32, p: Part) {
    for y in y0..=y1 {
        g.set(x, y, z, p);
    }
}

/// A full-height skin column (faces) from `from` to `top`.
fn skin(g: &mut Grid, x: i32, z: i32, from: i32, top: i32) {
    for y in from..=top {
        g.set(x, y, z, face(y));
    }
}

/// Pier-like wall column: `edge` columns and the two ends are full-height faces, the others a roof cap only.
#[allow(clippy::too_many_arguments)]
fn wall(g: &mut Grid, x: i32, z: i32, v: f64, edge: bool, v0: f64, v1: f64, top: i32) {
    if edge || v < v0 + 1.0 || v >= v1 - 1.0 {
        skin(g, x, z, foot(v), top);
    } else {
        g.set(x, top, z, b(LIGHT_GRAY_CONCRETE));
    }
}

/// Spillway bay or pier at `t` (|t| <= 220.5).
fn spillway(g: &mut Grid, x: i32, z: i32, t: f64, v: f64) {
    let s = t + SPILL_HALF;
    let k = (s / (BAY + PIER)).floor();
    let r = s - k * (BAY + PIER);
    if r >= BAY {
        // pier, 7 m wide, from the nose at the upstream face to the end of the stilling basin
        if !(-ROAD_HW..SPILL_END).contains(&v) {
            return;
        }
        let edge = r < BAY + 1.0 || r >= BAY + PIER - 1.0;
        wall(g, x, z, v, edge, -ROAD_HW, SPILL_END, pier_top(v));
        return;
    }
    // bay: sill and upstream water, closed gate under the deck, then the chute into the tail water
    if (-ROAD_HW..=4.0).contains(&v) {
        put(g, x, z, 33, 35, b(SMOOTH_STONE));
        if v < -4.5 {
            put(g, x, z, 36, POOL, b(WATER));
        }
        if (-4.5..-2.5).contains(&v) {
            put(g, x, z, 36, 40, b(GRAY_CONCRETE));
        }
    } else if v > 4.0 && v < SPILL_END {
        let c = chute(v);
        put(g, x, z, c - 1, c, b(SMOOTH_STONE));
        if c < TAIL {
            put(g, x, z, c + 1, TAIL, b(WATER));
        }
    }
}

/// Wall between the spillway and a powerhouse (8 m), `at` = |t|.
fn abutment(g: &mut Grid, x: i32, z: i32, at: f64, v: f64) {
    if !(-ROAD_HW..PH_DOWN).contains(&v) {
        return;
    }
    let edge = at < SPILL_HALF + 1.0 || at >= ABUT_END - 1.0;
    wall(g, x, z, v, edge, -ROAD_HW, PH_DOWN, ph_top(v));
}

/// Top layer of the lock's inner wall (the powerhouse end wall) at `v`: crest side 41, hall and tail decks as the powerhouse,
/// then the lower chamber's wall at 37.
fn end_wall_top(v: f64) -> i32 {
    if v < 0.0 {
        41
    } else if v < PH_DOWN {
        ph_top(v)
    } else {
        37
    }
}

/// Powerhouse at `p` metres from the spillway side (0..207.5): 6 units over 200 m, then the end wall that is also the inner
/// wall of the lock.
fn powerhouse(g: &mut Grid, x: i32, z: i32, p: f64, v: f64) {
    if p >= UNITS_LEN {
        let edge = p < UNITS_LEN + 1.0 || p >= PH_END - ABUT_END - 1.0;
        wall(g, x, z, v, edge, V_MIN, V_MAX, end_wall_top(v));
        return;
    }
    if !(-ROAD_HW..PH_DOWN).contains(&v) {
        return;
    }
    let unit = UNITS_LEN / UNITS;
    let pu = p.rem_euclid(unit);
    let f = foot(v);
    if v < 18.0 {
        // intake block: trash-rack front, roof; hollow inside
        if v < -ROAD_HW + 1.0 {
            for y in f..=41 {
                let rack = (3.0..13.0).contains(&pu) || (20.0..30.0).contains(&pu);
                let part = if rack && (35..=40).contains(&y) {
                    Part::Joined(IRON_BARS)
                } else {
                    face(y)
                };
                g.set(x, y, z, part);
            }
        } else {
            g.set(x, 41, z, b(LIGHT_GRAY_CONCRETE));
        }
    } else if v < 58.0 {
        g.set(x, 40, z, b(LIGHT_GRAY_CONCRETE));
        if v >= 57.0 {
            // machine hall, downstream wall above the tail deck: ribbon windows between pilasters
            for y in 33..=39 {
                let win = (35..=37).contains(&y) && (2.0..unit - 2.0).contains(&pu);
                g.set(x, y, z, if win { b(TINTED_GLASS) } else { face(y) });
            }
        } else if (32.0..44.0).contains(&v) {
            // monitor on the hall roof with a glazed band
            if v < 33.0 || v >= 43.0 {
                g.set(x, 41, z, b(LIGHT_GRAY_STAINED_GLASS));
            }
            g.set(x, 42, z, b(LIGHT_GRAY_CONCRETE));
        }
    } else {
        // tail deck and the downstream face with the draft-tube outlets
        g.set(x, 33, z, b(LIGHT_GRAY_CONCRETE));
        if (10.0..22.0).contains(&pu) && (62.0..76.0).contains(&v) {
            // unit transformer on the tail deck
            put(g, x, z, 34, 37, b(POLISHED_ANDESITE));
        }
        if v >= PH_DOWN - 1.0 {
            for y in f..=33 {
                let outlet = (24..=30).contains(&y)
                    && ((3.0..12.0).contains(&pu)
                        || (13.0..22.0).contains(&pu)
                        || (23.0..31.0).contains(&pu));
                let joint = pu < 0.8;
                g.set(
                    x,
                    y,
                    z,
                    if outlet {
                        b(BLACK_CONCRETE)
                    } else if joint {
                        b(STONE)
                    } else {
                        face(y)
                    },
                );
            }
            g.set(x, 34, z, Part::Joined(STONE_BRICK_WALL));
        }
    }
}

/// Lock at `q` metres from the powerhouse end wall (0..41): chamber 34 m wide, then the 7 m outer wall.
fn lock(g: &mut Grid, x: i32, z: i32, q: f64, v: f64) {
    let f = foot(v);
    if (-28.0..8.0).contains(&v) {
        // middle head across the whole lock: faces on the chambers, road deck on top
        if v < -27.0 || v >= 7.0 || q < 1.0 || q >= 40.0 {
            skin(g, x, z, f, 41);
        } else {
            g.set(x, 41, z, b(LIGHT_GRAY_CONCRETE));
        }
        return;
    }
    if q >= 34.0 {
        let top = if v < 0.0 { 41 } else { 37 };
        wall(g, x, z, v, q < 35.0 || q >= 40.0, V_MIN, V_MAX, top);
        return;
    }
    if v > 8.0 {
        // lower chamber: floor, middle-level water, gate at the window edge
        if v >= 96.0 {
            skin(g, x, z, 24, 37);
            return;
        }
        g.set(x, 24, z, b(SMOOTH_STONE));
        put(g, x, z, 25, MID, b(WATER));
    }
}

/// Crest road deck at |v| <= 6.5, level `top` (top block).
fn deck(g: &mut Grid, x: i32, z: i32, t: f64, v: f64, top: i32) {
    let av = v.abs();
    put(g, x, z, top - 2, top - 1, b(SMOOTH_STONE));
    let surface = if av >= LANES_HW {
        b(LIGHT_GRAY_CONCRETE)
    } else if av < 0.5 && t.rem_euclid(8.0) < 4.0 {
        b(WHITE_CONCRETE)
    } else {
        b(GRAY_CONCRETE)
    };
    g.set(x, top, z, surface);
    if av >= 5.5 {
        g.set(x, top + 1, z, Part::Joined(STONE_BRICK_WALL));
        // lamp posts every 24 m
        if t.rem_euclid(24.0) < 1.0 {
            g.set(x, top + 2, z, Part::Joined(STONE_BRICK_WALL));
            g.set(x, top + 3, z, b(LANTERN));
        }
    }
}

pub fn build() -> PalettizedSchematic {
    let mut g = Grid::default();
    let (s, c) = TURN_DEG.to_radians().sin_cos();
    for z in 0..D {
        for x in 0..W {
            let (dx, dz) = (
                f64::from(x) + 0.5 - f64::from(AX),
                f64::from(z) + 0.5 - f64::from(AZ),
            );
            let (t, v) = (c * dx + s * dz, -s * dx + c * dz);
            if t.abs() > T_MAX || !(V_MIN..V_MAX).contains(&v) {
                continue;
            }
            let at = t.abs();
            let mut deck_y = DECK;
            if at <= SPILL_HALF {
                spillway(&mut g, x, z, t, v);
            } else if at <= ABUT_END {
                abutment(&mut g, x, z, at, v);
            } else if at <= PH_END {
                powerhouse(&mut g, x, z, at - ABUT_END, v);
            } else if at <= LOCK_END {
                lock(&mut g, x, z, at - PH_END, v);
            } else if v.abs() <= ROAD_HW {
                // road embankment to the bank: level on the Romanian side, down to the Serbian road (layer 41)
                if t < 0.0 {
                    deck_y = if at <= 480.0 {
                        43
                    } else if at <= 485.0 {
                        42
                    } else {
                        41
                    };
                }
                put(&mut g, x, z, 37, deck_y - 3, b(SMOOTH_STONE));
            }
            if v.abs() <= ROAD_HW {
                deck(&mut g, x, z, t, v, deck_y);
            }
        }
    }
    finish(&g)
}
