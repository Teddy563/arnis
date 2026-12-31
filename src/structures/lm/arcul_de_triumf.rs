//! Arcul de Triumf (Bucharest, Q638278) at one block per metre, x east, y up, z south.
//!
//! Petre Antonescu's 1936 arch of Deva granite: 27 m tall on a 25 x 11.5 m base (ro.wikipedia), one
//! round-headed passage through the depth, 9.5 m wide, springing at about 11 m (ro.wikipedia: "11 m
//! inaltime, 9.5 m latime") with its crown near 16 m (Commons photos and the 2011 stamp: the opening
//! reaches about 0.6 of the height). Seen from the front (Commons photos, 2011 stamp): a moulded
//! archivolt with a keystone, a round medallion on each pier at the springing, tall relief panels
//! below them, winged victories in the spandrels, a frieze of relief panels under a strong cornice,
//! and a plain attic with an inscription band crowned by a low stepped crest. No statues stand on the
//! top. The short sides carry the large marble proclamation panels over a small door.
//! Warm beige stone (sandstone blocks), white marble panels (quartz).
//!
//! Built square (`u` along the front, `v` through the passage), then turned onto the OSM bearing
//! (long walls of way 217851530 at 20.2 degrees north of east) with `kit::turn`.

use super::kit::*;

/// Point on the ground the model anchor is pinned to (centre of the OSM footprint).
pub const LAT: f64 = 44.4671902;
pub const LON: f64 = 26.0781272;
/// OSM elements the model replaces besides those tagged `wikidata=Q638278`: the roof outline and the
/// building:part ways of the arch (they drew brown bands across the passage).
pub const OSM_IDS: &[(&str, u64)] = &[
    ("way", 1190798203),
    ("way", 1191615159),
    ("way", 1191615160),
    ("way", 1191615161),
    ("way", 1191615162),
    ("way", 1191615163),
    ("way", 1191615164),
    ("way", 1191615165),
    ("way", 1191615166),
    ("way", 1191615167),
    ("way", 1191615168),
    ("way", 1191615169),
    ("way", 1191615170),
    ("way", 1191615171),
    ("way", 1191615172),
    ("way", 1191615173),
    ("way", 1191615174),
    ("way", 1191615175),
    ("way", 1191615176),
    ("way", 1191615177),
    ("way", 1191615178),
    ("way", 1191615179),
    ("way", 1191615180),
    ("way", 1191615181),
    ("way", 1191724086),
    ("way", 1479986586),
    ("way", 1479986587),
    ("way", 1479986591),
];
/// Model XZ that lands on (`LAT`, `LON`).
pub const ANCHOR_X: f64 = ANCHOR.0;
pub const ANCHOR_Z: f64 = ANCHOR.1;
/// Model layer at ground level (layers below are dug in) and the shift against the sampled ground.
pub const GROUND_Y: i32 = DEPTH;
pub const GROUND_OFFSET: i32 = 0;
/// Blocks marking the interior that is dug out; empty digs out every column the model covers.
pub const INTERIOR_MARKER: &[Block] = &[];
pub const GROUND_OVERLAP: i32 = 0;
/// Half extents (m) of the box around the anchor whose OSM buildings the model hides.
pub const SUPPRESS_HALF_X: f64 = 14.5;
pub const SUPPRESS_HALF_Z: f64 = 10.0;
/// Farthest the model reaches from the anchor (m), and its height above `GROUND_Y` (top layer + 1 - GROUND_Y).
pub const REACH_M: i32 = 26;
pub const HEIGHT: i32 = 27;

/// Turn of the long axis, clockwise seen from above (east toward south): 20.2 degrees north of east.
const TURN_DEG: f64 = -20.2;
/// Square-frame grid size and the centre of the arch in it (cells).
const SIZE_X: i32 = 29;
const SIZE_Z: i32 = 39;
const CENTRE: (f64, f64) = (14.5, 19.5);
/// Model XZ of `CENTRE` after the turn (what `kit::turn` returns for the pivot).
const ANCHOR: (f64, f64) = (15.0, 22.0);

/// The road through the arch ran in a 6-7 m deep generated cut (ramps down on both sides, 36 m long, 7 m wide):
/// the model paves it level with the plaza over this half width and length and fills the cut with stone down
/// `DEPTH` layers, which are the layers below the ground layer.
const DEPTH: i32 = 9;
const PAVE_HALF: (f64, f64) = (6.0, 19.5);
/// Bollards (andesite wall posts, one block) across both mouths of the passage: just outside the plinth, every
/// second cell (about 1.6 blocks at the Bucharest ground scale, as the real posts about 1.5 m apart).
const BOLLARD_V: i32 = 6;
const BOLLARD_U: [i32; 5] = [-4, -2, 0, 2, 4];

