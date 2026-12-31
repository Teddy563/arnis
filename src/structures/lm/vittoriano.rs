//! Altare della Patria / Vittoriano (Rome, Q506234) at one block per metre, x east, y up, z south.
//!
//! Sacconi's national monument (1911-35) in white Botticino marble: 135 m wide, 130 m deep, 70 m to the
//! top of the propylaea, 81 m with the two bronze quadrigae (Wikipedia, "Vittoriano"; Wikidata Q506234).
//! Seen from Piazza Venezia (it faces north-north-west): a broad stair up to the Altare with the statue of
//! Roma before its golden niche, two flanking flights up to the terrace of the gilded equestrian statue of
//! Victor Emmanuel II (12 m on a high pedestal), a second stair up to the high terrace carrying the curved
//! colonnade of 16 Corinthian columns (15 m, concave toward the piazza) closed at both ends by a temple-like
//! propylaeum with a four-column peristyle, tall attic and a bronze quadriga with winged Victory.
//!
//! Orientation: the mapped parts (OSM relation 1849830 and its building:parts) are symmetric about an axis
//! running 163 degrees (east toward south); the front (stairs) faces the opposite normal, 17 degrees west of
//! north. The model is drawn straight on the world grid: every cell centre is turned back into the monument
//! frame (`du` across the axis, `v` toward the front) and tested analytically, so the curved colonnade,
//! the columns and the rotated walls come out clean with no resampling. Cells stay inside the mapped outline.
//! Heights (est. from photos where no source): terraces 10 / 24 / 40 m, columns 15 m (Wikipedia), attic top
//! 70 m, quadrigae to 81 m (Wikipedia).

use super::kit::*;

/// Point on the ground the model anchor is pinned to: the monument axis at the middle of the outline's
/// symmetry (du 3.5 m east of the site point's frame origin, v 0).
pub const LAT: f64 = 41.894713;
pub const LON: f64 = 12.483016;
/// OSM elements the model replaces besides those tagged `wikidata=Q506234`.
pub const OSM_IDS: &[(&str, u64)] = &[];
/// Model XZ (cell centre of the axis point) that lands on (`LAT`, `LON`).
pub const ANCHOR_X: f64 = AX as f64;
pub const ANCHOR_Z: f64 = AZ as f64;
/// Model layer at ground level (layers below are dug in) and the shift against the sampled ground.
pub const GROUND_Y: i32 = 2;
pub const GROUND_OFFSET: i32 = 0;
/// Blocks marking the interior that is dug out; empty digs out every column the model covers.
pub const INTERIOR_MARKER: &[Block] = &[];
pub const GROUND_OVERLAP: i32 = 0;
/// Half extents (m) of the box around the anchor whose OSM buildings the model hides (the monument's
/// building:parts all have their centroid inside; the Aracoeli church and the Risorgimento museum do not).
pub const SUPPRESS_HALF_X: f64 = 76.0;
pub const SUPPRESS_HALF_Z: f64 = 76.0;
/// Farthest the model reaches from the anchor (m), and its height above `GROUND_Y` (top layer + 1 - GROUND_Y).
pub const REACH_M: i32 = 92;
pub const HEIGHT: i32 = 81;

/// Anchor cell and the turn of the monument axis (degrees, east toward south).
const AX: i32 = 108;
const AZ: i32 = 108;
const THETA_DEG: f64 = 163.0;

/// Terrace heights above the ground (m = layers): Altare terrace, statue terrace, colonnade terrace.
const H1: i32 = 10;
const H2: i32 = 24;
const H3: i32 = 40;
/// Column height (m): base, shaft and capital; the entablature follows.
const COL_H: i32 = 15;
/// First layer above the attic cornice (the quadriga base).
const ATTIC_TOP: i32 = 70;

