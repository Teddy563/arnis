//! `--adventure FILE`: what a mini world gets on top of its land, from one places file of block
//! coordinates. Biome ids the land cover cannot give (surface patches, cave biomes), great pale
//! garden caverns, a mushroom island, and the chosen stronghold places. Without the flag nothing
//! here runs. Everything is a pure function of the position, so neighbouring pieces agree.

use crate::block_definitions::*;
use crate::caves::decoration::{Decor, Zone};
use crate::coordinate_system::cartesian::XZBBox;
use crate::coordinate_system::geographic::LLPoint;
use crate::map_transformation::rotate::rotate_xz_point;
use crate::structures_nbt::{block_with_props, State};
use crate::water_depth::noise;
use crate::world_editor::WorldEditor;
use std::sync::OnceLock;

#[derive(serde::Deserialize, Default)]
#[serde(default)]
pub struct Places {
    pub strongholds: Vec<Site>,
    pub caverns: Vec<Cavern>,
    pub islands: Vec<Round>,
    pub biomes: Vec<Patch>,
    /// Cherry trees: a radius under 6 is a single tree, else a loose group.
    pub blossom: Vec<Round>,
    /// North west corners of the [`COLD_CELL`] squares of cold country: ice caves lie under them.
    pub cold: Vec<(i32, i32)>,
    /// Round each town and village, the reach land structures stay out of.
    pub keep: Vec<Round>,
}

#[derive(serde::Deserialize)]
pub struct Site {
    pub x: i32,
    pub z: i32,
}

/// A great cavern: floor height `y`, radius `r`, height `h` in the middle.
#[derive(serde::Deserialize)]
pub struct Cavern {
    pub x: i32,
    pub z: i32,
    pub y: i32,
    pub r: i32,
    pub h: i32,
    /// Heading in degrees (0 east, 90 south) of the passage that climbs out to the land.
    #[serde(default)]
    pub way: f64,
}

#[derive(serde::Deserialize)]
pub struct Round {
    pub x: i32,
    pub z: i32,
    pub r: i32,
}

#[derive(serde::Deserialize)]
pub struct Patch {
    pub biome: String,
    pub x: i32,
    pub z: i32,
    pub r: i32,
    /// Surface biomes it may replace; empty: any land.
    #[serde(default)]
    pub on: Vec<String>,
}

const COLD_CELL: i32 = 128;

struct Loaded {
    places: Places,
    cold: std::collections::HashSet<(i32, i32)>,
    /// The patches' biome ids.
    names: Vec<&'static str>,
    /// Set for a direct run (not a One World): how the mini grid maps onto its blocks.
    direct: Option<Direct>,
}

static PLACES: OnceLock<Loaded> = OnceLock::new();
/// The cave themes of this run, set by the carve.
static DECOR: OnceLock<Decor> = OnceLock::new();

/// A direct run's blocks: the mini grid moved by (`dx`, `dz`), then turned about the middle of
/// `frame` as the map is.
pub struct Direct {
    dx: i32,
    dz: i32,
    angle: f64,
    frame: XZBBox,
}

impl Direct {
    pub fn of(args: &crate::args::Args) -> Result<Option<Self>, String> {
        let Some(bbox) = args.bbox.as_ref() else {
            return Ok(None);
        };
        let (transformer, frame) =
            crate::projection::ProjectionSpec::from_args(args).transformer(bbox)?;
        let (x, z) = transformer.transform_point_f64(LLPoint::new(0.0, 0.0)?);
        Ok(Some(Self {
            dx: x.round() as i32,
            dz: z.round() as i32,
            angle: args.rotation,
            frame,
        }))
    }

    fn to_run(&self, x: i32, z: i32) -> (i32, i32) {
        rotate_xz_point(x + self.dx, z + self.dz, self.angle, &self.frame)
    }

    fn to_mini(&self, x: i32, z: i32) -> (i32, i32) {
        let (x, z) = rotate_xz_point(x, z, -self.angle, &self.frame);
        (x - self.dx, z - self.dz)
    }

    /// Whether the square of half side `r` round a block of the run lies in the area as selected:
    /// a turn leaves corners of the world's rectangle without a map.
    fn holds(&self, x: i32, z: i32, r: i32) -> bool {
        [(-r, -r), (r, -r), (-r, r), (r, r)].iter().all(|&(a, b)| {
            let (x, z) = rotate_xz_point(x + a, z + b, -self.angle, &self.frame);
            x >= self.frame.min_x()
                && x <= self.frame.max_x()
                && z >= self.frame.min_z()
                && z <= self.frame.max_z()
        })
    }
}

impl Places {
    /// Every position moved into a direct run's blocks; the cold squares stay as they are (see [`cold`]).
    fn move_into(&mut self, d: &Direct) {
        for s in &mut self.strongholds {
            (s.x, s.z) = d.to_run(s.x, s.z);
        }
        for c in &mut self.caverns {
            (c.x, c.z) = d.to_run(c.x, c.z);
            c.way += d.angle;
        }
        for r in self
            .islands
            .iter_mut()
            .chain(&mut self.blossom)
            .chain(&mut self.keep)
        {
            (r.x, r.z) = d.to_run(r.x, r.z);
        }
        for p in &mut self.biomes {
            (p.x, p.z) = d.to_run(p.x, p.z);
        }
    }
}

