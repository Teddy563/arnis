//! Tokyo Skytree (Tokyo, Q57965) at one block per metre, x east, y up, z south.
//!
//! 634 m tall (Wikipedia/Wikidata). The plan is an equilateral triangle (68 m a side, Nikken Sekkei
//! via Wikipedia) with rounded corners that becomes a circle by about 315 m. Its outline is rotated
//! 6.2 degrees (the OSM base part way 557938593: one side runs almost east-west, parallel to the
//! Kita-jukken canal, so one corner points just west of north). Below the deck the silhouette is
//! the concave "sori" curve; above it the shaft narrows along the convex "mukuri" curve. Three legs
//! rise into one round shaft. The shell is a hollow white lattice (diagonal X members, ring beams and corner
//! legs) around a light-grey concrete core. The Tembo Deck (340-350 m) is a thick silver drum on
//! the shaft; above it a narrow lattice core (R 8 to 6) rises to the slim Tembo Galleria ring
//! (445-450 m) and a lattice cone to 500 m, where the banded cylindrical gain tower (R 4.5) goes up to
//! 634 m. Lattice members are drawn face-connected (diagonals as staircases with connectors).

use super::kit::*;
use std::f64::consts::PI;

/// Point on the ground the model anchor is pinned to.
pub const LAT: f64 = 35.710040;
pub const LON: f64 = 139.810724;
/// OSM elements the model replaces besides those tagged `wikidata=Q57965`.
pub const OSM_IDS: &[(&str, u64)] = &[("way", 288269148), ("way", 362351414), ("way", 362351415)];
/// Model XZ that lands on (`LAT`, `LON`): the middle of the cell the tower is centred on.
pub const ANCHOR_X: f64 = C as f64 + 0.5;
pub const ANCHOR_Z: f64 = C as f64 + 0.5;
/// Model layer at ground level (layers below are dug in) and the shift against the sampled ground.
pub const GROUND_Y: i32 = 1;
pub const GROUND_OFFSET: i32 = 0;
/// Blocks marking the interior that is dug out; empty digs out every column the model covers.
pub const INTERIOR_MARKER: &[Block] = &[];
pub const GROUND_OVERLAP: i32 = 0;
/// Half extents (m) of the box around the anchor whose OSM buildings the model hides.
pub const SUPPRESS_HALF_X: f64 = 34.0;
pub const SUPPRESS_HALF_Z: f64 = 34.0;
/// Farthest the model reaches from the anchor (m), and its height above `GROUND_Y` (top layer + 1 - GROUND_Y).
pub const REACH_M: i32 = 43;
pub const HEIGHT: i32 = TOP + 1;

/// Model cell the tower axis sits in (both x and z).
const C: i32 = 44;
/// Height of the tip above the ground, in metres; the last layer is `TOP`.
const TOP: i32 = 633;
/// Side of the base triangle and its circumradius.
const BASE_SIDE: f64 = 68.0;
/// The corners of the footprint are rounded: their reach is capped at this share of the sharp corner.
const CORNER_ROUND: f64 = 0.955;
const BASE_CIRCUM: f64 = BASE_SIDE / 1.732_050_8;
/// Mean radius of the round shaft once the triangle has become a circle, and of the base.
const SHAFT_R: f64 = 14.5;
const BASE_MEAN_R: f64 = BASE_CIRCUM * 0.75;
/// Height where the plan is fully round (about 315 m), and where the concave sori curve ends (Tembo Deck).
const ROUND_H: f64 = 315.0;
const SORI_TOP: f64 = 350.0;
/// Direction (radians, x east, z south) of one corner of the triangle: north, turned 6.2 degrees west.
const CORNER_DIR: f64 = -PI / 2.0 - 6.2 * PI / 180.0;
/// Tembo Deck floors (m), outer radius, Tembo Galleria floor and roof (m).
const DECK_FLOORS: [i32; 3] = [340, 345, 350];
const DECK_R: f64 = 21.0;
/// Top of the deck drum's upper taper.
const DECK_TAPER_TOP: i32 = 364;
const GAL_FLOOR: i32 = 445;
const GAL_ROOF: i32 = 450;
/// Top of the lattice body; the gain tower stands above it.
const BODY_TOP: i32 = 500;
/// Outer radius of the gain tower cylinder, up to `GAIN_TOP`, then it tapers to the mast.
const GAIN_R: f64 = 4.5;
const GAIN_TOP: i32 = 606;
const GAIN_TAPER_TOP: i32 = 624;
/// Radius of the concrete core (outer face) below and above the Tembo Deck.
const CORE_R: f64 = 4.4;
const CORE_R_UP: f64 = 3.4;

