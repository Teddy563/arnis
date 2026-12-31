//! The ground of Arnis Infinite that is not houses and streets: canals with their quays and
//! footbridges. Pure functions of the seed and a cell, as columns of blocks.

use crate::infinite_city_column::{Column, Mat};
use crate::infinite_city_map::{kind, MapCell};
use crate::infinite_city_plan::*;

/// Where the water of a canal stands (its surface block) and its solid floor.
const SURFACE: i32 = -1;
const FLOOR: i32 = -4;
/// Footbridges over a canal are this far apart.
const BRIDGES: i64 = 52;

const fn shown(kind: u8, height: u8, part: u8) -> MapCell {
    MapCell {
        kind,
        height,
        part,
        glitch: 0,
    }
}

/// The canal at `x, z`; `ground` says whether an avenue runs here, which crosses on a bridge.
pub fn canal(seed: u64, x: i64, z: i64, ground: MapCell, col: &mut Column) -> Option<MapCell> {
    let off = canal_off(seed, x, z).abs();
    // a lake needs no canal
    if off > CANAL_HALF + QUAY || place(seed, x, z).region == Region::Lake {
        return None;
    }
    // a bridge is a road already over a river
    let road = matches!(ground.kind, kind::AVENUE | kind::STREET | kind::BRIDGE);
    // the footbridge of this stretch: 3 wide, somewhere in its BRIDGES blocks
    let stretch = x.div_euclid(BRIDGES);
    let at = stretch * BRIDGES + Rng::new(seed, salt::CANAL + 2, stretch, 0).range(6, BRIDGES - 7);
    let across = (x - at).abs() <= 1;
    // a footbridge lands where it meets a road bridge: no parapet across it
    let deck = match deck(seed, x, z) {
        Deck::Rail if across && off <= CANAL_HALF + 2 => Deck::None,
        d => d,
    };
    let paved = matches!(deck, Deck::Road | Deck::Pave);
    let mut top = shown(kind::PAVEMENT, 0, 0);
    if off <= CANAL_HALF {
        col.set(Mat::Water, FLOOR + 1, SURFACE);
        col.at(Mat::StoneBrick, FLOOR);
        if road {
            top = shown(kind::BRIDGE, 0, 0);
        } else if paved || deck == Deck::Rail {
            top = bridge_edge(deck, col);
        } else {
            col.set(Mat::Air, 0, 3);
            top = shown(kind::WATER, 0, 0);
        }
    } else if off == CANAL_HALF + 1 {
        // the bank wall; a road goes on over it
        col.set(Mat::StoneBrick, FLOOR, if road { -1 } else { 0 });
    } else if !road {
        col.at(Mat::Smooth, 0);
    }
    if road && off > CANAL_HALF {
        top = ground;
    }
    // the quay's railing, open for a street and for the footbridge
    if off == CANAL_HALF + 1 && !road && !paved && !across {
        col.at(Mat::Railing, 1);
        top = shown(kind::PAVEMENT, 1, 1);
    }
    // the arch, half a block at a time
    if across && !road && !paved && off <= CANAL_HALF + 2 {
        let halves = (2 + (CANAL_HALF + 3 - off) as i32).min(6);
        let step = (halves - 1).div_euclid(2);
        let slab = halves % 2 == 1;
        // open above the deck, then the step itself
        col.set(Mat::Air, step + 1, step + 3);
        col.at(if slab { Mat::Slab } else { Mat::StoneBrick }, step);
        top = shown(kind::BRIDGE, step.max(0) as u8, 0);
        if (x - at).abs() == 1 && off <= CANAL_HALF + 1 {
            col.at(Mat::FenceX, step + 1);
            top.part = 1;
        }
    }
    Some(top)
}

// ---------------------------------------------------------------- road bridges

/// What a cell of water or of a bank is to the roads that cross there.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Deck {
    Road,
    Pave,
    Rail,
    None,
}

thread_local! {
    static ROADS: Memo<bool> = Memo::new();
    static BESIDE: Memo<bool> = Memo::new();
    static OPEN: Memo<bool> = Memo::new();
    static BIG: Memo<bool> = Memo::new();
    static WIDE: Memo<bool> = Memo::new();
    static CARRIED: Memo<bool> = Memo::new();
}