/// `direct`: for a run that is not a One World.
pub fn load(path: &std::path::Path, direct: Option<Direct>) -> Result<(), String> {
    let fail = |e: String| format!("--adventure {}: {e}", path.display());
    let text = std::fs::read_to_string(path).map_err(|e| fail(e.to_string()))?;
    let mut places: Places = serde_json::from_str(&text).map_err(|e| fail(e.to_string()))?;
    if let Some(d) = &direct {
        places.move_into(d);
    }
    let names = places
        .biomes
        .iter()
        .map(|p| &*Box::leak(format!("minecraft:{}", p.biome).into_boxed_str()))
        .collect();
    let cold = places
        .cold
        .iter()
        .map(|&(x, z)| (x.div_euclid(COLD_CELL), z.div_euclid(COLD_CELL)))
        .collect();
    let _ = PLACES.set(Loaded {
        places,
        cold,
        names,
        direct,
    });
    Ok(())
}

pub fn on() -> bool {
    PLACES.get().is_some()
}

pub fn strongholds() -> Vec<(i32, i32)> {
    PLACES.get().map_or_else(Vec::new, |l| {
        l.places.strongholds.iter().map(|s| (s.x, s.z)).collect()
    })
}

/// Whether a direct run has the map for the square of half side `r` round (x, z); true otherwise.
pub fn direct_holds(x: i32, z: i32, r: i32) -> bool {
    PLACES
        .get()
        .and_then(|l| l.direct.as_ref())
        .is_none_or(|d| d.holds(x, z, r))
}

/// Whether this is a mini run that is not a One World.
pub fn direct() -> bool {
    PLACES.get().is_some_and(|l| l.direct.is_some())
}

pub fn near_town(x: i32, z: i32) -> bool {
    PLACES.get().is_some_and(|l| {
        l.places
            .keep
            .iter()
            .any(|k| i64::from(x - k.x).pow(2) + i64::from(z - k.z).pow(2) < i64::from(k.r).pow(2))
    })
}

/// Whether (x, z) is cold country; None without the option.
pub fn cold(x: i32, z: i32) -> Option<bool> {
    PLACES.get().map(|l| {
        let (x, z) = l.direct.as_ref().map_or((x, z), |d| d.to_mini(x, z));
        l.cold
            .contains(&(x.div_euclid(COLD_CELL), z.div_euclid(COLD_CELL)))
    })
}

/// Whether (x, z) lies on a town itself or just beside it: there the surface stays as mapped.
/// The `keep` reach holds the structures' distance (150 blocks and more) on top of the town.
pub fn in_town(x: i32, z: i32) -> bool {
    PLACES.get().is_some_and(|l| {
        l.places.keep.iter().any(|k| {
            i64::from(x - k.x).pow(2) + i64::from(z - k.z).pow(2)
                < i64::from((k.r - 130).max(0)).pow(2)
        })
    })
}

pub fn set_decor(decor: impl FnOnce() -> Decor) {
    if on() {
        DECOR.get_or_init(decor);
    }
}

/// How far (x, z) is from a middle, in radii, on a ragged outline: under 1 is inside.
fn ragged(x: i32, z: i32, cx: i32, cz: i32, r: i32) -> f64 {
    let d = f64::from(x - cx).hypot(f64::from(z - cz)) / f64::from(r.max(1));
    if d > 1.8 {
        return d;
    }
    let (fx, fz, w) = (f64::from(x), f64::from(z), f64::from(r.max(8)));
    d * (1.0 + 0.55 * noise(fx, fz, w * 0.8, 8101) + 0.25 * noise(fx, fz, w * 0.23, 8102))
}

/// The surface biome of a patch at (x, z) over `name`, if one lies there.
pub fn surface(name: &str, x: i32, z: i32) -> Option<&'static str> {
    let l = PLACES.get()?;
    let short = name.trim_start_matches("minecraft:");
    let water = short.ends_with("ocean")
        || short.ends_with("river")
        || short.ends_with("beach")
        || short == "stony_shore";
    l.places
        .biomes
        .iter()
        .zip(&l.names)
        .find(|(p, _)| {
            (if p.on.is_empty() {
                !water
            } else {
                p.on.iter().any(|o| o == short)
            }) && ragged(x, z, p.x, p.z, p.r) < 1.0
        })
        .map(|(_, n)| *n)
}

/// The cave biome at a block under `surf`, if it has one of its own.
pub fn underground(x: i32, y: i32, z: i32, surf: i32) -> Option<&'static str> {
    let l = PLACES.get()?;
    if l.places.caverns.iter().any(|c| in_cavern(c, x, y, z)) {
        return Some("minecraft:pale_garden");
    }
    Some(match DECOR.get()?.zone(x, y, z, surf) {
        Zone::Lush => "minecraft:lush_caves",
        Zone::Dripstone => "minecraft:dripstone_caves",
        Zone::DeepDark => "minecraft:deep_dark",
        Zone::Mushroom => "minecraft:mushroom_fields",
        Zone::Volcanic => "minecraft:sulfur_caves",
        Zone::Ice | Zone::Amethyst | Zone::Normal => return None,
    })
}

// ---- the pale garden caverns ----

/// The cavern's floor level: the table's, lifted clear of the world's bedrock plane where that lies
/// higher. Below it there is only void, and its bedrock would cut the hollow as its roof.
fn base(c: &Cavern) -> i32 {
    c.y.max(crate::world_editor::terrain_floor_y() + 15)
}

fn floor_at(c: &Cavern, x: i32, z: i32) -> i32 {
    let (fx, fz) = (f64::from(x), f64::from(z));
    base(c) + (5.0 * noise(fx, fz, 29.0, 8103) + 1.6 * noise(fx, fz, 9.0, 8104)).round() as i32
}