/// Mapped outline (OSM relation 1849830) in the monument frame: (du, v) metres from the axis point, v toward
/// the front.
const OUTLINE: [(f64, f64); 89] = [
    (-63.1, -82.8),
    (-51.6, -82.4),
    (-44.9, -82.1),
    (-39.6, -81.9),
    (-36.2, -81.8),
    (-36.6, -77.1),
    (-37.8, -62.8),
    (-38.0, -61.0),
    (-15.1, -61.3),
    (-4.4, -60.5),
    (-2.2, -60.3),
    (2.1, -59.9),
    (2.7, -60.7),
    (42.6, -58.9),
    (43.4, -65.1),
    (46.7, -64.2),
    (48.6, -63.7),
    (49.0, -70.5),
    (69.5, -66.4),
    (70.0, -64.4),
    (69.9, -60.7),
    (69.9, -26.1),
    (64.4, -26.0),
    (64.4, -19.3),
    (64.5, -2.0),
    (57.7, -2.0),
    (57.7, 2.2),
    (56.5, 2.2),
    (56.5, 11.8),
    (56.4, 16.7),
    (56.5, 22.4),
    (56.5, 39.6),
    (54.3, 39.6),
    (45.4, 39.6),
    (36.8, 39.7),
    (33.7, 39.7),
    (31.9, 42.1),
    (28.8, 44.7),
    (24.3, 47.2),
    (21.8, 48.1),
    (19.2, 48.5),
    (19.2, 54.7),
    (19.2, 61.4),
    (19.2, 66.4),
    (19.3, 72.8),
    (19.4, 73.7),
    (23.3, 73.8),
    (23.3, 79.0),
    (19.3, 78.9),
    (19.3, 76.9),
    (14.1, 76.9),
    (-13.3, 76.8),
    (-19.0, 76.8),
    (-18.9, 78.7),
    (-22.5, 78.8),
    (-22.5, 76.7),
    (-22.5, 74.5),
    (-19.0, 74.5),
    (-19.0, 72.4),
    (-18.9, 66.3),
    (-19.0, 60.5),
    (-18.9, 54.3),
    (-19.0, 48.6),
    (-21.6, 48.1),
    (-24.2, 47.5),
    (-27.0, 46.1),
    (-29.7, 44.1),
    (-31.7, 41.9),
    (-33.1, 40.0),
    (-37.6, 40.0),
    (-44.9, 40.0),
    (-53.4, 40.1),
    (-56.4, 40.1),
    (-56.6, 21.3),
    (-56.5, 11.7),
    (-56.6, 5.3),
    (-56.8, -3.9),
    (-62.8, -4.1),
    (-62.8, -17.3),
    (-62.9, -18.9),
    (-62.8, -29.5),
    (-65.8, -29.6),
    (-75.2, -29.6),
    (-75.6, -52.9),
    (-72.9, -52.9),
    (-73.1, -80.7),
    (-70.1, -80.6),
    (-63.1, -80.5),
    (-63.1, -82.8),
];
/// Cells stay this far inside the outline (m).
const MARGIN: f64 = 1.2;

/// Colonnade: the front column line is an arc of this radius whose centre lies on the axis in front.
const ARC_R: f64 = 160.0;
const ARC_CV: f64 = 121.4;
/// Column spacing (m) and portico depth (front column line to the back of the rear wall).
const COL_STEP: f64 = 4.2;
const PORTICO_DEPTH: f64 = 7.4;
/// Propylaea: centre across the axis, centre v, half width of the stylobate, ring of columns, core wall, attic.
const PROP_DU: f64 = 46.25;
const PROP_V: f64 = -42.5;
const PROP_HALF: f64 = 11.75;
const PROP_RING: f64 = 10.4;
const PROP_CORE: f64 = 8.2;
const PROP_ATTIC: f64 = 9.2;

const MARBLE: Block = SMOOTH_QUARTZ;
const MARBLE_STAIRS: Block = SMOOTH_QUARTZ_STAIRS;
const COURSE: Block = QUARTZ_BRICKS;
const TRIM: Block = CHISELED_QUARTZ_BLOCK;
const SHAFT: Block = QUARTZ_PILLAR;
const BRONZE: Block = WAXED_EXPOSED_COPPER;
const GILD: Block = GOLD_BLOCK;

/// A world cell's place in the monument frame.
#[derive(Clone, Copy)]
struct Loc {
    du: f64,
    v: f64,
}

/// Monument frame (du across, v toward the front) of the centre of world cell (x, z).
fn loc(x: i32, z: i32) -> Loc {
    let (s, c) = THETA_DEG.to_radians().sin_cos();
    let (e, n) = ((x - AX) as f64, (z - AZ) as f64);
    Loc {
        du: e * c + n * s,
        v: -e * s + n * c,
    }
}

/// World cell nearest to a monument-frame point.
fn cell(du: f64, v: f64) -> (i32, i32) {
    let (s, c) = THETA_DEG.to_radians().sin_cos();
    (
        (AX as f64 + du * c - v * s).round() as i32,
        (AZ as f64 + du * s + v * c).round() as i32,
    )
}

