//! Charles Bridge (Karlův most, Prague, Q204871) at one block per metre, x east, y up, z south.
//!
//! Real size (cs/en.wikipedia "Karlův most" / "Charles Bridge", Wikidata Q204871): 515.76 m long, 9.4-9.5 m wide (OSM width
//! 10), 15 piers and 16 arches (spans 16.62-23.38 m), roadway 13 m above normal water, about 30 mostly Baroque statues on the
//! parapets, Bohemian sandstone. Towers: Old Town Bridge Tower 47 m (cs.wikipedia "Staroměstská mostecká věž"); Lesser Town
//! bridge towers: the higher one about 45 m, the Judith tower almost 30 m, the gate walkway about 26 m
//! (cs.wikipedia "Malostranské mostecké věže").
//!
//! The deck follows the OSM bridge ways carrying the QID (a gently curved line of 12 nodes); piers, cutwaters and the pier
//! spacing come from the OSM bridge outline (way 119016167). The model is drawn onto the north-up grid cell by cell from
//! each cell's position along and across that line, so nothing is rotated afterwards.
//!
//! Heights: the generated map is flat (banks and streets two blocks above the water, not 13 m), so the deck is level with
//! the approach streets at both abutments (street surface = layer `GROUND_Y - 1`) and rises smoothly to `RISE` blocks over
//! the river, which gives the arches room. The three towers stand at street level.

use super::kit::*;

/// Point on the ground the model anchor is pinned to: the east end of the OSM bridge way, where it meets Křižovnické náměstí.
pub const LAT: f64 = 50.086141;
pub const LON: f64 = 14.413831;
/// OSM elements the model replaces besides those tagged `wikidata=Q204871`: the Old Town Bridge Tower, the higher Lesser
/// Town bridge tower and the Judith tower.
pub const OSM_IDS: &[(&str, u64)] = &[
    ("way", 839_278_890),
    ("way", 839_278_891),
    ("way", 389_652_950),
];
/// Model XZ that lands on (`LAT`, `LON`): metres east/south of the site point (50.086389, 14.411944) minus `X0`/`Z0`.
pub const ANCHOR_X: f64 = 534.8;
pub const ANCHOR_Z: f64 = 187.6;
/// Model layer at ground level; the street surface is the layer below.
pub const GROUND_Y: i32 = GY;
pub const GROUND_OFFSET: i32 = 0;
pub const INTERIOR_MARKER: &[Block] = &[];
pub const GROUND_OVERLAP: i32 = 0;
/// The anchor cell only (it samples the ground level); the towers are removed through `OSM_IDS`.
pub const SUPPRESS_HALF_X: f64 = 1.0;
pub const SUPPRESS_HALF_Z: f64 = 1.0;
pub const REACH_M: i32 = 520;
pub const HEIGHT: i32 = 48;

/// Metres east / south of the site point at model x = 0 / z = 0.
const X0: f64 = -400.0;
const Z0: f64 = -160.0;
/// Model layer at ground level (`GROUND_Y`).
const GY: i32 = 30;
/// Bottom layer of the piers (the river bed is up to 10 layers under the street).
const PIER_BOT: i32 = GY - 12;
/// Top water block layer, 2 blocks under the street surface in the generated map.
const WATER_TOP: i32 = GY - 3;