/// The highest air of a column of the cavern, or None outside it.
fn ceiling_at(c: &Cavern, x: i32, z: i32) -> Option<i32> {
    let d = ragged(x, z, c.x, c.z, c.r);
    (d < 1.0).then(|| {
        let (fx, fz) = (f64::from(x), f64::from(z));
        let dome = 1.15 * f64::from(c.h) * (1.0 - d * d).sqrt() + 3.5 * noise(fx, fz, 43.0, 8121);
        floor_at(c, x, z)
            + (dome + 6.0 * noise(fx, fz, 19.0, 8105) + 2.0 * noise(fx, fz, 6.0, 8106)).round()
                as i32
    })
}

fn in_cavern(c: &Cavern, x: i32, y: i32, z: i32) -> bool {
    (y >= base(c) - 6 && y <= base(c) + c.h + 18)
        && ceiling_at(c, x, z).is_some_and(|top| y >= floor_at(c, x, z) - 2 && y <= top + 2)
}

fn hash(x: i32, y: i32, z: i32, salt: u64) -> u64 {
    let mut h = (x as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15)
        ^ (y as u64).wrapping_mul(0xC2B2_AE3D_27D4_EB4F)
        ^ (z as u64).wrapping_mul(0x1656_67B1_9E37_79F9)
        ^ salt;
    h ^= h >> 31;
    h = h.wrapping_mul(0xD6E8_FEB8_6659_FD93);
    h ^ (h >> 32)
}

/// A block the table may lack, by name, with its properties.
fn set(
    ed: &mut WorldEditor,
    name: &str,
    props: &[(&str, &str)],
    (x, y, z): (i32, i32, i32),
    over: &[Block],
) {
    let st = State {
        name: name.to_string(),
        props: props
            .iter()
            .map(|(k, v)| (k.to_string(), v.to_string()))
            .collect(),
    };
    let bp = block_with_props(&st).or_else(|| {
        let b = Block::drawn(name)?;
        let m: std::collections::HashMap<_, _> = st
            .props
            .iter()
            .map(|(k, v)| (k.clone(), fastnbt::Value::String(v.clone())))
            .collect();
        Some(BlockWithProperties::new(
            b,
            (!m.is_empty()).then_some(fastnbt::Value::Compound(m)),
        ))
    });
    let Some(bp) = bp else { return };
    if over.is_empty() {
        // Only into an empty cell.
        ed.set_block_with_properties_absolute(bp, x, y, z, None, None);
    } else {
        ed.set_block_with_properties_absolute(bp, x, y, z, Some(over), None);
    }
}

/// The bounds of one piece of the run, inclusive.
type Rect = (i32, i32, i32, i32);

fn overlaps((x0, x1, z0, z1): Rect, x: i32, z: i32, r: i32) -> bool {
    x + r >= x0 && x - r <= x1 && z + r >= z0 && z - r <= z1
}

#[path = "adventure_surface.rs"]
mod surface_build;

/// Builds the caverns and islands that reach into the piece `rect`, writing nothing outside it.
pub fn place_tile(ed: &mut WorldEditor, rect: Rect) {
    let Some(l) = PLACES.get() else { return };
    surface_build::build(ed, &l.places.biomes, rect);
    surface_build::blossom(ed, &l.places.blossom, rect);
    for c in &l.places.caverns {
        if overlaps(rect, c.x, c.z, c.r * 2) {
            cavern(ed, c, rect);
        }
        if overlaps(rect, c.x, c.z, c.r + 300) {
            passage(ed, c, rect);
        }
    }
    for i in &l.places.islands {
        if overlaps(rect, i.x, i.z, i.r * 2) {
            island(ed, i, rect);
        }
    }
}

const TREE_CELL: i32 = 11;

fn cavern(ed: &mut WorldEditor, c: &Cavern, (x0, x1, z0, z1): Rect) {
    let reach = c.r * 9 / 5;
    let (ax, bx) = ((c.x - reach).max(x0), (c.x + reach).min(x1));
    let (az, bz) = ((c.z - reach).max(z0), (c.z + reach).min(z1));
    for x in ax..=bx {
        for z in az..=bz {
            let Some(top) = ceiling_at(c, x, z) else {
                // The wall: no water or lava may stand against the hollow.
                if ragged(x, z, c.x, c.z, c.r) < 1.25 {
                    for y in base(c) - 4..=base(c) + c.h + 18 {
                        if ed.check_for_block_absolute(x, y, z, Some(&[WATER, LAVA]), None) {
                            ed.set_block_absolute(STONE, x, y, z, Some(&[WATER, LAVA]), None);
                        }
                    }
                }
                continue;
            };
            // Never near the ground: basements, tunnels and river beds stay as they are.
            let top = top.min(ed.get_ground_level(x, z) - 24);
            let floor = floor_at(c, x, z);
            if top < floor + 3 {
                continue;
            }
            for y in (floor - 3)..=(top + 2) {
                if y <= floor || y > top {
                    // Shell: close gaps and fluids.
                    if !ed.check_for_block_absolute(x, y, z, None, Some(&[AIR, WATER, LAVA])) {
                        ed.set_block_absolute(STONE, x, y, z, None, Some(&[BEDROCK]));
                    }
                } else {
                    ed.set_block_absolute(AIR, x, y, z, None, Some(&[BEDROCK]));
                }
            }
            floor_dressing(ed, (x, floor, z));
        }
    }
    vault(ed, c, (ax, bx, az, bz));
    let cell = |v: i32| v.div_euclid(TREE_CELL);
    for i in cell(ax - 8)..=cell(bx + 8) {
        for j in cell(az - 8)..=cell(bz + 8) {
            tree(ed, c, i, j, (ax, bx, az, bz));
        }
    }
    lichen(ed, c, (ax, bx, az, bz));
    // Last: no water or lava stands open against air (a pool the cave left above a ledge).
    for x in ax..=bx {
        for z in az..=bz {
            if ragged(x, z, c.x, c.z, c.r) >= 1.25 {
                continue;
            }
            for y in base(c) - 4..=base(c) + c.h + 18 {
                let fluid = Some(&[WATER, LAVA][..]);
                if ed.check_for_block_absolute(x, y, z, fluid, None)
                    && [(1, 0, 0), (-1, 0, 0), (0, 0, 1), (0, 0, -1), (0, -1, 0)]
                        .iter()
                        // Carved cells are stored as nothing, not as air.
                        .any(|(dx, dy, dz)| {
                            ed.get_block_absolute(x + dx, y + dy, z + dz)
                                .is_none_or(|b| b == AIR)
                        })
                {
                    ed.set_block_absolute(STONE, x, y, z, fluid, None);
                }
            }
        }
    }
}