/// Signed distance inside the mapped outline (negative outside).
fn depth(l: Loc) -> f64 {
    let n = OUTLINE.len();
    let mut inside = false;
    let mut best = f64::MAX;
    for i in 0..n {
        let ((x1, z1), (x2, z2)) = (OUTLINE[i], OUTLINE[(i + 1) % n]);
        if (z1 > l.v) != (z2 > l.v) && l.du < (x2 - x1) * (l.v - z1) / (z2 - z1) + x1 {
            inside = !inside;
        }
        let (ex, ez) = (x2 - x1, z2 - z1);
        let t = (((l.du - x1) * ex + (l.v - z1) * ez) / (ex * ex + ez * ez)).clamp(0.0, 1.0);
        best = best.min(f64::hypot(l.du - (x1 + t * ex), l.v - (z1 + t * ez)));
    }
    if inside {
        best
    } else {
        -best
    }
}

/// Front column line of the colonnade at a given offset across the axis.
fn arc_v(du: f64) -> f64 {
    ARC_CV - (ARC_R * ARC_R - du * du).sqrt()
}

/// Terrain height (layers above the ground) of the terraced mass at a point, 0 where there is none, and
/// whether the surface is a flight of steps.
fn terrain(l: Loc) -> (i32, bool) {
    let a = l.du.abs();
    let v = l.v;
    let amax = if v < -29.5 { 58.6 } else { 56.0 };
    if a > amax || v > 75.5 || v < -60.0 {
        return (0, false);
    }
    if v > 48.5 {
        // central flight from the piazza to the Altare terrace
        return if a <= 18.4 {
            (H1.min(1 + ((75.5 - v) / 2.8) as i32), true)
        } else {
            (0, false)
        };
    }
    if v >= 40.0 {
        return (if a <= 34.0 { H1 } else { 0 }, false);
    }
    if v >= 33.0 {
        // front of the Altare terrace, the two flanking flights, the lower wings
        return if a <= 19.0 {
            (H1, false)
        } else if a <= 34.0 {
            (H1 + ((40.0 - v) / 2.0) as i32, true)
        } else {
            (16, false)
        };
    }
    if v >= 12.0 {
        // the Altare block behind the niche, flights, wings
        return if a <= 19.0 {
            (H2, false)
        } else if a <= 34.0 {
            ((H1 + ((40.0 - v) / 2.0) as i32).min(H2), true)
        } else {
            (16, false)
        };
    }
    // vertical marble wall (16 m) carrying the colonnade terrace
    if v >= -16.0 {
        return (H2, false);
    }
    (H3, false)
}

/// Heightfield of the whole footprint on the world grid, with flags for step surfaces.
struct Field {
    n: usize,
    h: Vec<i32>,
    steps: Vec<bool>,
}

impl Field {
    fn new() -> Field {
        let n = 2 * AX as usize + 1;
        let mut f = Field {
            n,
            h: vec![0; n * n],
            steps: vec![false; n * n],
        };
        for x in 0..n {
            for z in 0..n {
                let l = loc(x as i32, z as i32);
                if l.du.abs() > 60.0 || l.v.abs() > 80.0 || depth(l) < MARGIN {
                    continue;
                }
                let (h, st) = terrain(l);
                f.h[x * n + z] = h;
                f.steps[x * n + z] = st;
            }
        }
        f
    }

    fn at(&self, x: i32, z: i32) -> i32 {
        if x < 0 || z < 0 || x >= self.n as i32 || z >= self.n as i32 {
            0
        } else {
            self.h[x as usize * self.n + z as usize]
        }
    }

    fn step(&self, x: i32, z: i32) -> bool {
        self.steps[x as usize * self.n + z as usize]
    }
}