/// Whether a street, an avenue or the diagonal one runs over `x, z`.
fn on_road(seed: u64, x: i64, z: i64) -> bool {
    ROADS.with(|m| {
        m.get((seed ^ u64::from(city_share()) << 52, x, z), || {
            let mut i = x.div_euclid(AVENUE);
            if (i - 1..=i + 2).any(|a| {
                (x - avenue_x(seed, a, z)).abs() <= if avenue_half(seed, a) > 4 { 4 } else { 2 }
            }) {
                return true;
            }
            if diagonal(seed, x, z).0.abs() <= 4.5 {
                return true;
            }
            while x < avenue_x(seed, i, z) {
                i -= 1;
            }
            while x >= avenue_x(seed, i + 1, z) {
                i += 1;
            }
            let j = (z + CROSS / 2).div_euclid(CROSS);
            (j - 1..=j + 1)
                .any(|c| (z - cross_z(seed, i, c)).abs() <= 2 && cross_street(seed, i, c))
        })
    })
}

/// The smallest piece of water left open beside a bridge: smaller, or narrower than 4, is paved.
const POOL: usize = 60;

fn memo(
    cache: &'static std::thread::LocalKey<Memo<bool>>,
    seed: u64,
    x: i64,
    z: i64,
    make: impl FnOnce() -> bool,
) -> bool {
    cache.with(|m| m.get((seed ^ u64::from(city_share()) << 52, x, z), make))
}

/// Whether a bridge covers `x, z`, be it for a road or to leave no scrap of water.
fn carried(seed: u64, x: i64, z: i64) -> bool {
    memo(&CARRIED, seed, x, z, || covered(seed, x, z))
}

fn covered(seed: u64, x: i64, z: i64) -> bool {
    let by_road = |x, z| memo(&BESIDE, seed, x, z, || carries(seed, x, z));
    by_road(x, z)
        || (wet(seed, x, z)
            && road_near(seed, x, z) <= 13
            && !(-1..=1).any(|a| (-1..=1).any(|b| big(seed, x + a, z + b))))
}

fn wet(seed: u64, x: i64, z: i64) -> bool {
    canal_off(seed, x, z).abs() <= CANAL_HALF || river_off(seed, x, z).abs() <= RIVER_HALF
}

/// Water with no road or railing on or beside it: what one sees of it from a bridge.
fn open(seed: u64, x: i64, z: i64) -> bool {
    memo(&OPEN, seed, x, z, || {
        wet(seed, x, z)
            && !(-1..=1).any(|a| {
                (-1..=1).any(|b| memo(&BESIDE, seed, x + a, z + b, || carries(seed, x + a, z + b)))
            })
    })
}

/// Whether `x, z` is open water 4 wide, in a piece of at least `POOL` such cells.
fn big(seed: u64, x: i64, z: i64) -> bool {
    let wide = |x: i64, z: i64| {
        memo(&WIDE, seed, x, z, || {
            open(seed, x, z)
                && (x - 3..=x)
                    .any(|a| (z - 3..=z).any(|b| (0..16).all(|k| open(seed, a + k % 4, b + k / 4))))
        })
    };
    memo(&BIG, seed, x, z, || {
        if !wide(x, z) {
            return false;
        }
        let mut found = vec![(x, z)];
        let mut at = 0;
        while at < found.len() && found.len() < POOL {
            let (x, z) = found[at];
            at += 1;
            for next in [(x + 1, z), (x - 1, z), (x, z + 1), (x, z - 1)] {
                if !found.contains(&next) && wide(next.0, next.1) {
                    found.push(next);
                }
            }
        }
        let big = found.len() >= POOL;
        // the rest of the piece answers the same: saves the walk for the cells beside
        for &(x, z) in &found {
            memo(&BIG, seed, x, z, || big);
        }
        big
    })
}

/// Whether a bridge carries `x, z`: a road or the pavement beside it, or the gap between two
/// roads that meet over the water, so that they are one bridge with no hole in it.
fn carries(seed: u64, x: i64, z: i64) -> bool {
    const REACH: i64 = 10;
    const POCKET: i64 = 14;
    if (-1..=1).any(|a| (-1..=1).any(|b| on_road(seed, x + a, z + b))) {
        return true;
    }
    let toward = |a: i64, b: i64, far: i64| (2..=far).any(|k| on_road(seed, x + a * k, z + b * k));
    // water with a road on three of its four sides is inside the junction, not beside it
    [(1, 0), (0, 1), (1, 1), (1, -1)]
        .iter()
        .any(|&(a, b)| toward(a, b, REACH) && toward(-a, -b, REACH))
        || [(1, 0), (-1, 0), (0, 1), (0, -1)]
            .iter()
            .filter(|d| toward(d.0, d.1, POCKET))
            .count()
            >= 3
}

