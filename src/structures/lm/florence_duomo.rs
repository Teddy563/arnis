//! Florence Cathedral, Santa Maria del Fiore (Florence, Q191739) at one block per metre, x east, y up, z south.
//!
//! About 153 m long and 90 m wide at the transept (Wikipedia). Brunelleschi's dome (1436) is octagonal,
//! 45.5 m inside and about 54 m outside, rises from a drum with a round window on every face and ends in a
//! white marble lantern, a gilded ball and a cross at 114.5 m (OSM `height` of the Cupola, way 397848200).
//! The nave, tribunes and drum wear the green (Prato), white (Carrara) and pink (Maremma) marble in
//! rectangular panels; the 1887 neo-Gothic west facade has three portals, a rose window and three gables.
//!
//! The OSM outline is aligned with the grid to within 1.4 degrees, so the model is built straight on the
//! world grid and every column is cut by the mapped outline (1 m inside). All of it is a height field of
//! full blocks (no stairs): the dome and the lantern are profiles of revolution about the octagon centre,
//! the roofs step one block per cell. The solid is then hollowed to a two block skin.

use super::kit::*;

/// Point on the ground the model anchor is pinned to (origin of the OSM outline frame).
pub const LAT: f64 = 43.773056;
pub const LON: f64 = 11.256944;
/// The cathedral's untagged parts: the Cupola, its lantern, the tribune chapels and the nave bands.
pub const OSM_IDS: &[(&str, u64)] = &[
    ("way", 397848200),
    ("way", 756472868),
    ("way", 398015279),
    ("way", 398010693),
    ("way", 398010694),
    ("way", 398010695),
    ("way", 398010696),
    ("way", 398010697),
    ("way", 398010698),
    ("way", 398010699),
    ("way", 358335221),
    ("way", 756472867),
];
/// Model XZ that lands on (`LAT`, `LON`).
pub const ANCHOR_X: f64 = OX as f64;
pub const ANCHOR_Z: f64 = OZ as f64;
/// Model layer at ground level (layers below are dug in) and the shift against the sampled ground.
pub const GROUND_Y: i32 = 1;
pub const GROUND_OFFSET: i32 = 0;
/// Blocks marking the interior that is dug out; empty digs out every column the model covers.
pub const INTERIOR_MARKER: &[Block] = &[];
pub const GROUND_OVERLAP: i32 = 0;
/// The parts are replaced by id; neighbours stay.
pub const SUPPRESS_HALF_X: f64 = 0.0;
pub const SUPPRESS_HALF_Z: f64 = 0.0;
/// Farthest the model reaches from the anchor (m), and its height above `GROUND_Y` (top layer + 1 - GROUND_Y).
pub const REACH_M: i32 = 122;
pub const HEIGHT: i32 = 115;

/// Model cell of the anchor: model x = east metres + OX, z = south metres + OZ.
const OX: i32 = 110;
const OZ: i32 = 58;
const NX: i32 = 162;
const NZ: i32 = 104;
const NY: i32 = HEIGHT + GROUND_Y + 2;

/// Mapped outline (OSM way 43768260), metres east and south of the anchor.
const OUTLINE: [(f64, f64); 40] = [
    (-106.9, -32.5),
    (-107.0, -26.2),
    (-106.9, -21.5),
    (-107.0, -20.8),
    (-107.3, -10.9),
    (-107.3, -10.0),
    (-107.6, -0.2),
    (-107.7, 6.2),
    (-107.8, 11.7),
    (-30.7, 13.5),
    (-27.7, 13.6),
    (-27.0, 14.9),
    (-22.8, 19.0),
    (-18.8, 18.9),
    (-19.4, 29.9),
    (-8.1, 41.4),
    (7.4, 41.9),
    (17.4, 31.1),
    (17.4, 20.3),
    (20.8, 20.4),
    (26.2, 16.3),
    (26.3, 11.4),
    (36.4, 11.9),
    (47.7, 1.6),
    (48.4, -13.8),
    (38.1, -24.8),
    (26.9, -25.1),
    (26.7, -30.5),
    (22.9, -34.3),
    (19.3, -34.4),
    (19.7, -44.1),
    (9.5, -55.1),
    (-6.4, -55.4),
    (-16.6, -45.6),
    (-17.1, -35.9),
    (-21.4, -36.1),
    (-25.5, -33.1),
    (-26.7, -30.6),
    (-30.5, -30.7),
    (-106.9, -32.5),
];
/// Cells stay this far inside the outline (m).
const MARGIN: f64 = 1.0;

