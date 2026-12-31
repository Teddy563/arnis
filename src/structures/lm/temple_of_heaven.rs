//! Temple of Heaven, Hall of Prayer for Good Harvests (Beijing) (Q125445) at one block per metre, x east, y up, z south.
//!
//! Sources: en.wikipedia Hall_of_Prayer_for_Good_Harvests / Temple_of_Heaven, zh.wikipedia 祈年殿 (total height 38 m,
//! eave diameter about 32 m, three blue conical roofs on a three-tier white marble terrace), OSM way 43921139 (outline 28.5 m).
//! Everything is circular about the hall centre, so it is drawn straight into the world grid (no turn). The four
//! stair flights lie on the N-S / E-W axes; the hall faces south. Platform radii 45/39/33 and the roof profiles are estimates.

use super::kit::*;

pub const LAT: f64 = 39.88225;
pub const LON: f64 = 116.40662;
pub const OSM_IDS: &[(&str, u64)] = &[("way", 43921139)];
pub const ANCHOR_X: f64 = 52.5;
pub const ANCHOR_Z: f64 = 52.5;
pub const GROUND_Y: i32 = 1;
pub const GROUND_OFFSET: i32 = 0;
pub const INTERIOR_MARKER: &[Block] = &[];
pub const GROUND_OVERLAP: i32 = 1;
pub const SUPPRESS_HALF_X: f64 = 20.0;
pub const SUPPRESS_HALF_Z: f64 = 20.0;
/// Farthest the model reaches from the anchor (m), and its height above `GROUND_Y` (top layer + 1 - GROUND_Y).
pub const REACH_M: i32 = 49;
const TOP: i32 = 39;
pub const HEIGHT: i32 = TOP + 1 - GROUND_Y;

const OFF: i32 = 52;
/// Platform tiers: (radius, first layer); each is 2 blocks thick above the base slab at layer 0.
const TIERS: [(i32, i32); 3] = [(45, 1), (39, 3), (33, 5)];
const FLOOR: i32 = 7;

fn set(g: &mut Grid, x: i32, y: i32, z: i32, p: Part) {
    g.set(x + OFF, y, z + OFF, p);
}

fn dist(x: i32, z: i32) -> f64 {
    f64::from(x * x + z * z).sqrt()
}

/// Angle in degrees, 0 = east, 90 = south.
fn ang(x: i32, z: i32) -> f64 {
    f64::from(z)
        .atan2(f64::from(x))
        .to_degrees()
        .rem_euclid(360.0)
}

/// Whether the cell lies in one of the four stair corridors (|offset| <= 4 beside an axis, outside radius 8).
fn on_flight(x: i32, z: i32) -> bool {
    (x.abs() <= 4 && z.abs() > 8) || (z.abs() <= 4 && x.abs() > 8)
}

fn platform(g: &mut Grid) {
    let marble = |y: i32| {
        if y % 2 == 1 {
            b(QUARTZ_BLOCK)
        } else {
            b(SMOOTH_QUARTZ)
        }
    };
    for x in -46..=46 {
        for z in -46..=46 {
            let d = dist(x, z);
            if d <= 45.5 {
                set(g, x, 0, z, b(QUARTZ_BLOCK));
            }
            for (r, y0) in TIERS {
                if d <= f64::from(r) + 0.5 {
                    set(g, x, y0, z, marble(y0));
                    set(g, x, y0 + 1, z, b(SMOOTH_QUARTZ));
                }
                // balustrade: a slab rail with a pillar every 15 degrees, open where a flight arrives
                if d > f64::from(r) - 0.9 && d <= f64::from(r) + 0.5 && !on_flight(x, z) {
                    let a = ang(x, z);
                    let post = (a / 15.0).fract() < 0.075 || (a / 15.0).fract() > 0.925;
                    let p = if post {
                        b(QUARTZ_PILLAR)
                    } else {
                        Part::Slab(SMOOTH_QUARTZ_SLAB, false)
                    };
                    set(g, x, y0 + 2, z, p);
                }
            }
        }
    }
    // four flights, one per tier edge: two steps up (3 m wide ramp strip of plain quartz in the middle)
    for (dx, dz, back) in [
        (0, -1, Dir::S),
        (0, 1, Dir::N),
        (1, 0, Dir::W),
        (-1, 0, Dir::E),
    ] {
        for (r, y0) in TIERS {
            for w in -4i32..=4 {
                let ramp = w.abs() <= 1;
                let (blk, st) = if ramp {
                    (QUARTZ_BLOCK, QUARTZ_STAIRS)
                } else {
                    (SMOOTH_QUARTZ, SMOOTH_QUARTZ_STAIRS)
                };
                let cell = |k: i32| (dx * (r + k) + dz * w, dz * (r + k) + dx * w);
                let (x1, z1) = cell(1);
                let (x2, z2) = cell(2);
                set(g, x1, y0, z1, b(blk));
                set(g, x1, y0 + 1, z1, stair(st, back));
                set(g, x2, y0, z2, stair(st, back));
            }
        }
    }
}