/// The railing stands beside what is carried; a notch with it on three sides is shut too.
fn railed(seed: u64, x: i64, z: i64) -> bool {
    let beside = |x: i64, z: i64| (-1..=1).any(|a| (-1..=1).any(|b| carried(seed, x + a, z + b)));
    // a notch with the railing on three of its sides is shut too
    beside(x, z)
        || [(1, 0), (-1, 0), (0, 1), (0, -1)]
            .iter()
            .filter(|d| beside(x + d.0, z + d.1))
            .count()
            >= 3
}

/// The bridge at a cell near water: its road, its pavement and the railing along both sides.
pub fn deck(seed: u64, x: i64, z: i64) -> Deck {
    if road_near(seed, x, z) > 14 {
        Deck::None
    } else if on_road(seed, x, z) {
        Deck::Road
    } else if carried(seed, x, z) {
        Deck::Pave
    } else if railed(seed, x, z) {
        Deck::Rail
    } else {
        Deck::None
    }
}

/// The blocks of a bridge beside its road.
fn bridge_edge(deck: Deck, col: &mut Column) -> MapCell {
    if deck == Deck::Rail {
        col.at(Mat::StoneBrick, 0);
        col.at(Mat::Railing, 1);
        return shown(kind::BRIDGE, 1, 1);
    }
    col.at(
        if deck == Deck::Road {
            Mat::Road
        } else {
            Mat::Smooth
        },
        0,
    );
    col.set(Mat::Air, 1, 3);
    shown(kind::BRIDGE, 0, 0)
}

// ---------------------------------------------------------------- open land and rivers

/// Deepest water and highest hill.
const DEEPEST: i64 = 12;
const HILL: f64 = 16.0;

/// A tree `tall` blocks high whose trunk stands at distance `dx, dz`, rooted on `base`.
fn tree_at(
    kind_of: u64,
    tall: i32,
    base: i32,
    dx: i64,
    dz: i64,
    col: &mut Column,
) -> Option<(u8, bool)> {
    let (log, leaves) = [
        (Mat::OakLog, Mat::OakLeaves),
        (Mat::BirchLog, Mat::BirchLeaves),
        (Mat::SpruceLog, Mat::SpruceLeaves),
        (Mat::DarkLog, Mat::DarkLeaves),
    ][kind_of as usize % 4];
    let d = dx.abs().max(dz.abs());
    let conifer = kind_of % 4 == 2;
    if d > 2 || (dx.abs() == 2 && dz.abs() == 2) {
        return None;
    }
    let top = base + tall;
    if conifer {
        // narrowing rings
        let low = match d {
            2 => (top - 5, top - 4),
            1 => (top - 5, top - 1),
            _ => (top, top + 1),
        };
        col.set(leaves, low.0, low.1);
    } else {
        col.set(
            leaves,
            top - 2 - i32::from(d < 2),
            if d == 2 {
                top - 1
            } else {
                top + i32::from(d == 0 || dx == 0 || dz == 0)
            },
        );
    }
    if d == 0 {
        col.set(log, base + 1, top - 1);
    }
    let high = if d == 2 { top - 1 } else { top + 1 };
    Some((high.clamp(0, 255) as u8, d == 0))
}

/// The trees over a cell, one to a square `gap` wide, `share` percent of the squares filled.
/// `stands` says for the cell of a trunk whether a tree can grow there, and at what height,
/// so no crown hangs without its trunk.
fn trees(
    seed: u64,
    x: i64,
    z: i64,
    gap: i64,
    share: i64,
    stands: &dyn Fn(i64, i64) -> Option<i32>,
    col: &mut Column,
) -> Option<(u8, bool)> {
    let mut top: Option<(u8, bool)> = None;
    let (i, j) = (x.div_euclid(gap), z.div_euclid(gap));
    for a in i - 1..=i + 1 {
        for c in j - 1..=j + 1 {
            let mut r = Rng::new(seed, salt::REGION + 20 + gap as u64, a, c);
            if r.range(0, 99) >= share {
                continue;
            }
            let (tx, tz) = (a * gap + r.range(1, gap - 2), c * gap + r.range(1, gap - 2));
            let kind_of = r.pick(&[0, 0, 0, 1, 1, 2, 2, 3]) as u64;
            let tall = r.range(5, 9) as i32;
            // only the crowns that reach this cell need their trunk looked at
            if (x - tx).abs() > 2 || (z - tz).abs() > 2 {
                continue;
            }
            let Some(base) = stands(tx, tz) else { continue };
            if let Some((h, trunk)) = tree_at(kind_of, tall, base, x - tx, z - tz, col) {
                top = Some((
                    top.map_or(h, |t| t.0.max(h)),
                    trunk || top.is_some_and(|t| t.1),
                ));
            }
        }
    }
    top
}