/// The terraced mass: foundation, shell walls two thick, a two-thick top, string courses on the faces,
/// stair blocks on the flights.
fn mass(g: &mut Grid, f: &Field) {
    for x in 0..f.n as i32 {
        for z in 0..f.n as i32 {
            let h = f.at(x, z);
            if h == 0 {
                continue;
            }
            g.set(x, 0, z, b(STONE_BRICKS));
            g.set(x, 1, z, b(STONE_BRICKS));
            let mut lo = h;
            for dx in -2..=2 {
                for dz in -2..=2 {
                    lo = lo.min(f.at(x + dx, z + dz));
                }
            }
            let from = GROUND_Y + (lo - 2).max(0);
            let top = GROUND_Y + h - 1;
            for y in from..=top {
                let k = y - GROUND_Y;
                let p = if y == top && f.step(x, z) {
                    if f.at(x, z + 1) == h + 1 {
                        stair(MARBLE_STAIRS, Dir::S)
                    } else if f.at(x + 1, z) == h + 1 {
                        stair(MARBLE_STAIRS, Dir::E)
                    } else {
                        b(MARBLE)
                    }
                } else if k % 8 == 7 && y != top {
                    b(COURSE)
                } else {
                    b(MARBLE)
                };
                g.set(x, y, z, p);
            }
        }
    }
}

/// Sets every world cell whose frame point passes `inside`, over the layers `y0..=y1` (above the ground),
/// if the point is inside the outline.
fn region(g: &mut Grid, y0: i32, y1: i32, p: Part, inside: impl Fn(Loc) -> bool) {
    for x in 0..=2 * AX {
        for z in 0..=2 * AX {
            let l = loc(x, z);
            if l.du.abs() < 62.0 && l.v.abs() < 80.0 && inside(l) && depth(l) >= MARGIN {
                for y in y0..=y1 {
                    g.set(x, GROUND_Y + y, z, p);
                }
            }
        }
    }
}

/// One column: a disc of about 2 m, base, shaft, capital.
fn column(g: &mut Grid, du: f64, v: f64, y0: i32, height: i32) {
    region(g, y0, y0, b(TRIM), |l| {
        f64::hypot(l.du - du, l.v - v) <= 1.2
    });
    region(g, y0 + 1, y0 + height - 2, b(SHAFT), |l| {
        f64::hypot(l.du - du, l.v - v) <= 1.05
    });
    region(g, y0 + height - 1, y0 + height - 1, b(TRIM), |l| {
        f64::hypot(l.du - du, l.v - v) <= 1.3
    });
}

/// The curved colonnade of 16 columns between the propylaea, on the world grid.
fn colonnade(g: &mut Grid) {
    let s_of = |l: Loc| l.v - arc_v(l.du);
    let band = |l: Loc, max_a: f64, front: f64| {
        l.du.abs() <= max_a && s_of(l) >= -PORTICO_DEPTH && s_of(l) <= front
    };
    // rear wall of the portico with dark window bays between the column axes
    region(g, H3, H3 + COL_H - 1, b(MARBLE), |l| {
        l.du.abs() <= 38.1 && s_of(l) >= -PORTICO_DEPTH && s_of(l) <= -PORTICO_DEPTH + 1.6
    });
    region(g, H3 + 4, H3 + 11, b(TINTED_GLASS), |l| {
        let s = s_of(l);
        if l.du.abs() > 31.0 || s < -PORTICO_DEPTH || s > -PORTICO_DEPTH + 1.6 {
            return false;
        }
        let m = (l.du / COL_STEP + 7.5).rem_euclid(1.0);
        (0.5 - m).abs() < 0.2
    });
    // a shallow step along the front of the stylobate
    region(g, H3, H3, Part::Slab(SMOOTH_QUARTZ_SLAB, false), |l| {
        l.du.abs() <= 36.5 && s_of(l) > 1.5 && s_of(l) <= 3.6
    });
    // entablature: architrave, frieze, cornice, then a roof slab
    region(g, H3 + COL_H, H3 + COL_H + 1, b(MARBLE), |l| {
        band(l, 36.5, 1.7)
    });
    region(g, H3 + COL_H + 2, H3 + COL_H + 3, b(COURSE), |l| {
        band(l, 36.5, 1.7)
    });
    region(g, H3 + COL_H + 4, H3 + COL_H + 4, b(TRIM), |l| {
        band(l, 36.5, 2.5)
    });
    region(
        g,
        H3 + COL_H + 5,
        H3 + COL_H + 5,
        Part::Slab(SMOOTH_QUARTZ_SLAB, false),
        |l| l.du.abs() <= 36.5 && s_of(l) >= -PORTICO_DEPTH + 0.6 && s_of(l) <= 1.0,
    );
    for k in 0..16 {
        let du = (k as f64 - 7.5) * COL_STEP;
        column(g, du, arc_v(du), H3, COL_H);
    }
}