// Half extents (m) in the arch's frame: u along the front, v through the passage.
const PLINTH: (f64, f64) = (12.5, 5.5);
const BODY: (f64, f64) = (11.5, 4.5);
const CORNICE: (f64, f64) = (12.5, 5.5);
const ATTIC: (f64, f64) = (11.5, 4.5);
const CAP: (f64, f64) = (12.5, 5.5);

// Layers.
const PLINTH_TOP: i32 = 1;
const FRIEZE: (i32, i32) = (18, 19);
const CORNICE_Y: i32 = 20;
const ATTIC_Y: (i32, i32) = (21, 24);
const CAP_Y: i32 = 25;
const CREST_Y: i32 = 26;

// The opening: half width, springing, archivolt width, outer reveal.
const OPEN_R: f64 = 4.75;
const SPRING_Y: f64 = 11.0;
const ARCHIVOLT: f64 = 1.5;
const REVEAL_R: f64 = 5.25;
const REVEAL_V: f64 = 3.5;
const COFFER_R: f64 = 5.75;

const STONE: Block = SMOOTH_SANDSTONE;
const COURSE: Block = CUT_SANDSTONE;
const CARVED: Block = CHISELED_SANDSTONE;
const MARBLE: Block = SMOOTH_QUARTZ;
const STONE_FILL: Block = STONE;

/// A cell centre in the arch's frame.
#[derive(Clone, Copy)]
struct P {
    u: f64,
    v: f64,
}

impl P {
    fn within(self, half: (f64, f64)) -> bool {
        self.u.abs() < half.0 && self.v.abs() < half.1
    }
    /// On the outer cell layer of the fronts (the long sides).
    fn front_face(self, half: (f64, f64)) -> bool {
        self.within(half) && self.v.abs() >= half.1 - 1.0
    }
    /// On the outer cell layer of the short sides.
    fn side_face(self, half: (f64, f64)) -> bool {
        self.within(half) && self.u.abs() >= half.0 - 1.0
    }
}

pub fn build() -> PalettizedSchematic {
    let mut g = Grid::default();
    for x in 0..SIZE_X {
        for z in 0..SIZE_Z {
            let p = P {
                u: x as f64 + 0.5 - CENTRE.0,
                v: z as f64 + 0.5 - CENTRE.1,
            };
            for y in 0..HEIGHT {
                if let Some(part) = cell(p, y) {
                    g.set(x, y + DEPTH, z, part);
                }
            }
            if p.u.abs() < PAVE_HALF.0 && p.v.abs() < PAVE_HALF.1 {
                for y in 0..DEPTH {
                    g.set(
                        x,
                        y,
                        z,
                        b(if y == DEPTH - 1 {
                            SMOOTH_STONE
                        } else {
                            STONE_FILL
                        }),
                    );
                }
            }
        }
    }
    for sign in [-1, 1] {
        for u in BOLLARD_U {
            let (x, z) = (
                CENTRE.0 as i32 + u,
                (CENTRE.1 + f64::from(sign * BOLLARD_V)) as i32,
            );
            g.set(x, DEPTH, z, Part::Joined(ANDESITE_WALL));
        }
    }
    let (turned, _) = turn(&g, TURN_DEG, CENTRE);
    finish(&turned)
}

/// The block at one cell of the arch (layer `y`), or nothing.
fn cell(p: P, y: i32) -> Option<Part> {
    match y {
        // The passage stays open at ground level: a service way runs through it in OSM.
        0..=PLINTH_TOP => {
            let half = if y == 0 {
                PLINTH
            } else {
                (PLINTH.0 - 0.5, PLINTH.1)
            };
            (p.within(half) && !in_opening(p, y)).then(|| b(COURSE))
        }
        _ if y < FRIEZE.0 => body(p, y),
        _ if y <= FRIEZE.1 => frieze(p, y),
        CORNICE_Y => p.within(CORNICE).then(|| b(COURSE)),
        _ if y <= ATTIC_Y.1 => attic(p, y),
        CAP_Y => p.within(ATTIC).then(|| b(COURSE)).or_else(|| {
            p.within(CAP)
                .then_some(Part::Slab(CUT_SANDSTONE_SLAB, true))
        }),
        CREST_Y => crest(p),
        _ => None,
    }
}

/// Whether the cell lies in the passage (with the wider reveal at both mouths).
fn in_opening(p: P, y: i32) -> bool {
    if y < 0 || p.v.abs() >= PLINTH.1 + 1.0 {
        return false;
    }
    let yc = y as f64 + 0.5;
    let r = if p.v.abs() >= REVEAL_V {
        REVEAL_R
    } else {
        OPEN_R
    };
    p.u.abs() < r && (yc <= SPRING_Y || p.u.hypot(yc - SPRING_Y) < r)
}