/// How far inside a lake its water begins.
fn shore_at(seed: u64, x: i64, z: i64) -> i64 {
    14 + (60.0 * noise(seed, salt::REGION + 36, x, z, 110)
        + 20.0 * noise(seed, salt::REGION + 37, x, z, 37)) as i64
}

/// Still water `deep` blocks down from the surface, on a solid floor.
fn water(deep: i64, col: &mut Column) {
    let floor = SURFACE - deep as i32;
    col.set(Mat::Air, 0, 2);
    col.set(Mat::Water, floor + 1, SURFACE);
    col.set(Mat::Stone, floor - 1, floor - 1);
    col.at(Mat::Sand, floor);
}

/// The height of the land of a forest or park: nothing near roads, water and the city.
fn hill(seed: u64, x: i64, z: i64, inside: i64, road: i64) -> i32 {
    let fade = |d: i64, from: i64| ((d - from) as f64 / 40.0).clamp(0.0, 1.0);
    let canal = canal_off(seed, x, z).abs();
    let river = river_off(seed, x, z).abs();
    let flat = fade(inside, 12)
        .min(fade(road, 8))
        .min(fade(canal, CANAL_HALF + QUAY + 2))
        .min(fade(river, RIVER_HALF + 4));
    let lift = (noise(seed, salt::REGION + 30, x, z, 150) - 0.45).max(0.0) * 2.0;
    (lift.min(1.0) * HILL * flat).round() as i32
}

/// How far from the nearest road that goes through open land.
fn road_near(seed: u64, x: i64, z: i64) -> i64 {
    let i = x.div_euclid(AVENUE);
    let avenue = (i - 1..=i + 2)
        .map(|a| (x - avenue_x(seed, a, z)).abs())
        .min()
        .unwrap_or(99)
        .min(diagonal(seed, x, z).0.abs() as i64);
    // the cross street of this strip, where one is near
    let mut i = i;
    while x < avenue_x(seed, i, z) {
        i -= 1;
    }
    while x >= avenue_x(seed, i + 1, z) {
        i += 1;
    }
    let j = (z + CROSS / 2).div_euclid(CROSS);
    (j - 1..=j + 1)
        .filter(|&c| cross_street(seed, i, c))
        .map(|c| (z - cross_z(seed, i, c)).abs())
        .fold(avenue, i64::min)
}

/// A path: along the middle values of a slow noise.
fn path(seed: u64, what: u64, x: i64, z: i64, wave: i64) -> bool {
    (noise(seed, what, x, z, wave) - 0.5).abs() < 2.2 / wave as f64
}