/// Air of the hollow by the plan, also where the next piece carves it.
fn hollow(ed: &WorldEditor, c: &Cavern, x: i32, y: i32, z: i32) -> bool {
    ceiling_at(c, x, z)
        .is_some_and(|t| y <= t.min(ed.get_ground_level(x, z) - 24) && y > floor_at(c, x, z))
}

/// The roof and the walls above the floor: pale moss with stone and some tuff showing, moss and
/// roots hanging from it.
fn vault(ed: &mut WorldEditor, c: &Cavern, (x0, x1, z0, z1): Rect) {
    let drawn = |b: &str| Block::drawn(b).unwrap_or(STONE);
    let (moss, tuff) = (drawn("pale_moss_block"), drawn("tuff"));
    for x in x0..=x1 {
        for z in z0..=z1 {
            if ragged(x, z, c.x, c.z, c.r) >= 1.3 {
                continue;
            }
            for y in base(c) - 4..=base(c) + c.h + 18 {
                // Only what one sees from the hollow: over it, or beside it.
                if hollow(ed, c, x, y, z)
                    || ![(0, -1, 0), (1, 0, 0), (-1, 0, 0), (0, 0, 1), (0, 0, -1)]
                        .iter()
                        .any(|(dx, dy, dz)| hollow(ed, c, x + dx, y + dy, z + dz))
                    || ed.check_for_block_absolute(
                        x,
                        y,
                        z,
                        Some(&[AIR, WATER, LAVA, BEDROCK]),
                        None,
                    )
                {
                    continue;
                }
                let (fx, fy, fz) = (f64::from(x), f64::from(y), f64::from(z));
                let patch = noise(fx + 0.7 * fy, fz - 0.4 * fy, 6.0, 8120);
                let b = if patch > 0.34 {
                    STONE
                } else if patch < -0.45 {
                    tuff
                } else {
                    moss
                };
                ed.set_block_absolute(b, x, y, z, None, Some(&[BEDROCK]));
                let under = y - 1;
                if !hollow(ed, c, x, under, z) {
                    continue;
                }
                let lowest = floor_at(c, x, z) + 4;
                match hash(x, y, z, 3) % 100 {
                    0..=11 => hang(ed, (x, under, z), 1 + (hash(x, y, z, 4) % 6) as i32, lowest),
                    12..=18 => set(ed, "hanging_roots", &[], (x, under, z), &[AIR]),
                    // A root that broke through: a short strand of wood.
                    19 => {
                        let long = 2 + (hash(x, y, z, 5) % 4) as i32;
                        for k in 0..long.min(under - lowest) {
                            set(
                                ed,
                                "pale_oak_wood",
                                &[("axis", "y")],
                                (x, under - k, z),
                                &[AIR],
                            );
                        }
                    }
                    _ => {}
                }
            }
        }
    }
}

/// Blotches of glow lichen on walls and roof: enough to see the wood by, with dark between
/// for what spawns.
fn lichen(ed: &mut WorldEditor, c: &Cavern, (x0, x1, z0, z1): Rect) {
    const FACES: [(&str, i32, i32, i32); 5] = [
        ("up", 0, 1, 0),
        ("east", 1, 0, 0),
        ("west", -1, 0, 0),
        ("south", 0, 0, 1),
        ("north", 0, 0, -1),
    ];
    for x in x0..=x1 {
        for z in z0..=z1 {
            if ragged(x, z, c.x, c.z, c.r) >= 1.0 {
                continue;
            }
            for y in base(c) + 2..=base(c) + c.h + 18 {
                // Blotches in three dimensions, from two planes of noise.
                let (fx, fy, fz) = (f64::from(x), f64::from(y), f64::from(z));
                let blot = noise(fx + 0.37 * fy, fz - 0.61 * fy, 9.0, 8110);
                if blot < 0.07
                    || hash(x, y, z, 14) % 100 >= 70
                    || !ed.check_for_block_absolute(x, y, z, Some(&[AIR]), None)
                {
                    continue;
                }
                // Only on rock and moss, never on leaves or water; a neighbour piece's column
                // is read the same way, the halo holds the hollow.
                let face = FACES.iter().find(|(_, dx, dy, dz)| {
                    // Hollow by the plan is no wall, also where the next piece carves it.
                    let hollow = ceiling_at(c, x + dx, z + dz)
                        .is_some_and(|t| y + dy <= t && y + dy > floor_at(c, x + dx, z + dz));
                    !hollow
                        && ed
                            .get_block_absolute(x + dx, y + dy, z + dz)
                            .is_some_and(|b| {
                                b == STONE
                                    || b == DEEPSLATE
                                    || b.try_name().is_some_and(|n| {
                                        n == "pale_moss_block" || n == "pale_oak_log" || n == "tuff"
                                    })
                            })
                });
                if let Some((face, ..)) = face {
                    set(ed, "glow_lichen", &[(face, "true")], (x, y, z), &[AIR]);
                }
            }
        }
    }
}

