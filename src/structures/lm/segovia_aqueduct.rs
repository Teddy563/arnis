//! Aqueduct of Segovia, Spain (Q244947), at one block per metre, x east, y up, z south.
//!
//! Roman arcade (1st c. AD) of dry-laid granite blocks: about 800 m of visible arcade (OSM way 503134835, 962 m with its
//! end piers), 167 arches, a two-tier arcade where the ground is low (Plaza del Azoguejo) and a one-tier arcade where it
//! rises, the water channel on top falling about 1 % toward the Azoguejo. Sources: es/en Wikipedia "Acueducto de Segovia",
//! Wikidata Q244947, Wikimedia Commons photos (Aqueduct of Segovia 08, Acueducto de Segovia 07 and lateral views).
//! Real figures used: pitch about 6.9 m (span + pier), lower span 4.3-4.5 m, upper span 4.9-5.1 m, piers 1.8-2.0 m (upper)
//! to 2.4-3.0 m (base) across the run and 2.5-3 m thick, top of the channel about 22-23 m over the Azoguejo pavement,
//! round arches with a ring of voussoirs, a cornice between the tiers, a rubble band holding the 1.8 x 1.5 m channel.
//!
//! Plan: seven straight runs along the centre line of the OSM polygon (metres east/south of the Azoguejo point), each cell
//! drawn from its own (along, across) so nothing is resampled; the runs meet on a pier at every bend.
//! Terrain: registered `on_terrain`. All piers reach one layer under `GROUND_Y`, so each is carried down to the ground under
//! it, and the model is one rigid body set by the highest ground it meets: `GROUND_OFFSET` lowers it to the Azoguejo
//! pavement (that highest ground, the far south-east end, is about 17 m above the plaza in the generated terrain).
//! Estimates (est.): pitch, pier steps, ring thickness, tier heights (cornice 12 m over the pavement), ground table.

use super::kit::*;

/// Plaza del Azoguejo (Wikidata P625), the origin of the plan.
pub const LAT: f64 = 40.947889;
pub const LON: f64 = -4.117806;
/// The way carries the QID too; named here as well.
pub const OSM_IDS: &[(&str, u64)] = &[("way", 503_134_835)];
/// Model cell of the Azoguejo point.
const OX: i32 = 125;
const OZ: i32 = 115;
pub const ANCHOR_X: f64 = OX as f64;
pub const ANCHOR_Z: f64 = OZ as f64;
/// Layer of the first air above the Azoguejo pavement; one layer of pier under it.
pub const GROUND_Y: i32 = 1;
/// Lowers the rigid arcade from the highest ground under its piers (far south-east end) to the plaza pavement.
pub const GROUND_OFFSET: i32 = -17;
pub const INTERIOR_MARKER: &[Block] = &[];
pub const GROUND_OVERLAP: i32 = 0;
/// No neighbours hidden by box: the arcade polygon goes by its QID, houses that touch the piers by footprint.
pub const SUPPRESS_HALF_X: f64 = 4.0;
pub const SUPPRESS_HALF_Z: f64 = 4.0;
pub const REACH_M: i32 = 640;
pub const HEIGHT: i32 = 31;

/// Centre line (east, south in metres from the Azoguejo): spur to the NW end, Azoguejo, bend at Plaza de Diaz Sanz, SE end.
const PATH: [(f64, f64); 8] = [
    (-108.0, -93.5),
    (-66.0, -108.0),
    (-5.0, -5.0),
    (96.0, 159.0),
    (359.0, 180.0),
    (483.0, 233.0),
    (535.0, 273.0),
    (621.0, 385.0),
];
/// Distance along `PATH` of the Azoguejo, where the channel top is 22 m over the pavement.
const S_AZOGUEJO: f64 = 164.1;
/// Ground above the Azoguejo pavement along `PATH` (distance, metres), read from the generated terrain beside the arcade.
const GROUND: [(f64, f64); 24] = [
    (0.0, 11.5),
    (44.0, 11.5),
    (74.0, 7.5),
    (104.0, 5.5),
    (134.0, 3.5),
    (164.0, 0.0),
    (179.0, 3.5),
    (209.0, 4.5),
    (238.0, 3.5),
    (268.0, 6.0),
    (312.0, 8.5),
    (342.0, 9.5),
    (357.0, 8.5),
    (371.0, 10.5),
    (386.0, 10.0),
    (430.0, 10.5),
    (650.0, 11.0),
    (700.0, 12.5),
    (770.0, 14.0),
    (800.0, 14.5),
    (821.0, 16.0),
    (862.0, 15.5),
    (934.0, 17.0),
    (970.0, 17.0),
];
/// A bay gets two tiers when the ground under it is at most this high (lower springing is 8 m).
const DOUBLE_GROUND: f64 = 8.0;