/// Open land and rivers at `x, z`; `ground` is what the city would have there.
pub fn land(seed: u64, x: i64, z: i64, ground: MapCell, col: &mut Column) -> Option<MapCell> {
    let p = place(seed, x, z);
    let river = river_off(seed, x, z).abs();
    // where a wrong district reaches into open land, the slanted avenue still goes through
    let slant = ground.kind == kind::GLITCH && diagonal(seed, x, z).0.abs() <= 4.5;
    let avenue = slant || matches!(ground.kind, kind::AVENUE | kind::STREET);
    // the shore of a lake, never straight
    let shore = shore_at(seed, x, z);
    let in_lake = p.region == Region::Lake && p.inside > shore;
    // a river runs into a lake and out of it again
    if river <= RIVER_HALF + 5 && !in_lake {
        let mut cell = river_cell(seed, p.region == Region::City, river, avenue, x, z, col);
        if cell.kind == kind::AVENUE {
            cell = ground;
        }
        return Some(cell);
    }
    if p.region == Region::City {
        return None;
    }
    // the avenues go on through, on flat ground
    if avenue {
        return Some(ground);
    }
    // whatever street or paving the city laid here goes
    let mut top = shown(kind::MEADOW, 0, 0);
    let (u, v) = (x - p.at.0, z - p.at.1);
    let turf = |col: &mut Column| col.at(Mat::Grass, 0);
    // what a tree needs where its trunk is: the same kind of land, and nothing else there
    let stands = |tx: i64, tz: i64| -> Option<i32> {
        let q = place(seed, tx, tz);
        if q.region != p.region
            || river_off(seed, tx, tz).abs() <= RIVER_HALF + 6
            || canal_off(seed, tx, tz).abs() <= CANAL_HALF + QUAY
        {
            return None;
        }
        let road = road_near(seed, tx, tz);
        if road <= 4 {
            return None;
        }
        let clearing = || noise(seed, salt::REGION + 34, tx, tz, 80);
        match q.region {
            Region::Park | Region::Forest => {
                let forest = q.region == Region::Forest;
                let high = hill(seed, tx, tz, q.inside, road);
                let walk = path(
                    seed,
                    salt::REGION + 32,
                    tx,
                    tz,
                    if forest { 170 } else { 90 },
                ) || !forest && path(seed, salt::REGION + 33, tx, tz, 130);
                let pond = !forest
                    && q.inside > 30
                    && noise(seed, salt::REGION + 31, tx, tz, 90) > 0.74
                    && high == 0;
                let open = if forest {
                    clearing() >= 0.68
                } else {
                    clearing() <= 0.55
                };
                (!walk && !pond && !open).then_some(high)
            }
            Region::Lake => {
                (q.inside <= shore_at(seed, tx, tz) - 6 && clearing() > 0.45).then_some(0)
            }
            Region::Sport => (q.inside > 10 && (tx - q.at.0).rem_euclid(56) > 50).then_some(0),
            _ => Some(0),
        }
    };
    let tree = |col: &mut Column, top: &mut MapCell, gap: i64, share: i64, k: u8| {
        if let Some((h, trunk)) = trees(seed, x, z, gap, share, &stands, col) {
            *top = shown(k, h, u8::from(trunk));
        }
    };
    let mut r = Rng::new(seed, salt::REGION + 40, x, z);
    match p.region {
        Region::City => unreachable!("handled above"),
        Region::Park | Region::Forest => {
            let forest = p.region == Region::Forest;
            let high = hill(seed, x, z, p.inside, road_near(seed, x, z));
            let pond = !forest
                && p.inside > 30
                && noise(seed, salt::REGION + 31, x, z, 90) > 0.74
                && high == 0;
            let walk = path(seed, salt::REGION + 32, x, z, if forest { 170 } else { 90 })
                || !forest && path(seed, salt::REGION + 33, x, z, 130);
            if pond {
                let deep = 1 + ((noise(seed, salt::REGION + 31, x, z, 90) - 0.74) * 20.0) as i64;
                water(deep.min(4), col);
                return Some(shown(kind::LAKE, 0, 0));
            }
            if high > 0 {
                col.set(Mat::Dirt, 0, high - 1);
            }
            if walk {
                col.at(if forest { Mat::DirtPath } else { Mat::Gravel }, high);
                return Some(shown(kind::PATH, high as u8, 0));
            }
            col.at(Mat::Grass, high);
            top = shown(
                if forest { kind::FOREST } else { kind::PARK },
                high as u8,
                0,
            );
            let clearing = noise(seed, salt::REGION + 34, x, z, 80);
            if forest {
                if let Some(house) = lonely_house(seed, x, z, p.inside, col) {
                    return Some(house);
                }
                tree(col, &mut top, 5, 74, kind::FOREST);
                if clearing >= 0.68 && top.height == high as u8 {
                    top.kind = kind::MEADOW;
                }
            } else {
                tree(col, &mut top, 8, 60, kind::PARK);
                // a playground now and then, and benches beside the paths
                if noise(seed, salt::REGION + 35, x, z, 70) > 0.78 && high == 0 && top.height == 0 {
                    col.at(Mat::Sand, 0);
                    top = shown(kind::SPORT, 0, 0);
                    if x.rem_euclid(9) == 0 && z.rem_euclid(7) < 4 {
                        col.set(Mat::Fence, 1, 3);
                        top = shown(kind::SPORT, 3, 0);
                    }
                } else if top.height == high as u8
                    && path(seed, salt::REGION + 32, x, z - 2, 90)
                    && x.rem_euclid(11) < 2
                {
                    col.at(Mat::Bench, high + 1);
                    top.height = (high + 1) as u8;
                }
            }
            if top.height == high as u8 && r.one_in(19) {
                col.at(if r.one_in(2) { Mat::Poppy } else { Mat::Daisy }, high + 1);
            }
        }
        Region::Lake => {
            if in_lake {
                let deep = 1 + (p.inside - shore) / 3;
                water(deep.min(DEEPEST), col);
                return Some(shown(kind::LAKE, 0, 0));
            }
            if p.inside > shore - 6 {
                col.at(Mat::Sand, 0);
                return Some(shown(kind::PATH, 0, 0));
            }
            turf(col);
            tree(col, &mut top, 7, 55, kind::FOREST);
        }
        Region::Baths => return Some(baths(seed, p, u, v, col)),
        Region::Fields => {
            // farmland in long strips, allotments with huts in between
            let allot = noise(seed, salt::REGION + 38, x, z, 200) > 0.55;
            if path(seed, salt::REGION + 32, x, z, 150) {
                col.at(Mat::DirtPath, 0);
                return Some(shown(kind::PATH, 0, 0));
            }
            if allot {
                let (a, b) = (x.rem_euclid(11), z.rem_euclid(13));
                turf(col);
                top = shown(kind::FIELD, 0, 1);
                if a == 0 || b == 0 {
                    if !(b == 0 && (4..=6).contains(&a)) {
                        col.at(Mat::Fence, 1);
                        top.height = 1;
                    }
                } else if (2..=5).contains(&a) && (2..=4).contains(&b) {
                    let edge = a == 2 || a == 5 || b == 2 || b == 4;
                    if edge && !(a == 3 && b == 4) {
                        col.set(Mat::Planks, 1, 3);
                    }
                    col.at(Mat::RoofSlab, 4);
                    top.height = 4;
                } else if (7..=9).contains(&a) && b > 1 {
                    col.at(Mat::Farmland, 0);
                    col.at(if a == 8 { Mat::Carrots } else { Mat::Wheat }, 1);
                }
            } else if v.rem_euclid(9) == 0 {
                water(1, col);
                top = shown(kind::WATER, 0, 0);
            } else {
                col.at(Mat::Farmland, 0);
                if u.rem_euclid(48) > 2 {
                    col.at(
                        if v.div_euclid(9) % 3 == 0 {
                            Mat::Carrots
                        } else {
                            Mat::Wheat
                        },
                        1,
                    );
                } else {
                    col.at(Mat::Dirt, 0);
                }
                top = shown(kind::FIELD, 0, 0);
            }
        }
        Region::Rail => {
            if p.inside < 8 {
                turf(col);
                return Some(top);
            }
            col.at(Mat::Gravel, 0);
            top = shown(kind::RAIL, 0, 0);
            let track = v.rem_euclid(6);
            if track == 2 {
                // strings of wagons stand here and there
                let (n, s) = (u.div_euclid(14), u.rem_euclid(14));
                let wagon = Rng::new(seed, salt::REGION + 41, n, v.div_euclid(6)).range(0, 9);
                col.at(Mat::TrackX, 1);
                top.part = 1;
                if wagon < 2 && (1..=12).contains(&s) {
                    col.set(if wagon == 0 { Mat::Red } else { Mat::Smooth }, 2, 4);
                    top.height = 4;
                }
            } else if (track == 1 || track == 3) && u.div_euclid(14) % 5 != 0 {
                let n = u.div_euclid(14);
                let wagon = Rng::new(seed, salt::REGION + 41, n, v.div_euclid(6)).range(0, 9);
                if wagon < 2 && (1..=12).contains(&u.rem_euclid(14)) {
                    col.set(if wagon == 0 { Mat::Red } else { Mat::Smooth }, 2, 4);
                    top = shown(kind::RAIL, 4, 2);
                }
            }
            if u.rem_euclid(40) == 0 && track == 5 {
                col.set(Mat::Fence, 1, 5);
                col.at(Mat::Lantern, 6);
                top.height = 6;
            }
        }
        Region::Sport => {
            // pitches 44 by 28 with a running track colour round them
            let (a, b) = (u.rem_euclid(56), v.rem_euclid(40));
            turf(col);
            if p.inside > 10 && a < 48 && b < 32 {
                let (pa, pb) = (a - 2, b - 2);
                if (0..=43).contains(&pa) && (0..=27).contains(&pb) {
                    let line = pa == 0
                        || pa == 43
                        || pb == 0
                        || pb == 27
                        || pa == 21
                        || (pa - 21).abs() + (pb - 14).abs() == 6;
                    col.at(if line { Mat::RoadLine } else { Mat::Green }, 0);
                    top = shown(kind::SPORT, 0, u8::from(line));
                    if (pa == 1 || pa == 42) && (11..=17).contains(&pb) {
                        let post = pb == 11 || pb == 17;
                        col.set(Mat::Fence, if post { 1 } else { 3 }, 3);
                        top.height = 3;
                    }
                } else {
                    col.at(Mat::Red, 0);
                    top = shown(kind::SPORT, 0, 2);
                }
            } else if a > 50 {
                tree(col, &mut top, 8, 80, kind::PARK);
            }
        }
        Region::Mall => return Some(mall(p, u, v, col)),
    }
    Some(top)
}