/// Octagon centre cell (the dome, drum and lantern axis).
const CX: i32 = 109;
const CZ: i32 = 49;
/// Half width across the flats of the drum and the dome base, m (54 m outside).
const R0: f64 = 26.5;
/// Heights in metres above ground: ring roof at the drum foot, drum top (dome base), lantern base.
const RING_TOP: i32 = 44;
const DRUM_TOP: i32 = 55;
const LANTERN_BASE: i32 = 86;
const DOME_RISE: f64 = (LANTERN_BASE - DRUM_TOP) as f64;
/// Half width of the lantern across the flats.
const LANT_R: f64 = 4.4;

/// First cell of the octagon (the nave ends there), central nave half width, facade cells.
const NAVE_END_X: i32 = CX - 26;
const NAVE_HALF: i32 = 10;
const FACADE_END_X: i32 = 7;
const AISLE_TOP: i32 = 24;
const NAVE_WALL_TOP: i32 = 37;
const NAVE_RIDGE: i32 = 45;

const WHITE: Block = SMOOTH_QUARTZ;
const GREEN: Block = GREEN_STAINED_HARDENED_CLAY;
const PINK: Block = PINK_TERRACOTTA;
const TILE: Block = ORANGE_TERRACOTTA;
const GLASS_DARK: Block = DEEPSLATE;
const GILD: Block = GOLD_BLOCK;

#[derive(Clone, Copy, PartialEq)]
enum Zone {
    Facade,
    Nave,
    Aisle,
    Drum,
    Ring,
}

#[derive(Clone, Copy)]
enum Top {
    /// Two tile layers (terracotta roof).
    Tile,
    /// White marble cap.
    Cap,
}

#[derive(Clone, Copy)]
struct Col {
    h: i32,
    top: Top,
    zone: Zone,
    /// Window rows (metres above ground) on the walls of this column.
    win: Option<(i32, i32)>,
}

#[derive(Clone, Copy, PartialEq)]
enum Mat {
    Air,
    Wall,
    Fixed(Part),
}

/// Octagonal distance (across the flats) of a cell offset from the octagon centre.
fn oct(dx: i32, dz: i32) -> f64 {
    let (a, b) = (f64::from(dx.abs()), f64::from(dz.abs()));
    a.max(b).max((a + b) / std::f64::consts::SQRT_2)
}

/// Face of the octagon a cell offset belongs to: (distance along the normal, offset along the face).
fn face(dx: i32, dz: i32) -> (f64, f64) {
    let (a, b) = (f64::from(dx), f64::from(dz));
    let mut best = (f64::MIN, 0.0);
    for k in 0..8 {
        let th = f64::from(k) * std::f64::consts::FRAC_PI_4;
        let p = a * th.cos() + b * th.sin();
        if p > best.0 + 1e-9 {
            best = (p, -a * th.sin() + b * th.cos());
        }
    }
    best
}

/// Height of the dome above its base at octagonal distance `r` (pointed profile, an ogive arc).
fn dome_h(r: f64) -> f64 {
    let rc = ((R0 - LANT_R).powi(2) + DOME_RISE * DOME_RISE) / (2.0 * (R0 - LANT_R));
    let q = rc * rc - (r.max(LANT_R) + rc - R0).powi(2);
    q.max(0.0).sqrt().min(DOME_RISE)
}