/// A propylaeum on the colonnade terrace: stylobate, peristyle of columns, core, entablature, attic.
fn propylaeum(g: &mut Grid, side: f64) {
    let c = side * PROP_DU;
    let in_sq = move |l: Loc, half: f64| (l.du - c).abs() <= half && (l.v - PROP_V).abs() <= half;
    region(g, H3, H3, b(MARBLE), |l| in_sq(l, PROP_HALF));
    region(g, H3 + 1, H3 + 19, b(MARBLE), |l| in_sq(l, PROP_CORE));
    region(g, H3 + 1, H3 + 1, b(COURSE), |l| {
        in_sq(l, PROP_CORE) && !in_sq(l, PROP_CORE - 1.0)
    });
    // doors: dark recess in the middle of the front wall
    region(g, H3 + 1, H3 + 8, b(TINTED_GLASS), |l| {
        (l.du - c).abs() <= 1.6 && l.v > PROP_V + PROP_CORE - 1.0 && l.v <= PROP_V + PROP_CORE
    });
    region(g, H3 + 16, H3 + 17, b(MARBLE), |l| {
        in_sq(l, PROP_RING + 1.3)
    });
    region(g, H3 + 18, H3 + 18, b(COURSE), |l| {
        in_sq(l, PROP_RING + 1.3)
    });
    region(g, H3 + 19, H3 + 19, b(TRIM), |l| in_sq(l, PROP_HALF));
    region(g, H3 + 20, H3 + 29, b(MARBLE), |l| in_sq(l, PROP_ATTIC));
    // dark inscription panels on the attic fronts
    region(g, H3 + 23, H3 + 27, b(TINTED_GLASS), |l| {
        let dv = (l.v - PROP_V).abs();
        dv <= PROP_ATTIC && dv > PROP_ATTIC - 1.0 && (l.du - c).abs() <= 5.5
    });
    region(g, H3 + 29, H3 + 29, b(TRIM), |l| in_sq(l, PROP_ATTIC + 0.9));
    // peristyle: four columns on the front and back, two more on each side
    let step = 2.0 * PROP_RING / 3.0;
    for i in 0..4 {
        let o = -PROP_RING + i as f64 * step;
        column(g, c + o, PROP_V - PROP_RING, H3 + 1, COL_H);
        column(g, c + o, PROP_V + PROP_RING, H3 + 1, COL_H);
        if i > 0 && i < 3 {
            column(g, c - PROP_RING, PROP_V + o, H3 + 1, COL_H);
            column(g, c + PROP_RING, PROP_V + o, H3 + 1, COL_H);
        }
    }
    quadriga(g, c, PROP_V, ATTIC_TOP);
}

/// A bronze quadriga (about 10 m across) with a gilded winged Victory, drawn facing north on the world
/// grid. `y0` is the layer above the ground of the base slab over the attic cornice.
fn quadriga(g: &mut Grid, du: f64, v: f64, y0: i32) {
    let (cx, cz) = cell(du, v);
    let base = GROUND_Y + y0;
    for dx in -7..=7 {
        for dz in -7..=7 {
            if dx * dx + dz * dz <= 50 {
                g.set(cx + dx, base, cz + dz, b(MARBLE));
            }
        }
    }
    let y = base + 1;
    // four horses abreast, 2 wide each, rows turned with the monument
    for j in 0..4 {
        let (hx, hz) = cell(du + (j as f64 - 1.5) * 2.5, v + 2.5);
        for dx in 0..2 {
            for dz in [-2, 2] {
                for dy in 0..3 {
                    g.set(hx + dx, y + dy, hz + dz, b(BRONZE));
                }
            }
            for dz in -2..=2 {
                for dy in 3..6 {
                    g.set(hx + dx, y + dy, hz + dz, b(BRONZE));
                }
            }
            for dy in 5..9 {
                g.set(hx + dx, y + dy, hz - 3, b(BRONZE));
            }
            g.set(hx + dx, y + 7, hz - 4, b(BRONZE));
            g.set(hx + dx, y + 8, hz - 4, b(BRONZE));
        }
        for dy in 3..6 {
            g.set(hx, y + dy, hz + 3, b(BRONZE));
        }
    }
    // chariot behind the team, Victory standing on it with spread wings
    for dx in -1..=1 {
        for dz in 2..=5 {
            for dy in 0..3 {
                g.set(cx + dx, y + dy, cz + dz, b(BRONZE));
            }
        }
    }
    for dy in 3..8 {
        g.set(cx, y + dy, cz + 3, b(GILD));
    }
    for k in 1..=3 {
        for dx in [-k, k] {
            // Two cells per step, so each wing cell touches the one before it face to face.
            g.set(cx + dx, y + 4 + k, cz + 3, b(GILD));
            g.set(cx + dx, y + 5 + k, cz + 3, b(GILD));
        }
    }
    g.set(cx, y + 8, cz + 3, b(GILD));
    g.set(cx, y + 9, cz + 3, b(GILD));
}