/// The natural way in: a winding passage from the cavern floor up and out to the land, a step
/// at a time. It meets the surface wherever the surface is, so every piece cuts its own part.
fn passage(ed: &mut WorldEditor, c: &Cavern, (x0, x1, z0, z1): Rect) {
    const SLOPE: f64 = 0.6;
    let a = c.way.to_radians();
    let (dx, dz) = (a.cos(), a.sin());
    let start = f64::from(c.r) * 0.6;
    // The middle line, a point a block.
    let line: Vec<(f64, f64, f64)> = (0..=280)
        .map(|k| {
            let s = f64::from(k);
            let side = 9.0 * (s / 23.0).sin() * (s / 30.0).min(1.0);
            let along = start + s * 0.92;
            (
                f64::from(c.x) + dx * along - dz * side,
                f64::from(c.z) + dz * along + dx * side,
                s,
            )
        })
        .collect();
    let base = floor_at(c, c.x + (dx * start) as i32, c.z + (dz * start) as i32);
    let mut columns = std::collections::BTreeMap::new();
    for &(px, pz, s) in &line {
        let wide = 2.6 + 0.9 * noise(px, pz, 11.0, 8111);
        let r = wide.ceil() as i32;
        for x in (px as i32 - r).max(x0)..=(px as i32 + r).min(x1) {
            for z in (pz as i32 - r).max(z0)..=(pz as i32 + r).min(z1) {
                let d = (f64::from(x) - px).hypot(f64::from(z) - pz);
                if d <= wide {
                    let at = columns.entry((x, z)).or_insert((d, s));
                    if d < at.0 {
                        *at = (d, s);
                    }
                }
            }
        }
    }
    for ((x, z), (d, s)) in columns {
        let floor = base + (s * SLOPE) as i32;
        let ground = ed.get_ground_level(x, z);
        if floor > ground || ed.check_for_block_absolute(x, ground, z, Some(&[WATER]), None) {
            continue;
        }
        let tall = if d > 1.8 { 3 } else { 4 };
        // Close to the land the passage is open to the sky: its mouth.
        let top = if floor + tall >= ground - 2 {
            ground + 3
        } else {
            floor + tall
        };
        ed.set_block_absolute(
            if hash(x, 0, z, 15).is_multiple_of(3) {
                MOSSY_COBBLESTONE
            } else {
                STONE
            },
            x,
            floor,
            z,
            None,
            Some(&[BEDROCK]),
        );
        for y in floor + 1..=top {
            ed.set_block_absolute(AIR, x, y, z, None, Some(&[BEDROCK]));
        }
        for y in [floor - 1, top + 1] {
            if y <= ground && ed.check_for_block_absolute(x, y, z, Some(&[WATER, LAVA]), None) {
                ed.set_block_absolute(STONE, x, y, z, Some(&[WATER, LAVA]), None);
            }
        }
    }
}

fn floor_dressing(ed: &mut WorldEditor, (x, floor, z): (i32, i32, i32)) {
    let h = hash(x, 0, z, 1) % 100;
    // Pale moss from wall to wall; in the clearings the ground is bare of plants.
    let moss = |b: &str| Block::drawn(b).unwrap_or(DIRT);
    ed.set_block_absolute(moss("pale_moss_block"), x, floor, z, None, Some(&[BEDROCK]));
    ed.set_block_absolute(DIRT, x, floor - 1, z, None, Some(&[BEDROCK]));
    let above = (x, floor + 1, z);
    if noise(f64::from(x), f64::from(z), 13.0, 8107) <= 0.36 {
        match h {
            0..=21 => set(ed, "pale_moss_carpet", &[], above, &[]),
            22..=26 => set(ed, "closed_eyeblossom", &[], above, &[]),
            27..=28 => set(ed, "open_eyeblossom", &[], above, &[]),
            29 => set(ed, "resin_clump", &[("down", "true")], above, &[]),
            _ => {}
        }
    }
    // Patches of glow lichen underfoot, so the wood is seen from the way in.
    if noise(f64::from(x), f64::from(z), 7.0, 8112) > 0.42 && hash(x, 3, z, 16) % 100 < 55 {
        set(ed, "glow_lichen", &[("down", "true")], above, &[AIR]);
    }
}

/// A strand of pale hanging moss from `y` down.
fn hang(ed: &mut WorldEditor, (x, y, z): (i32, i32, i32), length: i32, lowest: i32) {
    let length = length.min(y - lowest + 1);
    for k in 0..length {
        let tip = if k + 1 == length { "true" } else { "false" };
        set(ed, "pale_hanging_moss", &[("tip", tip)], (x, y - k, z), &[]);
    }
}