/// Inside the mapped outline by at least `MARGIN` (point in metres east/south).
fn inside(e: f64, s: f64) -> bool {
    let mut ins = false;
    let mut best = f64::MAX;
    for i in 0..OUTLINE.len() - 1 {
        let ((x1, z1), (x2, z2)) = (OUTLINE[i], OUTLINE[i + 1]);
        if (z1 > s) != (z2 > s) && e < (x2 - x1) * (s - z1) / (z2 - z1) + x1 {
            ins = !ins;
        }
        let (ex, ez) = (x2 - x1, z2 - z1);
        let t = (((e - x1) * ex + (s - z1) * ez) / (ex * ex + ez * ez)).clamp(0.0, 1.0);
        best = best.min(f64::hypot(e - (x1 + t * ex), s - (z1 + t * ez)));
    }
    ins && best >= MARGIN
}

/// Tribune half-domes: centres (m east, south), pulled in from the mapped chapel faces.
const CHAPELS: [(f64, f64); 9] = [
    (-11.0, 32.0),
    (-0.4, 36.0),
    (10.5, 32.5),
    (-9.0, -46.0),
    (1.5, -50.0),
    (12.5, -45.0),
    (38.0, 6.0),
    (43.0, -6.0),
    (38.5, -18.5),
];
const CHAPEL_R: f64 = 9.5;

/// Column of the cathedral at a model cell, `None` outside the outline.
fn column(x: i32, z: i32) -> Option<Col> {
    let (e, s) = (
        f64::from(x) + 0.5 - f64::from(OX),
        f64::from(z) + 0.5 - f64::from(OZ),
    );
    if !inside(e, s) {
        return None;
    }
    let (dx, dz) = (x - CX, z - CZ);
    let r = oct(dx, dz);
    let c = (z - CZ).abs();
    let mut win = None;
    let (h, top, zone);
    if x < FACADE_END_X {
        // West facade: three gables, the central one tallest.
        zone = Zone::Facade;
        top = Top::Cap;
        h = if c <= NAVE_HALF + 1 {
            40 + (16.0 * (1.0 - f64::from(c) / 11.5)).round() as i32
        } else if z < CZ {
            34 + (5.0 * (1.0 - f64::from((z - 32).abs()) / 6.5))
                .round()
                .max(0.0) as i32
        } else {
            34 + (5.0 * (1.0 - f64::from((z - 66).abs()) / 6.5))
                .round()
                .max(0.0) as i32
        };
    } else if r <= R0 {
        // Drum to the dome base; the dome rises over it as a height field of the profile.
        zone = Zone::Drum;
        top = Top::Cap;
        h = DRUM_TOP + dome_h(r).round() as i32;
    } else if x < NAVE_END_X {
        top = Top::Tile;
        if c <= NAVE_HALF {
            zone = Zone::Nave;
            h = NAVE_WALL_TOP
                + (f64::from(NAVE_RIDGE - NAVE_WALL_TOP)
                    * (1.0 - f64::from(c) / (f64::from(NAVE_HALF) + 0.5)))
                    .round() as i32;
        } else {
            zone = Zone::Aisle;
            // Lean-to roof rising toward the clerestory.
            let (outer, span) = if z < CZ {
                (26, CZ - NAVE_HALF - 26)
            } else {
                (72, 72 - (CZ + NAVE_HALF))
            };
            let d = (z - outer).abs().min(span);
            h = AISLE_TOP + (4.0 * f64::from(d) / f64::from(span)).round() as i32;
            win = Some((8, 16));
        }
    } else {
        // Tribune ring around the drum: a roof sloping down from the drum foot, then the chapels.
        zone = Zone::Ring;
        top = Top::Tile;
        let base = if r <= 36.0 {
            f64::from(RING_TOP) - (r - R0) * 0.55
        } else {
            28.0
        };
        let mut hh = base;
        for &(ce, cs) in &CHAPELS {
            let d = f64::hypot(e - ce, s - cs);
            if d < CHAPEL_R {
                hh = hh.max(28.0 + 8.0 * (1.0 - (d / CHAPEL_R).powi(2)).sqrt());
            }
        }
        h = hh.round() as i32;
        win = if r > 36.0 {
            Some((10, 20))
        } else {
            Some((31, 37))
        };
    }
    Some(Col { h, top, zone, win })
}