/// Coffers cut one cell into the barrel vault, in a chequer of bays and ribs.
fn in_coffer(p: P, y: i32) -> bool {
    let yc = y as f64 + 0.5;
    if p.v.abs() >= REVEAL_V - 0.5 || yc <= SPRING_Y {
        return false;
    }
    let d = p.u.hypot(yc - SPRING_Y);
    let ang = (yc - SPRING_Y).atan2(p.u);
    let seg = (ang / (std::f64::consts::PI / 9.0)).floor() as i32;
    let bay = ((p.v + 10.0).floor() as i32) % 2 == 0;
    (OPEN_R..COFFER_R).contains(&d) && bay && seg % 2 == 1
}

/// Main body from the plinth to the frieze.
fn body(p: P, y: i32) -> Option<Part> {
    if !p.within(BODY) || in_opening(p, y) || in_coffer(p, y) {
        return None;
    }
    let yc = y as f64 + 0.5;
    if p.front_face(BODY) {
        // Archivolt round the opening, with a keystone at the crown.
        let d = p.u.hypot(yc - SPRING_Y);
        if yc > SPRING_Y && d < REVEAL_R + ARCHIVOLT {
            return Some(b(if p.u.abs() < 1.0 && d > REVEAL_R {
                CARVED
            } else {
                COURSE
            }));
        }
        if yc <= SPRING_Y && p.u.abs() < REVEAL_R + ARCHIVOLT {
            return Some(b(if y == SPRING_Y as i32 - 1 {
                CARVED
            } else {
                COURSE
            }));
        }
        // Impost course at the springing across the piers.
        if y == SPRING_Y as i32 - 1 {
            return Some(b(COURSE));
        }
        let au = p.u.abs();
        // Round medallion on each pier just above the springing (3 x 3 with the corners cut).
        let (mu, my) = (au - 9.0, yc - 12.5);
        if mu.abs() < 1.5 && my.abs() < 1.5 && !(mu.abs() > 0.5 && my.abs() > 0.5) {
            return Some(b(MARBLE));
        }
        // Tall relief panel on each pier with carved figures.
        if (7.5..10.5).contains(&au) && (3..=8).contains(&y) {
            let col = (au - 8.0).round() as i32;
            return Some(b(if col == 1 && y != 3 { CARVED } else { MARBLE }));
        }
        // Winged victories in the spandrels.
        if (5.0..7.75).contains(&au) && (14..=16).contains(&y) && d >= REVEAL_R + ARCHIVOLT {
            return Some(b(CARVED));
        }
        // Rusticated base courses on the piers.
        if y <= 3 && y % 2 == 0 {
            return Some(b(COURSE));
        }
    }
    if p.side_face(BODY) {
        let av = p.v.abs();
        // Small door into the stair, 3 m wide and 3 m tall.
        if av < 1.5 && (2..=4).contains(&y) {
            return Some(b(DARK_OAK_PLANKS));
        }
        // Proclamation panel of white marble, 7 m wide, with lines of lettering.
        if av < 3.5 && (7..=15).contains(&y) {
            return Some(b(if y % 2 == 0 && av < 3.0 && (8..=14).contains(&y) {
                COURSE
            } else {
                MARBLE
            }));
        }
        // Small crowned relief above the door.
        if av < 1.5 && y == 5 {
            return Some(b(CARVED));
        }
        if y <= 3 && y % 2 == 0 {
            return Some(b(COURSE));
        }
    }
    Some(b(STONE))
}

/// Frieze of relief panels under the cornice.
fn frieze(p: P, y: i32) -> Option<Part> {
    if !p.within(BODY) {
        return None;
    }
    if p.front_face(BODY) || p.side_face(BODY) {
        let along = if p.front_face(BODY) { p.u } else { p.v };
        let k = (along + 20.0).floor() as i32;
        return Some(b(if y == FRIEZE.0 && k % 4 != 0 {
            CARVED
        } else {
            COURSE
        }));
    }
    Some(b(STONE))
}

/// Attic: plain walls with a marble inscription band on both fronts.
fn attic(p: P, y: i32) -> Option<Part> {
    if !p.within(ATTIC) {
        // Drip on the cornice overhang.
        return (y == ATTIC_Y.0 && p.within(CAP)).then_some(Part::Slab(CUT_SANDSTONE_SLAB, false));
    }
    if p.front_face(ATTIC) && p.u.abs() < 9.0 && (22..=23).contains(&y) {
        return Some(b(MARBLE));
    }
    Some(b(STONE))
}

/// Low stepped crest round the roof terrace: a parapet with raised blocks over the piers and corners.
fn crest(p: P) -> Option<Part> {
    if !p.within(ATTIC) || p.within((ATTIC.0 - 1.0, ATTIC.1 - 1.0)) {
        return None;
    }
    let au = p.u.abs();
    let raised = au >= ATTIC.0 - 2.0 || (6.0..9.0).contains(&au);
    Some(if raised {
        b(COURSE)
    } else {
        Part::Slab(CUT_SANDSTONE_SLAB, false)
    })
}