/// Deck rise over the street at mid-river, in blocks.
const RISE: f64 = 7.0;
/// Length of the ramps from the street up to the full rise (west, east).
const RAMP_W: f64 = 175.0;
const RAMP_E: f64 = 125.0;
/// Half width of the deck including parapets, and of the paving.
const HALF_W: f64 = 5.2;
const HALF_PAVE: f64 = 4.2;
/// Pier thickness along the bridge.
const PIER_W: f64 = 8.5;
/// Pier centres along the line (m); the first is the west abutment, the last the Old Town tower pier.
const PIERS: [f64; 16] = [
    11.0, 42.5, 74.2, 105.0, 137.2, 168.6, 198.2, 229.2, 260.2, 291.3, 321.6, 352.5, 383.8, 413.9,
    444.7, 475.0,
];
/// Cutwater reach from the axis, north (v < 0) and south (v > 0), from the OSM outline.
const CUT_N: f64 = 11.0;
const CUT_S: f64 = 13.8;
/// Along-line range of open water under the deck.
const WATER_S: (f64, f64) = (172.0, 463.0);
/// River bed layer along the line (m, layer), sampled from the generated map.
const BED: [(f64, i32); 9] = [
    (172.0, GY - 5),
    (200.0, GY - 5),
    (220.0, GY - 8),
    (240.0, GY - 10),
    (380.0, GY - 9),
    (400.0, GY - 8),
    (420.0, GY - 6),
    (440.0, GY - 7),
    (463.0, GY - 6),
];

/// Deck centreline (m east, south of the site point): OSM ways 132415117, 1234073376, 4053134, 93480380, 93480389.
const CL: [(f64, f64); 12] = [
    (-342.8, -87.4),
    (-341.5, -86.9),
    (-322.3, -79.5),
    (-300.4, -72.0),
    (-227.7, -50.2),
    (-195.7, -41.1),
    (-152.8, -31.0),
    (30.2, 2.1),
    (112.5, 22.3),
    (113.6, 22.5),
    (124.2, 25.1),
    (134.8, 27.6),
];

/// Position of a cell relative to the deck line.
#[derive(Clone, Copy)]
struct Loc {
    /// Metres along the line from the west end.
    s: f64,
    /// Metres across, positive to the south.
    v: f64,
}

struct Line {
    cum: Vec<f64>,
}

impl Line {
    fn new() -> Line {
        let mut cum = vec![0.0];
        for w in CL.windows(2) {
            let l = (w[1].0 - w[0].0).hypot(w[1].1 - w[0].1);
            cum.push(cum.last().copied().unwrap_or(0.0) + l);
        }
        Line { cum }
    }

    fn len(&self) -> f64 {
        self.cum[self.cum.len() - 1]
    }

    /// Nearest point of the line; none beyond its two ends.
    fn locate(&self, e: f64, s: f64) -> Option<Loc> {
        let n = CL.len() - 1;
        let mut best: Option<(f64, Loc)> = None;
        for i in 0..n {
            let ((ax, az), (bx, bz)) = (CL[i], CL[i + 1]);
            let (dx, dz) = (bx - ax, bz - az);
            let l2 = dx * dx + dz * dz;
            let t = ((e - ax) * dx + (s - az) * dz) / l2;
            if (i == 0 && t < 0.0) || (i == n - 1 && t > 1.0) {
                continue;
            }
            let tc = t.clamp(0.0, 1.0);
            let (qx, qz) = (ax + tc * dx, az + tc * dz);
            let d = (e - qx).hypot(s - qz);
            if best.is_none_or(|b| d < b.0) {
                let l = l2.sqrt();
                let v = ((e - qx) * -dz + (s - qz) * dx) / l;
                best = Some((
                    d,
                    Loc {
                        s: self.cum[i] + tc * l,
                        v,
                    },
                ));
            }
        }
        best.map(|b| b.1)
    }

    /// Point at `s` along the line, offset `v` across (south positive).
    fn at(&self, s: f64, v: f64) -> (f64, f64) {
        let i = (0..CL.len() - 1)
            .rev()
            .find(|&i| self.cum[i] <= s)
            .unwrap_or(0);
        let ((ax, az), (bx, bz)) = (CL[i], CL[i + 1]);
        let l = self.cum[i + 1] - self.cum[i];
        let (tx, tz) = ((bx - ax) / l, (bz - az) / l);
        let k = s - self.cum[i];
        (ax + tx * k - tz * v, az + tz * k + tx * v)
    }
}