/// A dense cell box: x east, y up, z south.
struct Dense {
    cells: Vec<Mat>,
}

impl Dense {
    fn idx(x: i32, y: i32, z: i32) -> Option<usize> {
        if x < 0 || y < 0 || z < 0 || x >= NX || y >= NY || z >= NZ {
            None
        } else {
            Some(((y * NZ + z) * NX + x) as usize)
        }
    }

    fn get(&self, x: i32, y: i32, z: i32) -> Mat {
        Self::idx(x, y, z).map_or(Mat::Air, |i| self.cells[i])
    }

    fn set(&mut self, x: i32, y: i32, z: i32, m: Mat) {
        if let Some(i) = Self::idx(x, y, z) {
            self.cells[i] = m;
        }
    }
}

fn fixed(blk: Block) -> Mat {
    Mat::Fixed(b(blk))
}

/// Rectangular marble panels: green frames, pink or white fills; `t` along the wall, `m` metres above ground.
fn panel(t: i32, m: i32) -> Block {
    const PW: i32 = 6;
    const PH: i32 = 6;
    if m < 2 {
        return WHITE;
    }
    let mm = m - 2;
    let (lt, ly) = (t.rem_euclid(PW), mm.rem_euclid(PH));
    let bay = t.div_euclid(PW) + mm.div_euclid(PH);
    if lt == 0 || lt == PW - 1 || ly == 0 || ly == PH - 1 {
        GREEN
    } else if bay.rem_euclid(3) == 0 {
        PINK
    } else {
        WHITE
    }
}

/// Whether a dome cell lies on one of the eight ribs (the octagon's vertex lines, about 3 cells wide).
fn rib_cell(dx: i32, dz: i32, r: f64) -> bool {
    let half = r * (std::f64::consts::PI / 8.0).tan();
    face(dx, dz).1.abs() >= half - 1.4
}

/// Fills the height field into the dense box; the dome cells are terracotta with white ribs.
fn raise(d: &mut Dense, cols: &[Option<Col>]) {
    for z in 0..NZ {
        for x in 0..NX {
            let Some(c) = cols[(z * NX + x) as usize] else {
                continue;
            };
            let top_y = GROUND_Y + c.h - 1;
            let (dx, dz) = (x - CX, z - CZ);
            for y in 0..=top_y {
                let m = y - GROUND_Y;
                let mat = if c.zone == Zone::Drum && m >= DRUM_TOP {
                    fixed(if rib_cell(dx, dz, oct(dx, dz)) {
                        WHITE
                    } else {
                        TILE
                    })
                } else if y > top_y - 2 && c.zone != Zone::Drum {
                    match c.top {
                        Top::Tile => fixed(TILE),
                        Top::Cap => fixed(WHITE),
                    }
                } else {
                    Mat::Wall
                };
                d.set(x, y, z, mat);
            }
        }
    }
}

/// Hollows the solid: a cell stays when an empty cell lies within two steps along an axis.
fn hollow(d: &mut Dense) {
    let mut gone = Vec::new();
    for y in GROUND_Y + 1..NY {
        for z in 0..NZ {
            for x in 0..NX {
                if d.get(x, y, z) == Mat::Air {
                    continue;
                }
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
                    d.get(x + a, y + bb, z + c) != Mat::Air
                        && d.get(x + 2 * a, y + 2 * bb, z + 2 * c) != Mat::Air
                });
                if deep {
                    gone.push((x, y, z));
                }
            }
        }
    }
    for (x, y, z) in gone {
        d.set(x, y, z, Mat::Air);
    }
}