fn core_r(h: i32) -> f64 {
    if h <= SORI_TOP as i32 {
        CORE_R
    } else {
        CORE_R_UP
    }
}

const WHITE: Block = WHITE_CONCRETE;
const WHITE_DARK: Block = CALCITE;
const BEAM: Block = SNOW_BLOCK;

pub fn build() -> PalettizedSchematic {
    let mut g = Grid::default();
    lattice(&mut g);
    core(&mut g);
    spokes(&mut g);
    plinth(&mut g);
    tembo_deck(&mut g);
    tembo_galleria(&mut g);
    gain_tower(&mut g);
    finish(&g)
}

fn smooth(t: f64) -> f64 {
    let t = t.clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// Mean outer radius of the tower body at height `h` (the "sori" curve below the deck, a narrow
/// lattice core between the decks and a slim cone up to the gain tower).
fn mean_radius(h: f64) -> f64 {
    if h <= SORI_TOP {
        SHAFT_R + (BASE_MEAN_R - SHAFT_R) * (1.0 - h / SORI_TOP).powf(2.3)
    } else if h <= DECK_TAPER_TOP as f64 {
        SHAFT_R + (8.0 - SHAFT_R) * smooth((h - SORI_TOP) / (DECK_TAPER_TOP as f64 - SORI_TOP))
    } else if h <= GAL_ROOF as f64 {
        8.0 - 1.8 * (h - DECK_TAPER_TOP as f64) / (GAL_ROOF - DECK_TAPER_TOP) as f64
    } else if h <= BODY_TOP as f64 {
        6.2 - 1.6 * (h - GAL_ROOF as f64) / (BODY_TOP - GAL_ROOF) as f64
    } else {
        0.0
    }
}

/// How round the plan is at height `h`: 0 a triangle, 1 a circle.
fn roundness(h: f64) -> f64 {
    smooth(h / ROUND_H)
}

/// Outer radius of the plan at height `h` in direction `theta`: a triangle morphing to a circle.
fn outer_radius(h: f64, theta: f64) -> f64 {
    let rm = mean_radius(h);
    let t = roundness(h).min(1.0);
    let third = 2.0 * PI / 3.0;
    let d = (theta - CORNER_DIR).rem_euclid(third) - third / 2.0;
    let tri = (rm * 1.333 * 0.5 / d.cos()).min(rm * 1.333 * CORNER_ROUND);
    tri * (1.0 - t) + rm * t
}

/// Number of lattice bays around the plan at height `h`.
fn bays(h: i32) -> f64 {
    if h < 350 {
        12.0
    } else {
        8.0
    }
}

/// Accumulated phase of the diagonals so their slope stays about the same as the bays narrow.
fn diagonal_phase() -> Vec<f64> {
    let mut phase = vec![0.0; (BODY_TOP + 2) as usize];
    for h in 1..phase.len() {
        let r = mean_radius(h as f64).max(1.0);
        let bay = 2.0 * PI * r / bays(h as i32);
        phase[h] = phase[h - 1] + 1.0 / (1.1 * bay).max(1.0);
    }
    phase
}

/// In order: which of two equally near cells a joint takes must not change from run to run.
type Cells = std::collections::BTreeMap<(i32, i32), u8>;

/// The whole lattice shell, layer by layer, then made face-connected between layers.
fn lattice(g: &mut Grid) {
    let phase = diagonal_phase();
    let mut layers: Vec<Cells> = (0..=BODY_TOP)
        .map(|h| lattice_layer(h, phase[h as usize]))
        .collect();
    for h in 1..layers.len() {
        connect(&mut layers, h);
    }
    for (h, cells) in layers.iter().enumerate() {
        for (&(dx, dz), &k) in cells {
            let block = match k {
                0 => BEAM,
                1 => WHITE_DARK,
                _ => WHITE,
            };
            g.set(C + dx, GROUND_Y + h as i32, C + dz, b(block));
        }
    }
}

/// Make every in-plane component of layer `h` touch layer `h - 1` by a face, adding connector cells to `h - 1`.
fn connect(layers: &mut [Cells], h: usize) {
    let cur: Vec<(i32, i32)> = layers[h].keys().copied().collect();
    let mut seen = std::collections::HashSet::new();
    for &start in &cur {
        if seen.contains(&start) {
            continue;
        }
        let mut comp = vec![start];
        seen.insert(start);
        let mut i = 0;
        while i < comp.len() {
            let (x, z) = comp[i];
            i += 1;
            for n in [(x + 1, z), (x - 1, z), (x, z + 1), (x, z - 1)] {
                if layers[h].contains_key(&n) && seen.insert(n) {
                    comp.push(n);
                }
            }
        }
        if comp.iter().any(|c| layers[h - 1].contains_key(c)) {
            continue;
        }
        // Nearest cell of the layer below within a small window, for any member of the component.
        #[allow(clippy::type_complexity)]
        let mut best: Option<(i32, (i32, i32), (i32, i32))> = None;
        for &(x, z) in &comp {
            for dz in -6..=6i32 {
                for dx in -6..=6i32 {
                    let p = (x + dx, z + dz);
                    if layers[h - 1].contains_key(&p) {
                        let d = dx.abs() + dz.abs();
                        if best.is_none_or(|(bd, _, _)| d < bd) {
                            best = Some((d, (x, z), p));
                        }
                    }
                }
            }
        }
        if let Some((_, (x, z), (px, pz))) = best {
            // L-shaped run of connector cells in layer h - 1 from below the member to the found cell.
            let (mut cx, mut cz) = (x, z);
            layers[h - 1].entry((cx, cz)).or_insert(2);
            while cx != px {
                cx += (px - cx).signum();
                layers[h - 1].entry((cx, cz)).or_insert(2);
            }
            while cz != pz {
                cz += (pz - cz).signum();
                layers[h - 1].entry((cx, cz)).or_insert(2);
            }
        } else if comp.len() <= 8 {
            for c in &comp {
                layers[h].remove(c);
            }
        }
    }
}

/// One horizontal slice of the lattice shell: diagonals, ring beams and the three corner legs.
fn lattice_layer(h: i32, phase: f64) -> Cells {
    let mut out = Cells::new();
    let hf = h as f64;
    let rm = mean_radius(hf);
    if rm <= 0.0 {
        return out;
    }
    let rmax = rm * 1.4 + 2.0;
    let reach = rmax.ceil() as i32;
    let thick = if h > GAL_ROOF { 1.9 } else { 1.7 };
    let ring_level = h % 25 == 0 && h > 0;
    let n = bays(h);
    for dz in -reach..=reach {
        for dx in -reach..=reach {
            let (fx, fz) = (dx as f64, dz as f64);
            let r = (fx * fx + fz * fz).sqrt();
            let theta = fz.atan2(fx);
            let ro = outer_radius(hf, theta);
            if r > ro + 0.5 || r < ro - thick {
                continue;
            }
            let inner = r < ro - thick * 0.5;
            let q = theta / (2.0 * PI) * n;
            let width = 1.7 / (2.0 * PI * ro / n);
            let a = (q + phase).rem_euclid(1.0);
            let c = (q - phase).rem_euclid(1.0);
            let diag = a < width || c < width;
            let leg = on_leg(hf, fx, fz, theta, ro);
            let kind = if ring_level && !inner {
                0
            } else if leg {
                if (dx + dz + h / 6) % 5 == 0 {
                    1
                } else {
                    2
                }
            } else if diag {
                if inner {
                    1
                } else {
                    2
                }
            } else {
                continue;
            };
            out.insert((dx, dz), kind);
        }
    }
    out
}

/// Whether the cell lies on one of the three corner legs of the triangular foot.
fn on_leg(h: f64, fx: f64, fz: f64, theta: f64, ro: f64) -> bool {
    if roundness(h) > 0.55 {
        return false;
    }
    let third = 2.0 * PI / 3.0;
    let k = ((theta - CORNER_DIR) / third).round();
    let corner = CORNER_DIR + k * third;
    // Distance from the line through the axis and the corner.
    let across = (fx * corner.sin() - fz * corner.cos()).abs();
    let along = fx * corner.cos() + fz * corner.sin();
    let corner_r = outer_radius(h, corner);
    across < 1.6 && along > corner_r * 0.0 && along > ro * 0.5
}

/// The light-grey concrete core (the shinbashira), hollow, up to the top of the lattice body.
fn core(g: &mut Grid) {
    let reach = CORE_R.ceil() as i32 + 1;
    for h in 0..=BODY_TOP {
        let cr = core_r(h);
        for dz in -reach..=reach {
            for dx in -reach..=reach {
                let r = ((dx * dx + dz * dz) as f64).sqrt();
                if r <= cr && r > cr - 1.3 {
                    let block = if h % 40 == 0 {
                        LIGHT_GRAY_CONCRETE
                    } else {
                        POLISHED_ANDESITE
                    };
                    g.set(C + dx, GROUND_Y + h, C + dz, b(block));
                }
            }
        }
    }
}

/// Radial beams tying the core to the shell every 40 m, three of them along the corners.
fn spokes(g: &mut Grid) {
    for h in (40..=BODY_TOP).step_by(40) {
        if (h as f64) > ROUND_H + 100.0 || (326..=364).contains(&h) {
            continue;
        }
        for k in 0..3 {
            let a = CORNER_DIR + k as f64 * 2.0 * PI / 3.0;
            let rr = outer_radius(h as f64, a) - 0.2;
            let mut s = core_r(h) - 1.0;
            let mut prev: Option<(i32, i32)> = None;
            while s < rr {
                let (x, z) = ((s * a.cos()).round() as i32, (s * a.sin()).round() as i32);
                if let Some((px, pz)) = prev {
                    if px != x && pz != z {
                        g.set(C + x, GROUND_Y + h, C + pz, b(WHITE_DARK));
                    }
                }
                g.set(C + x, GROUND_Y + h, C + z, b(WHITE_DARK));
                prev = Some((x, z));
                s += 0.35;
            }
        }
    }
}

/// Foundation ring under the legs (layer 0, below ground level).
fn plinth(g: &mut Grid) {
    let reach = (BASE_CIRCUM + 4.0) as i32;
    for dz in -reach..=reach {
        for dx in -reach..=reach {
            let r = ((dx * dx + dz * dz) as f64).sqrt();
            let theta = (dz as f64).atan2(dx as f64);
            let ro = outer_radius(0.0, theta);
            if r <= ro + 1.0 && r >= ro - 4.0 {
                g.set(C + dx, 0, C + dz, b(SMOOTH_STONE));
            }
        }
    }
}

/// A flat disc of blocks between two radii at layer `y`.
fn disc(g: &mut Grid, y: i32, r0: f64, r1: f64, part: Part) {
    let reach = r1.ceil() as i32;
    for dz in -reach..=reach {
        for dx in -reach..=reach {
            let r = ((dx * dx + dz * dz) as f64).sqrt();
            if r >= r0 && r <= r1 {
                g.set(C + dx, y, C + dz, part);
            }
        }
    }
}

/// A thin sloped shell whose outer radius is `radius(y)`, between layers `y0..=y1`.
fn cone(g: &mut Grid, y0: i32, y1: i32, radius: impl Fn(i32) -> f64, thick: f64, part: Part) {
    for y in y0..=y1 {
        let ro = radius(y);
        disc(g, GROUND_Y + y, (ro - thick).max(0.0), ro, part);
    }
}

/// Tembo Deck: thick silver drum (flared underside, three floors, tapered top), about 1.5x the shaft.
fn tembo_deck(g: &mut Grid) {
    let (lo, hi) = (DECK_FLOORS[0], DECK_FLOORS[2]);
    let flare0 = lo - 14;
    let r0 = mean_radius(flare0 as f64);
    cone(
        g,
        flare0,
        lo - 1,
        |y| r0 + (DECK_R - r0) * (y - flare0 + 1) as f64 / 14.0,
        1.8,
        b(SMOOTH_STONE),
    );
    for &f in &DECK_FLOORS {
        disc(g, GROUND_Y + f, 0.0, DECK_R, b(LIGHT_GRAY_CONCRETE));
    }
    // Drum wall: silver stone with two tinted window bands, no dark ring.
    for y in lo..=hi + 1 {
        let window = [lo + 1, lo + 2, lo + 3, lo + 6, lo + 7, lo + 8].contains(&y);
        let wall = if window {
            b(TINTED_GLASS)
        } else {
            b(SMOOTH_STONE)
        };
        disc(g, GROUND_Y + y, DECK_R - 1.3, DECK_R, wall);
    }
    disc(g, GROUND_Y + hi + 1, 0.0, DECK_R, b(SMOOTH_STONE));
    let t0 = hi + 2;
    let span = (DECK_TAPER_TOP - t0 + 1) as f64;
    let rt = mean_radius(DECK_TAPER_TOP as f64) + 0.8;
    cone(
        g,
        t0,
        DECK_TAPER_TOP,
        |y| DECK_R - (DECK_R - rt) * smooth((y - t0 + 1) as f64 / span),
        1.8,
        b(SMOOTH_STONE),
    );
}

/// Glass wall between layers `y0..=y1` with dark mullions every `every` of the 72 angular steps.
fn glazing(
    g: &mut Grid,
    y0: i32,
    y1: i32,
    radius: impl Fn(i32) -> f64,
    thick: f64,
    every: usize,
    glass: Block,
) {
    for y in y0..=y1 {
        let ro = radius(y);
        let reach = (ro + 2.0).ceil() as i32;
        for dz in -reach..=reach {
            for dx in -reach..=reach {
                let r = ((dx * dx + dz * dz) as f64).sqrt();
                if r > ro || r < ro - thick - 0.4 {
                    continue;
                }
                let a = (dz as f64).atan2(dx as f64);
                let idx = ((a + PI) / (2.0 * PI) * 72.0).floor() as usize;
                let post = idx.is_multiple_of(every);
                let part = if post { b(BLACK_CONCRETE) } else { b(glass) };
                g.set(C + dx, GROUND_Y + y, C + dz, part);
            }
        }
    }
}

/// Tembo Galleria: slim ring floor, sloping outward-leaning glass, roof and sloped cap.
fn tembo_galleria(g: &mut Grid) {
    let (lo, hi) = (GAL_FLOOR, GAL_ROOF);
    let rg = |y: i32| 9.6 + 1.6 * (y - lo) as f64 / (hi - lo) as f64;
    let r_in = core_r(lo) - 1.3;
    disc(g, GROUND_Y + lo, r_in, rg(lo) + 0.4, b(LIGHT_GRAY_CONCRETE));
    glazing(g, lo + 1, hi - 1, rg, 1.2, 6, GLASS);
    disc(g, GROUND_Y + hi, r_in, rg(hi) + 0.4, b(WHITE));
    cone(
        g,
        hi + 1,
        hi + 4,
        |y| rg(hi) - 0.5 - (rg(hi) - 7.0) * (y - hi) as f64 / 4.0,
        1.7,
        b(WHITE),
    );
}

/// Cap of the lattice body and the banded cylindrical gain tower with its mast to the tip.
fn gain_tower(g: &mut Grid) {
    let band = |h: i32| {
        if (h / 9) % 2 == 0 {
            WHITE
        } else {
            SMOOTH_STONE
        }
    };
    // Solid cap joins the lattice cone to the cylinder.
    for h in BODY_TOP..=BODY_TOP + 1 {
        disc(g, GROUND_Y + h, 0.0, GAIN_R + 0.6, b(WHITE));
    }
    for h in (BODY_TOP + 2)..=GAIN_TAPER_TOP {
        let ro = if h <= GAIN_TOP {
            GAIN_R
        } else {
            GAIN_R - (GAIN_R - 2.0) * (h - GAIN_TOP) as f64 / (GAIN_TAPER_TOP - GAIN_TOP) as f64
        };
        disc(g, GROUND_Y + h, (ro - 1.7).max(0.0), ro, b(band(h)));
    }
    // Floors inside the cylinder and two maintenance galleries with rails.
    for h in [520, 560, 600, GAIN_TAPER_TOP] {
        disc(
            g,
            GROUND_Y + h,
            0.0,
            if h == GAIN_TAPER_TOP { 2.0 } else { GAIN_R },
            b(WHITE_DARK),
        );
    }
    for (h, rr) in [(530, 6.4), (578, 5.8)] {
        disc(g, GROUND_Y + h, GAIN_R - 1.0, rr + 0.7, b(WHITE_DARK));
        for k in 0..32 {
            let a = k as f64 * PI / 16.0;
            let (x, z) = ((rr * a.cos()).round() as i32, (rr * a.sin()).round() as i32);
            g.set(C + x, GROUND_Y + h + 1, C + z, Part::Joined(IRON_BARS));
        }
    }
    // Mast through the gain tower to the tip.
    for h in (BODY_TOP + 2)..=TOP {
        let y = GROUND_Y + h;
        if h <= TOP - 12 {
            g.fill((C, C + 1), (y, y), (C, C + 1), b(WHITE));
        } else {
            g.set(C, y, C, Part::Joined(IRON_BARS));
        }
    }
}