fn ease(t: f64) -> f64 {
    let t = t.clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// Deck rise over the street at `s`.
fn rise(s: f64, len: f64) -> f64 {
    RISE * if s < RAMP_W {
        ease(s / RAMP_W)
    } else if s > len - RAMP_E {
        ease((len - s) / RAMP_E)
    } else {
        1.0
    }
}

/// Deck surface height in half layers, and the highest full layer under the paving.
fn deck_face2(s: f64, len: f64) -> i32 {
    ((f64::from(GY) + rise(s, len)) * 2.0).round() as i32
}

fn hash(x: i32, y: i32, z: i32) -> u32 {
    let mut h = (x as u32).wrapping_mul(0x9E37_79B1)
        ^ (y as u32).wrapping_mul(0x85EB_CA6B)
        ^ (z as u32).wrapping_mul(0xC2B2_AE35);
    h ^= h >> 15;
    h = h.wrapping_mul(0x2C1B_3C6D);
    h ^ (h >> 13)
}

/// Weathered grey-brown ashlar: mostly stone bricks with a few darker and lighter blocks.
fn ashlar(x: i32, y: i32, z: i32) -> Part {
    match hash(x, y, z) % 100 {
        0..=58 => b(STONE_BRICKS),
        59..=73 => b(CRACKED_STONE_BRICKS),
        74..=86 => b(ANDESITE),
        87..=93 => b(MOSSY_STONE_BRICKS),
        _ => b(COBBLED_DEEPSLATE),
    }
}

/// Sett paving: mixed grey stones.
fn paving(x: i32, z: i32) -> Part {
    match hash(x, 7, z) % 100 {
        0..=44 => b(ANDESITE),
        45..=74 => b(STONE),
        75..=89 => b(POLISHED_ANDESITE),
        _ => b(COBBLESTONE),
    }
}

fn paving_slab(x: i32, z: i32) -> Part {
    if hash(x, 7, z).is_multiple_of(2) {
        Part::Slab(ANDESITE_SLAB, false)
    } else {
        Part::Slab(POLISHED_ANDESITE_SLAB, false)
    }
}

/// Model cell holding the point (metres east, south of the site point).
fn cell(e: f64, s: f64) -> (i32, i32) {
    ((e - X0).floor() as i32, (s - Z0).floor() as i32)
}

/// Height (layers above the floor) of a round-arched gate opening at distance `av` from its axis.
fn gate_height(av: f64, pw: f64) -> f64 {
    4.0 + 5.0 * (1.0 - (av / pw).powi(2)).max(0.0).sqrt()
}

/// A tower: a rotated box of ashlar with slits and belts, a crenellated gallery, corner turrets and a steep slate roof.
struct Tower {
    centre: (f64, f64),
    /// Unit vector of its long axis (east, south).
    axis: (f64, f64),
    half_u: f64,
    half_v: f64,
    /// Layer of its floor, height of the walls and of the roof above it.
    base: i32,
    wall_h: i32,
    roof_h: i32,
    turrets: bool,
    /// Gate passage through the tower along its axis: half width.
    passage: Option<f64>,
}

impl Tower {
    fn local(&self, e: f64, s: f64) -> (f64, f64) {
        let (dx, dz) = (e - self.centre.0, s - self.centre.1);
        (
            dx * self.axis.0 + dz * self.axis.1,
            -dx * self.axis.1 + dz * self.axis.0,
        )
    }

    fn contains(&self, e: f64, s: f64) -> bool {
        let (u, v) = self.local(e, s);
        u.abs() <= self.half_u && v.abs() <= self.half_v
    }

    fn build(&self, g: &mut Grid) {
        let r = self.half_u.max(self.half_v) + 3.0;
        let (c0, r0) = cell(self.centre.0 - r, self.centre.1 - r);
        let (c1, r1) = cell(self.centre.0 + r, self.centre.1 + r);
        for z in r0..=r1 {
            for x in c0..=c1 {
                let (e, s) = (f64::from(x) + 0.5 + X0, f64::from(z) + 0.5 + Z0);
                let (u, v) = self.local(e, s);
                self.column(g, x, z, u, v);
            }
        }
    }

    fn column(&self, g: &mut Grid, x: i32, z: i32, u: f64, v: f64) {
        let (hu, hv) = (self.half_u, self.half_v);
        let (au, av) = (u.abs(), v.abs());
        let top = self.base + self.wall_h;
        let inside = au <= hu && av <= hv;
        // Outer ring of cells, where the slits and belts show.
        let rim = au > hu - 1.0 || av > hv - 1.0;
        if inside {
            for y in GY - 3..top {
                let rel = y - self.base;
                if let Some(pw) = self.passage {
                    if av <= pw && rel >= 0 && f64::from(rel) < gate_height(av, pw) {
                        continue;
                    }
                }
                let mut part = ashlar(x, y, z);
                if rim && rel > 8 && rel < self.wall_h - 3 {
                    let along = if au > hu - 1.0 { v } else { u };
                    if (along.floor() as i32).rem_euclid(4) == 0 && (rel % 8 == 5 || rel % 8 == 6) {
                        part = b(POLISHED_BLACKSTONE);
                    }
                }
                // Old Town tower: three statue niches on the Old Town (east) face, the king in gold.
                if self.passage.is_some() && u > hu - 1.0 && (12..=17).contains(&rel) {
                    let vr = v.round() as i32;
                    if vr == 0 || vr.abs() == 3 {
                        part = if vr == 0 && rel == 15 {
                            b(GOLD_BLOCK)
                        } else {
                            b(POLISHED_BLACKSTONE)
                        };
                    }
                }
                if rim && (rel == self.wall_h / 2 || rel == self.wall_h - 3) {
                    part = b(CHISELED_STONE_BRICKS);
                }
                g.set(x, y, z, part);
            }
            // Gallery floor with merlons around it.
            if rim {
                g.set(x, top, z, b(STONE_BRICKS));
                if (x + z).rem_euclid(2) == 0 {
                    g.set(x, top + 1, z, b(STONE_BRICKS));
                }
            } else {
                g.set(x, top, z, b(SMOOTH_STONE));
            }
            // The gate arch of the lintel over the passage keeps its soffit as ribbed stone.
        }
        if self.turrets && inside && au > hu - 2.0 && av > hv - 2.0 {
            // Corner turret with a small pointed cap and a finial.
            for k in 1..=5 {
                g.set(x, top + k, z, ashlar(x, top + k, z));
            }
            g.set(x, top + 6, z, b(DEEPSLATE_TILES));
            if au > hu - 1.0 && av > hv - 1.0 {
                g.set(x, top + 7, z, b(DEEPSLATE_TILES));
                g.set(x, top + 8, z, b(LIGHTNING_ROD));
            }
        }
        // Steep pyramid roof of slate, inset from the gallery.
        if self.roof_h > 0 && au <= hu - 1.0 && av <= hv - 1.0 {
            for k in 1..=self.roof_h {
                let f = 1.0 - f64::from(k) / f64::from(self.roof_h + 1);
                if au <= (hu - 1.0) * f + 0.5 && av <= (hv - 1.0) * f + 0.5 {
                    let blk = if hash(x, top + k, z).is_multiple_of(9) {
                        b(DEEPSLATE_BRICKS)
                    } else {
                        b(DEEPSLATE_TILES)
                    };
                    g.set(x, top + k, z, blk);
                }
            }
            if au < 0.8 && av < 0.8 {
                g.set(x, top + self.roof_h + 1, z, b(GOLD_BLOCK));
                g.set(x, top + self.roof_h + 2, z, b(LIGHTNING_ROD));
            }
        }
    }
}

pub fn build() -> PalettizedSchematic {
    let mut g = Grid::default();
    let line = Line::new();
    let len = line.len();
    // Old Town Bridge Tower (OSM way 839278890: about 11 x 11 m, turned 15 degrees with the bridge); gate passage 6.6 m wide.
    let old_town = Tower {
        centre: (118.8, 24.2),
        axis: (0.966, 0.259),
        half_u: 5.6,
        half_v: 5.6,
        base: GY,
        wall_h: 29,
        roof_h: 16,
        turrets: true,
        passage: Some(3.3),
    };
    // Higher Lesser Town tower (OSM way 839278891: 12.4 x 12.8 m), about 45 m.
    let lesser = Tower {
        centre: (-363.4, -102.2),
        axis: (1.0, 0.0),
        half_u: 6.0,
        half_v: 6.3,
        base: GY - 1,
        wall_h: 31,
        roof_h: 12,
        turrets: true,
        passage: None,
    };
    // Judith tower (OSM way 389652950: 9.6 x 12 m), almost 30 m.
    let judith = Tower {
        centre: (-363.7, -84.1),
        axis: (1.0, 0.0),
        half_u: 4.8,
        half_v: 6.0,
        base: GY - 1,
        wall_h: 21,
        roof_h: 8,
        turrets: false,
        passage: None,
    };
    deck(&mut g, &line, len, &old_town);
    water(&mut g, &line, len);
    cutwaters(&mut g, &line);
    for t in [&old_town, &lesser, &judith] {
        t.build(&mut g);
    }
    gate_walk(&mut g);
    statues(&mut g, &line, len);
    finish(&g)
}

/// Deck, parapets, arches and piers, one column at a time.
fn deck(g: &mut Grid, line: &Line, len: f64, old_town: &Tower) {
    let (x0, z0) = cell(-346.0, -92.0);
    let (x1, z1) = cell(150.0, 40.0);
    for z in z0..=z1 {
        for x in x0..=x1 {
            let (e, s) = (f64::from(x) + 0.5 + X0, f64::from(z) + 0.5 + Z0);
            let Some(loc) = line.locate(e, s) else {
                continue;
            };
            if loc.v.abs() > HALF_W || loc.s > len {
                continue;
            }
            deck_column(g, x, z, loc, len, old_town.contains(e, s));
        }
    }
}

fn deck_column(g: &mut Grid, x: i32, z: i32, loc: Loc, len: f64, in_tower: bool) {
    let face2 = deck_face2(loc.s, len);
    let half = face2.rem_euclid(2) == 1;
    let top_full = face2.div_euclid(2) - 1;
    let paved = loc.v.abs() <= HALF_PAVE;
    let top_y = top_full + i32::from(!paved);
    let pier = PIERS.iter().any(|p| (loc.s - p).abs() <= PIER_W / 2.0);
    // Between two piers: an elliptical soffit from the water to the crown, unless the deck is too low for an opening.
    let wet = loc.s >= WATER_S.0 && loc.s <= WATER_S.1;
    // Over the river the arches spring from the water, on the banks from the ground.
    let spring = f64::from(if wet { WATER_TOP + 1 } else { GY });
    let soffit = if pier {
        None
    } else {
        (0..PIERS.len() - 1).find_map(|k| {
            let (a0, a1) = (PIERS[k] + PIER_W / 2.0, PIERS[k + 1] - PIER_W / 2.0);
            if loc.s <= a0 || loc.s >= a1 {
                return None;
            }
            let (sc, a) = ((a0 + a1) / 2.0, (a1 - a0) / 2.0);
            let rs = (f64::from(GY) + rise(sc, len) - 1.5 - spring).min(a);
            let k = ((loc.s - sc) / a).abs().min(1.0);
            (rs >= 1.0).then(|| spring + rs * (1.0 - k * k).sqrt())
        })
    };
    let bottom = if pier { PIER_BOT } else { GY - 3 };
    for y in bottom..=top_y {
        let part = match soffit {
            // The river runs through the arch: no sill at the water.
            Some(c) if wet && y <= WATER_TOP && f64::from(y) + 0.5 < c => b(WATER),
            Some(c) if y >= if wet { WATER_TOP + 1 } else { GY - 1 } && f64::from(y) + 0.5 < c => {
                continue
            }
            // Voussoir ring along the arch faces.
            Some(c) if f64::from(y) + 0.5 - c < 1.4 && loc.v.abs() > 3.6 => b(ANDESITE),
            _ if y == top_y && paved => paving(x, z),
            _ => ashlar(x, y, z),
        };
        g.set(x, y, z, part);
    }
    if paved && half {
        g.set(x, top_full + 1, z, paving_slab(x, z));
    } else if !paved && !in_tower {
        g.set(x, top_full + 2, z, Part::Slab(STONE_BRICK_SLAB, false));
    }
}

/// River water under the arches: the model's columns are cleared down to the bed, so it puts the water back.
fn water(g: &mut Grid, line: &Line, len: f64) {
    let (x0, z0) = cell(-200.0, -60.0);
    let (x1, z1) = cell(120.0, 40.0);
    for z in z0..=z1 {
        for x in x0..=x1 {
            let (e, s) = (f64::from(x) + 0.5 + X0, f64::from(z) + 0.5 + Z0);
            let Some(loc) = line.locate(e, s) else {
                continue;
            };
            if loc.s < WATER_S.0 || loc.s > WATER_S.1 || loc.s > len || loc.v.abs() > HALF_W {
                continue;
            }
            for y in bed_layer(loc.s) + 1..=WATER_TOP {
                if g.get(x, y, z).is_none() {
                    g.set(x, y, z, b(WATER));
                }
            }
        }
    }
}

fn bed_layer(s: f64) -> i32 {
    for w in BED.windows(2) {
        if s <= w[1].0 {
            let t = ((s - w[0].0) / (w[1].0 - w[0].0)).clamp(0.0, 1.0);
            return (f64::from(w[0].1) * (1.0 - t) + f64::from(w[1].1) * t).round() as i32;
        }
    }
    BED[BED.len() - 1].1
}

/// Pointed cutwaters on both sides of piers 1..=14, capped with stepped slabs.
fn cutwaters(g: &mut Grid, line: &Line) {
    let (x0, z0) = cell(-310.0, -100.0);
    let (x1, z1) = cell(110.0, 50.0);
    for z in z0..=z1 {
        for x in x0..=x1 {
            let (e, s) = (f64::from(x) + 0.5 + X0, f64::from(z) + 0.5 + Z0);
            let Some(loc) = line.locate(e, s) else {
                continue;
            };
            let av = loc.v.abs();
            let ext = if loc.v < 0.0 { CUT_N } else { CUT_S };
            if av <= HALF_W || av > ext {
                continue;
            }
            let hw = PIER_W / 2.0 * (1.0 - (av - HALF_W) / (ext - HALF_W));
            if !PIERS[1..PIERS.len() - 1]
                .iter()
                .any(|p| (loc.s - p).abs() <= hw)
            {
                continue;
            }
            let face2 = ((f64::from(GY) + 1.6 - 0.32 * (av - HALF_W)) * 2.0).round() as i32;
            let top_full = face2.div_euclid(2) - 1;
            for y in PIER_BOT..=top_full {
                g.set(x, y, z, ashlar(x, y, z));
            }
            if face2.rem_euclid(2) == 1 {
                g.set(x, top_full + 1, z, Part::Slab(STONE_BRICK_SLAB, false));
            }
        }
    }
}

/// Walkway joining the two Lesser Town towers over the street, with a round gate arch.
fn gate_walk(g: &mut Grid) {
    let (e0, e1) = (-368.8, -359.2);
    let (s0, s1) = (-96.4, -90.0);
    let (c0, r0) = cell(e0, s0);
    let (c1, r1) = cell(e1, s1);
    let mid = (s0 + s1) / 2.0;
    for z in r0..=r1 {
        for x in c0..=c1 {
            let (e, s) = (f64::from(x) + 0.5 + X0, f64::from(z) + 0.5 + Z0);
            if e < e0 || e > e1 || s < s0 || s > s1 {
                continue;
            }
            let dv = (s - mid).abs();
            for y in GY..GY + 25 {
                if f64::from(y - GY) < gate_height(dv, 3.3) {
                    continue;
                }
                g.set(x, y, z, ashlar(x, y, z));
            }
            g.set(x, GY + 25, z, b(SMOOTH_STONE));
            if (x + z).rem_euclid(2) == 0 {
                g.set(x, GY + 26, z, b(STONE_BRICKS));
            }
        }
    }
}

/// Baroque statues on pedestals along both parapets (15 a side) and gas lamps between them.
fn statues(g: &mut Grid, line: &Line, len: f64) {
    for i in 0..15 {
        let s = 30.0 + f64::from(i) * 29.9;
        let top_full = deck_face2(s, len).div_euclid(2) - 1;
        for side in [-1.0, 1.0] {
            let (e, sz) = line.at(s, side * 4.2);
            let (cx, cz) = ((e - X0).round() as i32, (sz - Z0).round() as i32);
            pedestal(g, cx, cz, top_full + 2, top_full);
            figure(g, cx - 1, cz - 1, top_full + 5, i, side < 0.0);
        }
    }
    for i in 0..14 {
        let s = 45.0 + f64::from(i) * 29.9;
        let top_full = deck_face2(s, len).div_euclid(2) - 1;
        for side in [-1.0, 1.0] {
            let (e, sz) = line.at(s, side * 4.7);
            let (cx, cz) = cell(e, sz);
            for k in 2..=5 {
                g.set(cx, top_full + k, cz, Part::Joined(BLACKSTONE_WALL));
            }
            g.set(cx, top_full + 6, cz, b(LANTERN));
        }
    }
}

/// A 2 x 2 pedestal with a chiselled band and a slab cap, standing on the parapet.
fn pedestal(g: &mut Grid, cx: i32, cz: i32, base: i32, deck_top: i32) {
    for z in cz - 1..=cz {
        for x in cx - 1..=cx {
            for y in deck_top..base + 2 {
                g.set(x, y, z, ashlar(x, y, z));
            }
            g.set(x, base + 2, z, b(CHISELED_STONE_BRICKS));
            g.set(x, base + 3, z, Part::Slab(STONE_BRICK_SLAB, false));
        }
    }
}

/// A saint: robe, torso with arms, head, sometimes a gilded halo; the Calvary (north side, i = 9) is a gilded cross.
fn figure(g: &mut Grid, x: i32, z: i32, y: i32, i: i32, north: bool) {
    if i == 9 && north {
        for k in 0..6 {
            g.set(x, y + k, z, b(GOLD_BLOCK));
        }
        for dx in [-1, 1] {
            g.set(x + dx, y + 4, z, b(GOLD_BLOCK));
        }
        return;
    }
    g.set(x, y, z, b(BLACKSTONE));
    g.set(x, y + 1, z, b(POLISHED_BLACKSTONE));
    g.set(x, y + 2, z, b(POLISHED_BLACKSTONE));
    // One arm raised or held out, alternating by statue.
    g.set(
        x + if i % 2 == 0 { 1 } else { -1 },
        y + 2,
        z,
        Part::Joined(BLACKSTONE_WALL),
    );
    g.set(x, y + 3, z, b(DEEPSLATE));
    if i % 3 == 0 {
        g.set(x, y + 4, z, b(GOLD_BLOCK));
    }
}