/// The lantern above the dome: base, eight piers with dark windows, cornice, cone, gilded ball and cross.
fn lantern(d: &mut Dense) {
    let ring = |d: &mut Dense, m: i32, rad: f64, mat: Mat| {
        for dz in -6..=6 {
            for dx in -6..=6 {
                if oct(dx, dz) <= rad {
                    d.set(CX + dx, GROUND_Y + m, CZ + dz, mat);
                }
            }
        }
    };
    let lb = LANTERN_BASE;
    for m in lb..lb + 2 {
        ring(d, m, 5.2, fixed(WHITE));
    }
    for m in lb + 2..lb + 16 {
        for dz in -6..=6 {
            for dx in -6..=6 {
                let r = oct(dx, dz);
                if r > LANT_R {
                    continue;
                }
                let win_rows = (lb + 5..=lb + 12).contains(&m);
                let mat = if win_rows && face(dx, dz).1.abs() <= 1.2 && r > 2.4 {
                    fixed(GLASS_DARK)
                } else {
                    fixed(WHITE)
                };
                d.set(CX + dx, GROUND_Y + m, CZ + dz, mat);
            }
        }
    }
    ring(d, lb + 16, 5.2, fixed(WHITE));
    ring(d, lb + 17, 3.6, fixed(WHITE));
    ring(d, lb + 18, 2.6, fixed(WHITE));
    ring(d, lb + 19, 1.6, fixed(WHITE));
    ring(d, lb + 20, 1.6, fixed(GILD));
    ring(d, lb + 21, 1.6, fixed(GILD));
    ring(d, lb + 22, 0.5, fixed(GILD));
    for m in lb + 23..=lb + 28 {
        d.set(CX, GROUND_Y + m, CZ, fixed(GILD));
    }
    d.set(CX - 1, GROUND_Y + lb + 26, CZ, fixed(GILD));
    d.set(CX + 1, GROUND_Y + lb + 26, CZ, fixed(GILD));
}

/// Round windows (oculi) in the drum faces: dark glass in a white ring, centred on every face.
fn drum_face(x: i32, y: i32, z: i32, blk: Block) -> Block {
    let m = y - GROUND_Y;
    if !(RING_TOP..DRUM_TOP).contains(&m) {
        return blk;
    }
    let (p, t) = face(x - CX, z - CZ);
    if p < R0 - 3.0 {
        return blk;
    }
    let rr = f64::hypot(t, f64::from(m - 50));
    if rr <= 2.9 {
        GLASS_DARK
    } else if rr <= 4.2 {
        WHITE
    } else {
        blk
    }
}

/// Paints the wall cells: marble panels by the face they show, windows, drum oculi, clerestory rounds.
fn paint(d: &mut Dense, cols: &[Option<Col>]) {
    let mut out: Vec<(i32, i32, i32, Block)> = Vec::new();
    for y in 0..NY {
        for z in 0..NZ {
            for x in 0..NX {
                if d.get(x, y, z) != Mat::Wall {
                    continue;
                }
                let col = cols[(z * NX + x) as usize];
                let m = y - GROUND_Y;
                let ex = d.get(x + 1, y, z) == Mat::Air;
                let wx = d.get(x - 1, y, z) == Mat::Air;
                let nz = d.get(x, y, z - 1) == Mat::Air;
                let sz = d.get(x, y, z + 1) == Mat::Air;
                let (ew, ns) = (ex || wx, nz || sz);
                let diag_ok = col.is_some_and(|c| matches!(c.zone, Zone::Drum | Zone::Ring));
                let t = if ew && !ns {
                    Some((z, 1.0))
                } else if ns && !ew {
                    Some((x, 1.0))
                } else if ew && ns && diag_ok {
                    let along = if (ex && sz) || (wx && nz) {
                        x - z
                    } else {
                        x + z
                    };
                    Some((along, std::f64::consts::SQRT_2))
                } else {
                    None
                };
                let mut blk = WHITE;
                if let (Some((tc, k)), Some(c)) = (t, col) {
                    let tt = (f64::from(tc) / k).floor() as i32;
                    blk = panel(tt, m);
                    if let Some((lo, hi)) = c.win.filter(|_| tt.div_euclid(6).rem_euclid(2) == 0) {
                        let lt = tt.rem_euclid(6);
                        if m >= lo - 1 && m <= hi + 1 && (lt == 1 || lt == 4) {
                            blk = WHITE;
                        }
                        if m >= lo && m <= hi && (lt == 2 || lt == 3) {
                            blk = GLASS_DARK;
                        }
                    }
                    if c.zone == Zone::Drum {
                        blk = drum_face(x, y, z, blk);
                    }
                    if c.zone == Zone::Nave && m > 29 {
                        // Round clerestory windows, one per 12 m bay.
                        let (cx, cy) = (f64::from(tt.rem_euclid(12)) - 5.5, f64::from(m - 33));
                        if cx * cx + cy * cy <= 5.0 {
                            blk = GLASS_DARK;
                        }
                    }
                }
                out.push((x, y, z, blk));
            }
        }
    }
    for (x, y, z, blk) in out {
        d.set(x, y, z, fixed(blk));
    }
}