fn hall_body(g: &mut Grid) {
    // vermilion drum wall with 12 bays centred on the compass points (door bays N, E, S, W)
    for x in -13..=13 {
        for z in -13..=13 {
            let d = dist(x, z);
            if d > 9.8 && d <= 10.9 {
                let a = ang(x, z);
                let off = ((a + 15.0) % 30.0 - 15.0).abs(); // angular offset from bay centre (deg)
                let arc = off.to_radians() * d; // metres from bay centre
                let door = (a / 90.0 - (a / 90.0).round()).abs() * 90.0 < 15.0 && arc <= 1.6;
                for y in FLOOR..=13 {
                    let mut p = b(RED_CONCRETE);
                    if door && y <= FLOOR + 3 {
                        continue;
                    }
                    if door && y == FLOOR + 4 {
                        p = b(GOLD_BLOCK);
                    } else if !door && arc <= 1.5 && (FLOOR + 2..=FLOOR + 4).contains(&y) {
                        p = b(DEEPSLATE_TILES);
                    }
                    set(g, x, y, z, p);
                }
            }
        }
    }
    // outer column ring (12 at the bay edges) proud of the wall, inner ring and four central columns
    for i in 0..12 {
        let a = (f64::from(i) * 30.0 + 15.0).to_radians();
        for (r, up) in [(11.4, 13), (7.0, 13)] {
            let (x, z) = ((a.cos() * r).round() as i32, (a.sin() * r).round() as i32);
            for y in FLOOR..=up {
                set(g, x, y, z, b(RED_CONCRETE));
            }
        }
    }
    for i in 0..4 {
        let a = (f64::from(i) * 90.0 + 45.0).to_radians();
        let (x, z) = (
            (a.cos() * 3.0).round() as i32,
            (a.sin() * 3.0).round() as i32,
        );
        for y in FLOOR..=13 {
            set(g, x, y, z, b(RED_CONCRETE));
        }
    }
    // painted architrave under the eave: blue-green band with a gold stud in every bay
    for x in -13..=13 {
        for z in -13..=13 {
            let d = dist(x, z);
            if d > 9.8 && d <= 12.1 {
                set(g, x, 12, z, b(CYAN_TERRACOTTA));
                set(g, x, 13, z, b(DARK_PRISMARINE));
            }
        }
    }
    for i in 0..12 {
        let a = (f64::from(i) * 30.0).to_radians();
        let (x, z) = (
            (a.cos() * 11.4).round() as i32,
            (a.sin() * 11.4).round() as i32,
        );
        set(g, x, 12, z, b(GOLD_BLOCK));
    }
}

/// One roof tier: a solid cone-like profile of revolution, flat at the eave and steep near the top.
fn roof(g: &mut Grid, ya: i32, yb: i32, r_eave: f64, r_top: f64, wall_r: f64) {
    let n = f64::from(yb - ya);
    for y in ya..=yb {
        let t = f64::from(y - ya) / n;
        let r = r_top + (r_eave - r_top) * (1.0 - t.powf(1.8));
        let lim = r_eave.ceil() as i32 + 1;
        for x in -lim..=lim {
            for z in -lim..=lim {
                let d = dist(x, z);
                if d > r + 0.3 {
                    continue;
                }
                let p = if y == ya && d > wall_r + 0.6 {
                    // eave soffit: blue-green painted rafters with sparse gold studs
                    let a = ang(x, z);
                    if (a / 30.0).fract() < 0.03 || (a / 30.0).fract() > 0.97 {
                        b(GOLD_BLOCK)
                    } else {
                        b(CYAN_TERRACOTTA)
                    }
                } else if y == yb {
                    b(BLUE_TERRACOTTA)
                } else {
                    b(LAPIS_BLOCK)
                };
                set(g, x, y, z, p);
            }
        }
    }
}

/// Red wall band between two roofs with dark panels in the 12 bays.
fn band(g: &mut Grid, y0: i32, y1: i32, r: f64) {
    for x in -13..=13 {
        for z in -13..=13 {
            let d = dist(x, z);
            if d > r - 1.2 && d <= r + 0.3 {
                let off = ((ang(x, z) + 15.0) % 30.0 - 15.0).abs().to_radians() * d;
                for y in y0..=y1 {
                    let panel = off <= 1.4 && y > y0 && y < y1;
                    set(
                        g,
                        x,
                        y,
                        z,
                        if panel {
                            b(DEEPSLATE_TILES)
                        } else {
                            b(RED_CONCRETE)
                        },
                    );
                }
            }
        }
    }
}

/// Gilded ball (baoding) and spike.
fn finial(g: &mut Grid) {
    for x in -2..=2 {
        for z in -2..=2 {
            for y in 36..=38 {
                let dy = f64::from(y) - 37.0;
                if (f64::from(x * x + z * z) + dy * dy).sqrt() <= 1.5 {
                    set(g, x, y, z, b(GOLD_BLOCK));
                }
            }
        }
    }
    set(g, 0, TOP, 0, b(GOLD_BLOCK));
}

pub fn build() -> PalettizedSchematic {
    let mut g = Grid::default();
    platform(&mut g);
    hall_body(&mut g);
    roof(&mut g, 14, 19, 16.0, 11.5, 10.9);
    band(&mut g, 20, 22, 11.5);
    roof(&mut g, 23, 28, 12.5, 7.5, 11.5);
    band(&mut g, 29, 30, 7.5);
    roof(&mut g, 31, 35, 9.0, 1.5, 7.5);
    finial(&mut g);
    finish(&g)
}