fn river_cell(
    seed: u64,
    city: bool,
    river: i64,
    avenue: bool,
    x: i64,
    z: i64,
    col: &mut Column,
) -> MapCell {
    if river <= RIVER_HALF {
        let deep = (3 + (RIVER_HALF - river) / 2).min(9);
        water(deep, col);
        if avenue {
            // the avenue goes over on a flat bridge
            col.at(Mat::Road, 0);
            return shown(kind::BRIDGE, 0, 0);
        }
        return match deck(seed, x, z) {
            Deck::None => shown(kind::RIVER, 0, 0),
            d => bridge_edge(d, col),
        };
    }
    if avenue {
        col.at(Mat::Road, 0);
        return shown(kind::AVENUE, 0, 0);
    }
    if city {
        // a quay wall, its rail, and the pavement behind it
        col.set(Mat::StoneBrick, -DEEPEST as i32, -1);
        col.at(Mat::Smooth, 0);
        if river == RIVER_HALF + 1 && !matches!(deck(seed, x, z), Deck::Road | Deck::Pave) {
            col.at(Mat::Railing, 1);
            if (x + z).rem_euclid(9) == 0 {
                col.at(Mat::Lantern, 2);
            }
            return shown(kind::PAVEMENT, 1, 1);
        }
        return shown(kind::PAVEMENT, 0, 0);
    }
    col.at(
        if river <= RIVER_HALF + 2 {
            Mat::Sand
        } else {
            Mat::Grass
        },
        0,
    );
    shown(kind::MEADOW, 0, 0)
}