/// Facade work: portals, rose window, pilasters, pinnacles (applied over the painted cells).
fn facade(d: &mut Dense) {
    let dark = fixed(DEEPSLATE);
    // Portals: (centre z, half width, height); a pointed head, one block deep with a dark back.
    for &(zc, hw, hh) in &[(CZ, 3, 14), (32, 2, 10), (66, 2, 10)] {
        for z in zc - hw..=zc + hw {
            let u = f64::from((z - zc).abs()) / (f64::from(hw) + 0.5);
            let lim = hh - (3.0 * u * u).round() as i32;
            for y in GROUND_Y..GROUND_Y + lim {
                for x in 1..=4 {
                    if d.get(x, y, z) != Mat::Air {
                        d.set(x, y, z, if x >= 4 { dark } else { Mat::Air });
                    }
                }
            }
        }
    }
    // Rose window over the central portal.
    for z in CZ - 5..=CZ + 5 {
        for y in GROUND_Y + 32..=GROUND_Y + 44 {
            let rr = f64::hypot(f64::from(z - CZ), f64::from(y - GROUND_Y - 38));
            for x in 1..=4 {
                if d.get(x, y, z) == Mat::Air {
                    continue;
                }
                if rr <= 3.0 {
                    d.set(x, y, z, fixed(GLASS_DARK));
                } else if rr <= 4.4 {
                    d.set(x, y, z, fixed(WHITE));
                }
            }
        }
    }
    // Pilasters between the three bays, with pinnacles on their heads.
    for &zc in &[CZ - NAVE_HALF - 1, CZ + NAVE_HALF + 1] {
        for y in GROUND_Y..GROUND_Y + 44 {
            for z in zc - 1..=zc {
                for x in 1..=4 {
                    if d.get(x, y, z) != Mat::Air {
                        d.set(x, y, z, fixed(WHITE));
                    }
                }
            }
        }
        for y in GROUND_Y + 40..GROUND_Y + 46 {
            for z in zc - 1..=zc {
                for x in 3..=4 {
                    d.set(x, y, z, fixed(WHITE));
                }
            }
        }
    }
}

pub fn build() -> PalettizedSchematic {
    let mut cols: Vec<Option<Col>> = Vec::with_capacity((NX * NZ) as usize);
    for z in 0..NZ {
        for x in 0..NX {
            cols.push(column(x, z));
        }
    }
    let mut d = Dense {
        cells: vec![Mat::Air; (NX * NY * NZ) as usize],
    };
    raise(&mut d, &cols);
    hollow(&mut d);
    paint(&mut d, &cols);
    facade(&mut d);
    lantern(&mut d);
    let mut g = Grid::default();
    for y in 0..NY {
        for z in 0..NZ {
            for x in 0..NX {
                match d.get(x, y, z) {
                    Mat::Air => {}
                    Mat::Wall => g.set(x, y, z, b(WHITE)),
                    Mat::Fixed(p) => g.set(x, y, z, p),
                }
            }
        }
    }
    finish(&g)
}