/// Pier plus span along the run.
const PITCH: f64 = 6.9;
/// Pier widths along the run: upper tier, lower tier, and the two stepped base courses.
const W_UPPER: f64 = 2.0;
const W_LOWER: f64 = 2.6;
const W_BASE1: f64 = 2.9;
const W_BASE2: f64 = 3.2;
/// Half thickness of the arcade across the run (3 cells).
const HALF_V: f64 = 1.5;
/// Channel top over the Azoguejo pavement, and the fall of the channel (1 % toward the Azoguejo).
const TOP_AT_AZOGUEJO: i32 = 22;
const FALL: f64 = 0.01;

fn wall() -> Part {
    b(ANDESITE)
}
fn ring() -> Part {
    b(SMOOTH_STONE)
}

struct Bay {
    double: bool,
    /// Channel top layer over the pavement.
    top: i32,
}

struct Run {
    a: (f64, f64),
    dir: (f64, f64),
    len: f64,
    pitch: f64,
    bays: Vec<Bay>,
}

fn ground_at(s: f64) -> f64 {
    let i = GROUND
        .iter()
        .position(|g| g.0 >= s)
        .unwrap_or(GROUND.len() - 1)
        .max(1);
    let (a, c) = (GROUND[i - 1], GROUND[i]);
    a.1 + (c.1 - a.1) * ((s - a.0) / (c.0 - a.0)).clamp(0.0, 1.0)
}

fn runs() -> Vec<Run> {
    let mut out = Vec::new();
    let mut s0 = 0.0;
    for w in PATH.windows(2) {
        let (dx, dz) = (w[1].0 - w[0].0, w[1].1 - w[0].1);
        let len = dx.hypot(dz);
        let n = ((len / PITCH).round() as usize).max(1);
        let pitch = len / n as f64;
        let bays = (0..n)
            .map(|k| {
                let at = |j: f64| s0 + (k as f64 + j) * pitch;
                let low = [at(0.0), at(0.5), at(1.0)]
                    .iter()
                    .map(|&s| ground_at(s))
                    .fold(0.0, f64::max);
                Bay {
                    double: low <= DOUBLE_GROUND,
                    top: TOP_AT_AZOGUEJO + (FALL * (at(0.5) - S_AZOGUEJO)).round() as i32,
                }
            })
            .collect();
        out.push(Run {
            a: w[0],
            dir: (dx / len, dz / len),
            len,
            pitch,
            bays,
        });
        s0 += len;
    }
    out
}

/// Pier width along the run at layer `h`, for a bay whose lower springing is `sl`.
fn pier_w(h: i32, j: i32, sl: i32) -> f64 {
    if h >= j {
        W_UPPER
    } else if h >= sl - 3 {
        W_LOWER
    } else if h >= sl - 6 {
        W_BASE1
    } else {
        W_BASE2
    }
}

/// Half width of the opening at layer `h` at the bay's centre line; 0 where the bay is solid.
fn open_hw(bay: &Bay, pitch: f64, h: i32) -> f64 {
    let t = bay.top;
    let (su, j) = (f64::from(t - 6), t - 10);
    let sl = j - 4;
    let (ru, rl) = ((pitch - W_UPPER) / 2.0, (pitch - W_LOWER) / 2.0);
    let hc = f64::from(h) + 0.5;
    let arch = |r: f64, spring: f64| {
        let dh = hc - spring;
        if dh < r {
            (r * r - dh * dh).sqrt()
        } else {
            0.0
        }
    };
    if h >= t - 3 {
        0.0
    } else if hc >= su {
        arch(ru, su)
    } else if h >= j {
        ru
    } else if bay.double && hc >= f64::from(sl) {
        arch(rl, f64::from(sl))
    } else {
        (pitch - pier_w(h, j, sl)) / 2.0
    }
}