/// A pale oak of the cell (i, j): a 2 x 2 trunk, a flat wide crown, hanging moss, now and then a
/// creaking heart. Only the columns inside `rect` are written.
fn tree(ed: &mut WorldEditor, c: &Cavern, i: i32, j: i32, (x0, x1, z0, z1): Rect) {
    let h = hash(i, c.y, j, 5);
    let (x, z) = (
        i * TREE_CELL + 2 + (h % 6) as i32,
        j * TREE_CELL + 2 + (h >> 8) as i32 % 6,
    );
    let Some(top) = ceiling_at(c, x, z) else {
        return;
    };
    let floor = floor_at(c, x, z);
    let tall = (7 + (h >> 16) as i32 % 8).min(top - floor - 3);
    if (h >> 24) % 100 >= 78 || tall < 5 || ragged(x, z, c.x, c.z, c.r) > 0.85 {
        return;
    }
    let inside = |x: i32, z: i32| x >= x0 && x <= x1 && z >= z0 && z <= z1;
    let crown = 3 + (h >> 32) as i32 % 2;
    let y1 = floor + tall;
    let heart = (h >> 40).is_multiple_of(3);
    for dx in -crown - 1..=crown + 1 {
        for dz in -crown - 1..=crown + 1 {
            let (bx, bz) = (x + dx, z + dz);
            if !inside(bx, bz) {
                continue;
            }
            // Trunk and roots.
            if (0..=1).contains(&dx) && (0..=1).contains(&dz) {
                for y in floor + 1..=y1 {
                    set(
                        ed,
                        "pale_oak_log",
                        &[("axis", "y")],
                        (bx, y, bz),
                        &[STONE, AIR],
                    );
                    ed.set_block_absolute(AIR, bx, y, bz, None, None);
                }
                if heart && dx == 0 && dz == 0 {
                    set(
                        ed,
                        "creaking_heart",
                        &[
                            ("axis", "y"),
                            ("creaking_heart_state", "dormant"),
                            ("natural", "true"),
                        ],
                        (bx, floor + 2 + tall / 3, bz),
                        &[Block::drawn("pale_oak_log").unwrap_or(AIR)],
                    );
                }
                if heart && dx == 0 && dz == 0 {
                    let y = floor + 2 + tall / 3;
                    for (face, ox, oy, oz) in
                        [("east", -1, 0, 0), ("south", 0, 1, -1), ("east", -1, -1, 0)]
                    {
                        if inside(bx + ox, bz + oz) {
                            set(
                                ed,
                                "resin_clump",
                                &[(face, "true")],
                                (bx + ox, y + oy, bz + oz),
                                &[AIR],
                            );
                        }
                    }
                }
            } else if (-1..=2).contains(&dx)
                && (-1..=2).contains(&dz)
                && hash(bx, 3, bz, 6) % 100 < 30
            {
                set(
                    ed,
                    "pale_oak_wood",
                    &[("axis", "y")],
                    (bx, floor_at(c, bx, bz) + 1, bz),
                    &[],
                );
            }
            // Crown: two wide layers and a small cap, ragged at the rim.
            let r2 = (f64::from(dx) - 0.5).powi(2) + (f64::from(dz) - 0.5).powi(2);
            for (up, r) in [(-1, crown), (0, crown), (1, crown - 1), (2, crown - 3)] {
                let edge = f64::from(r) + 0.5 + f64::from((hash(bx, up, bz, 7) % 10) as u32) / 12.0;
                if r > 0 && r2 <= edge * edge && ceiling_at(c, bx, bz).is_some_and(|t| y1 + up <= t)
                {
                    set(
                        ed,
                        "pale_oak_leaves",
                        &[("persistent", "true")],
                        (bx, y1 + up, bz),
                        &[],
                    );
                }
            }
            if r2 <= f64::from(crown * crown) && hash(bx, 4, bz, 8) % 100 < 26 {
                let low = y1 - 2;
                if ed.check_for_block_absolute(
                    bx,
                    low + 1,
                    bz,
                    Some(&[Block::drawn("pale_oak_leaves").unwrap_or(AIR)]),
                    None,
                ) {
                    hang(
                        ed,
                        (bx, low, bz),
                        1 + (hash(bx, 5, bz, 9) % 5) as i32,
                        floor_at(c, bx, bz) + 3,
                    );
                }
            }
        }
    }
}

// ---- the way into a stronghold ----

/// Whether a ruin may stand over (x, z): open ground, no water, nothing built.
pub fn way_in_free(ed: &WorldEditor, x: i32, z: i32) -> bool {
    (-6..=6).step_by(2).all(|dx| {
        (-6..=6).step_by(2).all(|dz| {
            let (bx, bz) = (x + dx, z + dz);
            let g = ed.get_ground_level(bx, bz);
            !ed.check_for_block_absolute(bx, g, bz, Some(&[WATER]), None)
                && (1..=3).all(|up| {
                    ed.get_block_absolute(bx, g + up, bz).is_none_or(|b| {
                        b == AIR
                            || b.try_name().is_some_and(|n| {
                                [
                                    "grass",
                                    "fern",
                                    "leaves",
                                    "log",
                                    "flower",
                                    "bush",
                                    "poppy",
                                    "dandelion",
                                    "snow",
                                ]
                                .iter()
                                .any(|k| n.contains(k))
                            })
                    })
                })
        })
    })
}