/// Equestrian statue of Victor Emmanuel II: marble pedestal (10 m) on the statue terrace and a bronze horse
/// with a gilded rider, 12 m in all, facing the piazza (north).
fn statue(g: &mut Grid) {
    let (a, z0, z1) = (3.8, 1.5, 13.5);
    region(g, H2, H2 + 1, b(COURSE), |l| {
        l.du.abs() <= a + 0.8 && l.v >= z0 - 0.8 && l.v <= z1 + 0.8
    });
    region(g, H2 + 2, H2 + 8, b(MARBLE), |l| {
        l.du.abs() <= a && l.v >= z0 && l.v <= z1
    });
    region(g, H2 + 9, H2 + 9, b(TRIM), |l| {
        l.du.abs() <= a + 0.6 && l.v >= z0 - 0.6 && l.v <= z1 + 0.6
    });
    let (cx, cz) = cell(0.0, (z0 + z1) / 2.0);
    let y = GROUND_Y + H2 + 10;
    let mut put = |dx: i32, dy: i32, dz: i32, p: Block| g.set(cx + dx, y + dy, cz + dz, b(p));
    // four legs, 4 m
    for dx in [-1, 1] {
        for dz in [-3, 3] {
            for dy in 0..4 {
                put(dx, dy, dz, BRONZE);
            }
        }
    }
    // body 3 x 8, 3 m deep; neck, head, tail
    for dx in -1..=1 {
        for dz in -4..=3 {
            for dy in 4..7 {
                put(dx, dy, dz, BRONZE);
            }
        }
        for dy in 7..10 {
            put(dx, dy, -4, BRONZE);
        }
        put(dx, 9, -5, BRONZE);
        put(dx, 8, -5, BRONZE);
    }
    put(0, 10, -4, GILD);
    for dy in 3..7 {
        put(0, dy, 4, BRONZE);
    }
    // gilded saddle cloth and rider: torso, arms, head
    for dx in -1..=1 {
        put(dx, 7, 0, GILD);
        put(dx, 7, 1, GILD);
    }
    for dy in 8..11 {
        put(0, dy, 0, GILD);
        put(0, dy, 1, GILD);
    }
    put(0, 10, -1, GILD);
    put(-1, 10, -1, GILD);
    put(0, 11, 0, GILD);
    put(0, 11, 1, GILD);
}

/// The golden niche of the Altare with the statue of Roma before it.
fn altare(g: &mut Grid) {
    region(g, H1, H1 + 12, b(GILD), |l| {
        l.du.abs() <= 8.0 && l.v >= 31.6 && l.v < 33.0
    });
    // pilasters in front of the niche corners
    for du in [-9.5_f64, 9.5] {
        column(g, du, 34.0, H1, 14);
    }
    // statue of Roma: pedestal, robed figure, helmet
    region(g, H1, H1 + 2, b(MARBLE), |l| {
        l.du.abs() <= 2.4 && l.v >= 33.6 && l.v <= 37.2
    });
    let (cx, cz) = cell(0.0, 35.4);
    let y = GROUND_Y + H1 + 3;
    for dx in 0..2 {
        for dz in 0..2 {
            for dy in 0..6 {
                g.set(cx + dx, y + dy, cz + dz, b(MARBLE));
            }
        }
    }
    g.set(cx, y + 6, cz, b(GILD));
    g.set(cx + 1, y + 6, cz, b(GILD));
    g.set(cx, y + 7, cz, b(GILD));
}

pub fn build() -> PalettizedSchematic {
    let mut g = Grid::default();
    let f = Field::new();
    mass(&mut g, &f);
    altare(&mut g);
    statue(&mut g);
    colonnade(&mut g);
    propylaeum(&mut g, -1.0);
    propylaeum(&mut g, 1.0);
    finish(&g)
}