/// A small house alone in the wood, one lantern in it.
fn lonely_house(seed: u64, x: i64, z: i64, inside: i64, col: &mut Column) -> Option<MapCell> {
    let (i, j) = (x.div_euclid(128), z.div_euclid(128));
    let mut r = Rng::new(seed, salt::REGION + 42, i, j);
    if inside < 40 || !r.one_in(3) {
        return None;
    }
    let (a, b) = (x - i * 128 - r.range(30, 90), z - j * 128 - r.range(30, 90));
    if !(-7..=7).contains(&a) || !(-6..=6).contains(&b) {
        return None;
    }
    // the clearing round it
    if a.abs() > 4 || b.abs() > 3 {
        col.at(Mat::Grass, 0);
        col.set(Mat::Air, 1, HILL as i32 + 12);
        return Some(shown(kind::MEADOW, 0, 0));
    }
    col.set(Mat::Air, 1, HILL as i32 + 12);
    col.at(Mat::Planks, 0);
    let edge = a.abs() == 4 || b.abs() == 3;
    if edge {
        col.set(Mat::Brick, 1, 4);
        if (a.abs() == 2 && b.abs() == 3) || (b == 0 && a.abs() == 4) {
            col.set(Mat::Glass, 2, 3);
        }
        if a == 0 && b == 3 {
            col.at(Mat::DoorLower, 1);
            col.at(Mat::DoorUpper, 2);
        }
    } else {
        match (a, b) {
            (0, 0) => col.at(Mat::HangingLantern, 4),
            (-3, -2) => col.at(Mat::Bed, 1),
            (3, -2) => col.at(Mat::Bookshelf, 1),
            _ => {}
        }
    }
    col.at(Mat::RoofSlab, 5);
    Some(shown(kind::BUILDING, 5, 1))
}