/// The old way into a stronghold: a stair wound about a pillar from the gate room (`at`, the
/// cell a player stands in) up to the land, and a ruin over it.
pub fn way_in(ed: &mut WorldEditor, [x, y, z]: [i32; 3], room_top: i32) {
    const RING: [(i32, i32); 8] = [
        (-1, -1),
        (0, -1),
        (1, -1),
        (1, 0),
        (1, 1),
        (0, 1),
        (-1, 1),
        (-1, 0),
    ];
    let ground = ed.get_ground_level(x, z);
    let put = |ed: &mut WorldEditor, b: Block, bx: i32, by: i32, bz: i32| {
        ed.set_block_absolute(b, bx, by, bz, None, Some(&[BEDROCK]));
    };
    let stone = |x: i32, y: i32, z: i32| {
        if hash(x, y, z, 12).is_multiple_of(4) {
            MOSSY_STONE_BRICKS
        } else {
            STONE_BRICKS
        }
    };
    for by in y..=ground + 4 {
        for dx in -2i32..=2 {
            for dz in -2i32..=2 {
                let (bx, bz) = (x + dx, z + dz);
                if dx.abs() < 2 && dz.abs() < 2 {
                    put(ed, AIR, bx, by, bz);
                } else if by > room_top && by <= ground {
                    put(ed, stone(bx, by, bz), bx, by, bz);
                }
            }
        }
        if by <= ground + 1 {
            put(ed, stone(x, by, z), x, by, z);
        }
    }
    // One step a block: the ring is gone round every 8, so there is room over every step.
    for k in 0..=(ground - y).max(0) {
        let i = (k as usize) % 8;
        let (dx, dz) = RING[i];
        let (px, pz) = RING[(i + 7) % 8];
        let facing = match (dx - px, dz - pz) {
            (1, _) => "east",
            (-1, _) => "west",
            (_, 1) => "south",
            _ => "north",
        };
        ed.set_block_absolute(AIR, x + dx, y + k, z + dz, None, Some(&[BEDROCK]));
        set(
            ed,
            "stone_brick_stairs",
            &[("facing", facing), ("half", "bottom")],
            (x + dx, y + k, z + dz),
            &[AIR],
        );
    }
    // The ruin: broken walls 4 out, a paved floor round the stair's head, a lamp.
    for dx in -4i32..=4 {
        for dz in -4i32..=4 {
            let (bx, bz) = (x + dx, z + dz);
            let g = ed.get_ground_level(bx, bz);
            let rim = dx.abs() == 4 || dz.abs() == 4;
            if dx.abs() > 1 || dz.abs() > 1 {
                if !hash(bx, 0, bz, 13).is_multiple_of(5) {
                    put(
                        ed,
                        if hash(bx, 1, bz, 13).is_multiple_of(3) {
                            MOSSY_COBBLESTONE
                        } else {
                            COBBLESTONE
                        },
                        bx,
                        g,
                        bz,
                    );
                }
                let corner = dx.abs() == 4 && dz.abs() == 4;
                let tall = if corner {
                    3 + (hash(bx, 2, bz, 13) % 3) as i32
                } else {
                    (hash(bx, 2, bz, 13) % 4) as i32
                };
                // An opening on the south side.
                if rim && !(dz == 4 && dx.abs() < 2) {
                    for up in 1..=tall {
                        put(ed, stone(bx, up, bz), bx, g + up, bz);
                    }
                }
            }
        }
    }
    set(
        ed,
        "lantern",
        &[("hanging", "false")],
        (x, ground + 2, z),
        &[AIR],
    );
}

// ---- the mushroom island ----

/// A low island raised from the sea floor, with mycelium and giant mushrooms.
fn island(ed: &mut WorldEditor, c: &Round, (x0, x1, z0, z1): Rect) {
    let height = |x: i32, z: i32| {
        let d = ragged(x, z, c.x, c.z, c.r);
        (d < 1.25).then(|| {
            (f64::from(c.r / 9) * (1.0 - d * d)
                + 2.0 * noise(f64::from(x), f64::from(z), 17.0, 8109))
            .round() as i32
        })
    };
    let reach = c.r * 9 / 5;
    let wet = |ed: &WorldEditor, x: i32, y: i32, z: i32| {
        ed.get_block_absolute(x, y, z).is_none_or(|b| {
            b == AIR
                || b == WATER
                || b.try_name().is_some_and(|n| {
                    n.contains("kelp") || n.contains("seagrass") || n == "sea_pickle"
                })
        })
    };
    for x in (c.x - reach).max(x0)..=(c.x + reach).min(x1) {
        for z in (c.z - reach).max(z0)..=(c.z + reach).min(z1) {
            let Some(up) = height(x, z) else { continue };
            let sea = ed.get_ground_level(x, z);
            let top = sea + up;
            let mut floor = sea;
            while floor > sea - 40 && wet(ed, x, floor, z) {
                floor -= 1;
            }
            for y in floor + 1..=top {
                let b = if y > top - 3 { DIRT } else { STONE };
                ed.set_block_absolute(b, x, y, z, None, Some(&[BEDROCK]));
            }
            if up >= 1 {
                set(ed, "mycelium", &[], (x, top, z), &[DIRT]);
                match hash(x, 0, z, 10) % 100 {
                    0..=2 => set(ed, "red_mushroom", &[], (x, top + 1, z), &[]),
                    3..=6 => set(ed, "brown_mushroom", &[], (x, top + 1, z), &[]),
                    _ => {}
                }
            }
        }
    }
    // Giant mushrooms, one to a 17 block cell.
    for i in (c.x - c.r).div_euclid(17)..=(c.x + c.r).div_euclid(17) {
        for j in (c.z - c.r).div_euclid(17)..=(c.z + c.r).div_euclid(17) {
            let h = hash(i, 0, j, 11);
            let (x, z) = (
                i * 17 + 3 + (h % 10) as i32,
                j * 17 + 3 + (h >> 8) as i32 % 10,
            );
            if (h >> 16) % 100 >= 45 || ragged(x, z, c.x, c.z, c.r) > 0.7 {
                continue;
            }
            let Some(up) = height(x, z) else { continue };
            let base = ed.get_ground_level(x, z) + up;
            let tall = 5 + (h >> 24) as i32 % 4;
            let cap = if (h >> 32).is_multiple_of(2) {
                "red_mushroom_block"
            } else {
                "brown_mushroom_block"
            };
            for dx in -3i32..=3 {
                for dz in -3i32..=3 {
                    let (bx, bz) = (x + dx, z + dz);
                    if bx < x0 || bx > x1 || bz < z0 || bz > z1 {
                        continue;
                    }
                    if dx == 0 && dz == 0 {
                        for y in base + 1..base + tall {
                            set(ed, "mushroom_stem", &[], (bx, y, bz), &[]);
                        }
                    }
                    if dx.abs() + dz.abs() < 6 {
                        set(ed, cap, &[], (bx, base + tall, bz), &[]);
                        if dx.abs() == 3 || dz.abs() == 3 {
                            set(ed, cap, &[], (bx, base + tall - 1, bz), &[]);
                        }
                    }
                }
            }
        }
    }
}