/// The part at layer `h` of a cell `t` along the run and `a` from its bay's centre, if solid.
fn part_at(run: &Run, bay: &Bay, t: f64, a: f64, h: i32) -> Option<Part> {
    let top = bay.top;
    if h > top {
        return None;
    }
    let (j, sl) = (top - 10, top - 14);
    let p = run.pitch;
    let x = a.abs();
    if x < open_hw(bay, p, h) {
        return None;
    }
    // Beyond an end of the run only the end pier stands.
    let over = (t - t.clamp(0.0, run.len)).abs();
    if over > pier_w(h, j, sl) / 2.0 {
        return None;
    }
    if h == top {
        return Some(Part::Slab(STONE_BRICK_SLAB, false));
    }
    let hc = f64::from(h) + 0.5;
    let (su, slf) = (f64::from(top - 6), f64::from(sl));
    let (ru, rl) = ((p - W_UPPER) / 2.0, (p - W_LOWER) / 2.0);
    let on_ring = |spring: f64, r: f64| hc >= spring && x.hypot(hc - spring) <= r + 1.15;
    let ringed =
        (h < top - 3 && on_ring(su, ru)) || (bay.double && h < j && on_ring(slf, rl)) || h == j - 1;
    Some(if ringed { ring() } else { wall() })
}

pub fn build() -> PalettizedSchematic {
    let mut g = Grid::default();
    for run in runs() {
        let (ax, az) = run.a;
        let (bx, bz) = (ax + run.dir.0 * run.len, az + run.dir.1 * run.len);
        let (x0, x1) = (
            (ax.min(bx) - 4.0).floor() as i32 + OX,
            (ax.max(bx) + 4.0).ceil() as i32 + OX,
        );
        let (z0, z1) = (
            (az.min(bz) - 4.0).floor() as i32 + OZ,
            (az.max(bz) + 4.0).ceil() as i32 + OZ,
        );
        let n = run.bays.len() as i32;
        for z in z0..=z1 {
            for x in x0..=x1 {
                let (rx, rz) = (f64::from(x - OX) + 0.5 - ax, f64::from(z - OZ) + 0.5 - az);
                let t = rx * run.dir.0 + rz * run.dir.1;
                let v = -rx * run.dir.1 + rz * run.dir.0;
                if !(-HALF_V..HALF_V).contains(&v) || t < -2.0 || t > run.len + 2.0 {
                    continue;
                }
                // The bay on this cell's side of the nearest pier.
                let m = ((t / run.pitch).round() as i32).clamp(0, n);
                let d = t - f64::from(m) * run.pitch;
                let k = (if d >= 0.0 { m } else { m - 1 }).clamp(0, n - 1);
                let bay = &run.bays[k as usize];
                let a = t - (f64::from(k) + 0.5) * run.pitch;
                for h in -1..=bay.top {
                    if let Some(part) = part_at(&run, bay, t, a, h) {
                        let at = (x, GROUND_Y + h, z);
                        let full = !matches!(part, Part::Slab(..));
                        if full || g.get(at.0, at.1, at.2).is_none() {
                            g.set(at.0, at.1, at.2, part);
                        }
                    }
                }
            }
        }
    }
    niches(&mut g);
    finish(&g)
}

/// Two niches in the upper pier at the Azoguejo, one in each face (the statues are lost, so recesses).
fn niches(g: &mut Grid) {
    let (ax, az) = PATH[2];
    let (dx, dz) = (PATH[3].0 - ax, PATH[3].1 - az);
    let l = dx.hypot(dz);
    let (ux, uz) = (dx / l, dz / l);
    let top = TOP_AT_AZOGUEJO;
    for z in OZ - 12..OZ + 12 {
        for x in OX - 12..OX + 12 {
            let (rx, rz) = (f64::from(x - OX) + 0.5 - ax, f64::from(z - OZ) + 0.5 - az);
            let (t, v) = (rx * ux + rz * uz, -rx * uz + rz * ux);
            if t.abs() <= 1.1 && v.abs() >= 0.5 {
                for h in top - 9..=top - 7 {
                    g.clear(x, GROUND_Y + h, z);
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn channel_top_matches_height() {
        let top = runs()
            .iter()
            .flat_map(|r| r.bays.iter().map(|b| b.top))
            .max()
            .unwrap();
        assert_eq!(HEIGHT, top + 1);
    }
}