/// Public baths: open pools with lanes in lawns, and one great hall of tiled basins.
fn baths(seed: u64, p: Place, u: i64, v: i64, col: &mut Column) -> MapCell {
    // the hall in the middle: 61 by 45
    if u.abs() <= 30 && v.abs() <= 22 {
        col.set(Mat::Air, 1, 14);
        let wall = u.abs() == 30 || v.abs() == 22;
        // rooms: the great basin hall, and a row of smaller ones south of it
        let partition = v == 8 || v > 8 && (u + 30) % 15 == 0;
        let doorway = v == 8 && (u + 30) % 15 == 7 || (u + 30) % 15 == 0 && v == 15;
        let basin = (v < 4 && v > -18 && (u.abs() >= 3 && u.abs() <= 25))
            || (v > 11 && v < 19 && (3..=11).contains(&((u + 30) % 15)));
        col.at(
            if (u + v).rem_euclid(2) == 0 {
                Mat::Quartz
            } else {
                Mat::White
            },
            0,
        );
        if wall {
            col.set(Mat::Quartz, 1, 9);
            if (u + v).rem_euclid(5) < 2 {
                col.set(Mat::Glass, 5, 7);
            }
            if v == 22 && u.abs() <= 1 {
                col.set(Mat::Air, 1, 3);
            }
        } else if partition && !doorway {
            col.set(Mat::Prismarine, 1, 5);
        } else if basin {
            let lane = v < 4 && u.rem_euclid(5) == 0;
            col.at(if lane { Mat::Blue } else { Mat::LightBlue }, -4);
            col.set(Mat::Water, -3, -1);
            col.at(Mat::Air, 0);
        } else if u.rem_euclid(10) == 0 && v.rem_euclid(10) == 0 {
            col.set(Mat::Prismarine, 1, 9);
        }
        // the roof, with strips of glass over the water
        col.at(
            if !wall && u.rem_euclid(8) < 2 && v < 6 {
                Mat::Glass
            } else {
                Mat::Smooth
            },
            10,
        );
        if u.rem_euclid(8) == 4 && v.rem_euclid(9) == 0 && !wall {
            col.at(Mat::SeaLantern, 9);
        }
        return shown(kind::BUILDING, 10, 2);
    }
    let (a, b) = (u.rem_euclid(52), v.rem_euclid(34));
    let open = p.inside > 14 && (u.abs() > 36 || v.abs() > 28);
    if open
        && (6..=37).contains(&a)
        && (6..=23).contains(&b)
        && Rng::new(seed, salt::REGION + 43, u.div_euclid(52), v.div_euclid(34)).one_in(2)
    {
        let rim = a == 6 || a == 37 || b == 6 || b == 23;
        if rim {
            col.at(Mat::Quartz, 0);
            return shown(kind::PATH, 0, 0);
        }
        col.at(
            if (b - 6) % 4 == 0 {
                Mat::Blue
            } else {
                Mat::LightBlue
            },
            -3,
        );
        col.set(Mat::Water, -2, -1);
        col.at(Mat::Air, 0);
        return shown(kind::POOL, 0, 0);
    }
    if (4..=39).contains(&a) && (4..=25).contains(&b) && open {
        col.at(Mat::Quartz, 0);
        if a % 4 == 0 && b == 4 {
            col.at(Mat::RoofSlab, 1);
            return shown(kind::PATH, 1, 0);
        }
        return shown(kind::PATH, 0, 0);
    }
    col.at(Mat::Grass, 0);
    shown(kind::MEADOW, 0, 0)
}

/// An empty shopping centre behind its car park.
fn mall(p: Place, u: i64, v: i64, col: &mut Column) -> MapCell {
    if u.abs() <= 42 && (-40..=0).contains(&v) {
        col.set(Mat::Air, 1, 16);
        col.at(
            if (u.div_euclid(3) + v.div_euclid(3)).rem_euclid(2) == 0 {
                Mat::Quartz
            } else {
                Mat::Smooth
            },
            0,
        );
        let wall = u.abs() == 42 || v == -40 || v == 0;
        if wall {
            col.set(Mat::White, 1, 12);
            if v == 0 && u.rem_euclid(9) != 0 {
                col.set(Mat::Glass, 1, 4);
            }
            if v == 0 && u.abs() <= 2 {
                col.set(Mat::Air, 1, 3);
            }
        } else {
            // a gallery round an empty hall, shop fronts with nothing in them
            if u.abs() > 24 || v < -28 {
                col.at(Mat::Smooth, 6);
                if (u.abs() == 33 || v == -34) && (u + v).rem_euclid(8) != 0 {
                    col.set(Mat::Glass, 1, 4);
                }
            }
            if u.rem_euclid(12) == 0 && v.rem_euclid(12) == 0 {
                col.set(Mat::Smooth, 1, 11);
            }
            if u.rem_euclid(12) == 6 && v.rem_euclid(12) == 6 {
                col.at(Mat::SeaLantern, 11);
            }
        }
        col.at(
            if u.rem_euclid(14) < 3 && v > -36 && v < -4 && !wall {
                Mat::Glass
            } else {
                Mat::Smooth
            },
            12,
        );
        return shown(kind::BUILDING, 12, 2);
    }
    if u.abs() <= 60 && (-40..=56).contains(&v) && p.inside > 6 {
        let line = v > 6 && u.rem_euclid(4) == 0 && v.rem_euclid(12) < 6;
        col.at(if line { Mat::RoadLine } else { Mat::Road }, 0);
        if u.rem_euclid(24) == 0 && v.rem_euclid(24) == 9 && v > 6 {
            col.set(Mat::Fence, 1, 4);
            col.at(Mat::Lantern, 5);
            return shown(kind::PARKING, 5, 0);
        }
        return shown(kind::PARKING, 0, u8::from(line));
    }
    col.at(Mat::Grass, 0);
    shown(kind::MEADOW, 0, 0)
}