/// The chunk's biome containers per section: the surface names over the land, cave biomes under
/// it. `deep` are the sections that already differ (rivers over sea); a section with a cave cell
/// replaces its entry. `surf` is the ground of the cell `zi * 4 + xi`.
pub fn sections(
    (cx, cz): (i32, i32),
    names: &[&'static str; 16],
    surf: &[i32; 16],
    deep: &mut Vec<(i8, fastnbt::Value)>,
    bottom: i32,
) {
    let highest = surf.iter().copied().max().unwrap_or(0);
    for sy in bottom.div_euclid(16)..=highest.div_euclid(16) {
        let mut cells: [&'static str; 64] = std::array::from_fn(|i| names[i % 16]);
        let mut changed = false;
        for (i, cell) in cells.iter_mut().enumerate() {
            let col = i % 16;
            let y = sy * 16 + (i / 16) as i32 * 4 + 2;
            let name = names[col];
            // Under the sea the ground lies lower than its surface.
            let margin = if name.ends_with("ocean") { 34 } else { 10 };
            if y >= surf[col] - margin {
                continue;
            }
            let (x, z) = (
                cx * 16 + (col % 4) as i32 * 4 + 2,
                cz * 16 + (col / 4) as i32 * 4 + 2,
            );
            if let Some(n) = underground(x, y, z, surf[col]) {
                *cell = n;
                changed = true;
            }
        }
        if changed {
            let Ok(sy) = i8::try_from(sy) else { continue };
            deep.retain(|d| d.0 != sy);
            deep.push((sy, crate::biome::biome_nbt_of(&cells)));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_patch_has_no_round_edge_and_a_cavern_stays_in_its_box() {
        // Under 1 in the middle, over 1 far out, and not a circle in between.
        assert!(ragged(0, 0, 0, 0, 100) < 1.0 && ragged(300, 0, 0, 0, 100) > 1.0);
        let at_rim: Vec<f64> = [(80, 0), (0, 80), (-80, 0), (0, -80)]
            .iter()
            .map(|&(x, z)| ragged(x, z, 0, 0, 100))
            .collect();
        assert!(at_rim.iter().any(|d| (d - at_rim[0]).abs() > 0.01));
        let c = Cavern {
            x: 0,
            z: 0,
            y: 0,
            r: 40,
            h: 24,
            way: 0.0,
        };
        for x in -80..80 {
            if let Some(top) = ceiling_at(&c, x, 3) {
                assert!(top <= c.y + c.h + 8 && floor_at(&c, x, 3) >= c.y - 6);
            }
        }
    }
}

#[cfg(test)]
mod direct_tests {
    use super::*;

    #[test]
    fn places_turn_with_the_area() {
        let frame = XZBBox::rect_from_min_max(0, 0, 1023, 1023).unwrap();
        for (angle, at) in [(0.0, (714, 612)), (30.0, (637, 700)), (90.0, (411, 714))] {
            let d = Direct {
                dx: -720,
                dz: 4830,
                angle,
                frame: frame.clone(),
            };
            // 202.5 east and 100.5 south of the middle; a clockwise turn takes east to south.
            let (x, z) = d.to_run(1434, -4218);
            assert!(
                (x - at.0).abs() <= 1 && (z - at.1).abs() <= 1,
                "{angle}: {x},{z}"
            );
            let (bx, bz) = d.to_mini(x, z);
            assert!(
                (bx - 1434).abs() <= 1 && (bz + 4218).abs() <= 1,
                "{angle}: back {bx},{bz}"
            );
            assert!(d.holds(x, z, 96), "{angle}");
            assert_eq!(d.holds(30, 30, 20), angle != 30.0, "{angle}: a corner");
        }
    }
}

#[cfg(test)]
mod plane_tests {
    use super::*;

    /// The table's caverns lie below a mini world's bedrock plane: they are built over it.
    #[test]
    fn a_cavern_never_reaches_the_plane() {
        use crate::world_editor::{set_terrain_floor_y, terrain_floor_y, FLOOR_TEST_LOCK};
        let _g = FLOOR_TEST_LOCK.lock().unwrap_or_else(|p| p.into_inner());
        set_terrain_floor_y(62);
        let top = terrain_floor_y() + crate::world_editor::common::BEDROCK_LAYERS;
        let c = Cavern {
            x: 1062,
            z: -4158,
            y: -30,
            r: 46,
            h: 24,
            way: 0.0,
        };
        for x in c.x - c.r..=c.x + c.r {
            for z in c.z - c.r..=c.z + c.r {
                assert!(floor_at(&c, x, z) - 3 >= top - 1, "{x},{z}");
            }
        }
        set_terrain_floor_y(crate::world_editor::DEFAULT_MIN_Y);
    }
}
