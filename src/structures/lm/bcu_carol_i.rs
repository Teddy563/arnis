//! Biblioteca Centrala Universitara "Carol I" (Fundatia Universitara Carol I) on Calea Victoriei, Bucharest (Q622015),
//! at one block per metre, x east, y up, z south.
//!
//! French eclectic palace by Paul Gottereau (built 1891-95, extended 1911-14; Wikipedia / Wikidata Q622015, the footprint is
//! the OSM relation 19896250). The model is the whole mapped building: the OSM outline (84.8 x 77.8 m, long axis 64.3 degrees
//! east toward south, parallel to Calea Victoriei) is rasterised in a square frame (u along the street front, v toward the
//! street), given its floors, walls, mansard roofs and facade bays, and then turned onto the real bearing with `kit::turn`.
//! Round parts (domes, drum, finials) are added after the turn, directly in the world grid, so they stay round.
//!
//! Parts: ground slab and floors across the whole footprint; three-storey palace with a rusticated base, two string courses,
//! recessed three-cell window bays between plain piers and a cornice; two round corner towers (r 6 m, from the OSM arcs)
//! with domes; the central entrance pavilion with a ground portal, a tall arched loggia of paired columns and a drum and
//! dome over the centre; mansard roofs (dark slate) on the front and side ranges, a lower plain block with a glazed
//! reading-hall skylight under a light zinc roof to the rear and east; a drive-through passage where the OSM service way
//! enters the building. The equestrian statue of Carol I stands outside and is not modelled.
//!
//! Heights are estimates (no published figure): cornice 19 m on the palace ranges (3 floors), 15 m on the rear blocks,
//! mansard to 23 m, pavilion drum and dome to 32 m, spire to 37 m.

use std::collections::BTreeMap;

use super::kit::*;

/// Bearing of the street front (east toward south), from the long edges of the OSM outline (63.7-65.0 degrees).
const TURN_DEG: f64 = 64.3;

/// Point on the ground the model anchor is pinned to (the site point, which is the frame's (0, 0) in OSM metres).
pub const LAT: f64 = 44.439810;
pub const LON: f64 = 26.097600;
/// OSM elements the model replaces besides those tagged `wikidata=Q622015` (the relation carries the tag).
pub const OSM_IDS: &[(&str, u64)] = &[];
/// Model XZ that lands on (`LAT`, `LON`).
pub const ANCHOR_X: f64 = 43.0;
pub const ANCHOR_Z: f64 = 44.0;
/// Model layer at ground level (layer 0 is the foundation course, dug in) and the shift against the sampled ground.
pub const GROUND_Y: i32 = 1;
pub const GROUND_OFFSET: i32 = 0;
/// Blocks marking the interior that is dug out; empty digs out every column the model covers.
pub const INTERIOR_MARKER: &[Block] = &[];
pub const GROUND_OVERLAP: i32 = 0;
/// Half extents (m) of the box around the anchor whose OSM buildings the model hides.
pub const SUPPRESS_HALF_X: f64 = 40.0;
pub const SUPPRESS_HALF_Z: f64 = 45.0;
/// Farthest the model reaches from the anchor (m), and its height above `GROUND_Y` (top layer + 1 - GROUND_Y).
pub const REACH_M: i32 = 60;
pub const HEIGHT: i32 = 37;

/// Frame margin so no cell is negative before the turn.
const MARGIN: f64 = 1.0;

/// Cornice layer (first roof layer) of the three-storey palace ranges and of the lower rear blocks.
const CT_PALACE: i32 = 19;
const CT_REAR: i32 = 15;
/// Roof rise above the cornice by distance in from the wall: wall, wall, then the steep mansard, then the deck.
const MANSARD: [i32; 6] = [0, 0, 1, 2, 3, 4];
/// Rear blocks: lower mansard, the glazed hall roof starts at ring `HALL_RING`.
const MANSARD_REAR: [i32; 6] = [0, 0, 1, 2, 3, 3];
const HALL_RING: i32 = 4;
/// Floors (layers) of the palace storeys; the ground slab is layer 1.
const FLOORS: [i32; 3] = [1, 7, 14];
/// Entrance pavilion: centre cell, side cells, rear edge of its roof and attic cornice layer.
const PAV_CU: i32 = 28;
const PAV_U: (i32, i32) = (21, 35);
const PAV_V: (i32, i32) = (64, 76);
const CT_PAVILION: i32 = 23;
/// Pavilion drum and dome (frame corner coordinates of the centre, radius, drum height, dome rise).
const PAV_DOME: (f64, f64) = (28.5, 70.5);
const PAV_DOME_R: f64 = 5.0;
const PAV_DRUM: i32 = 3;
const PAV_DOME_RISE: f64 = 5.0;
/// Round corner towers: centre (u, v) and radius from the OSM arcs, dome rise.
const TOWERS: [(f64, f64); 2] = [(7.06, 72.57), (48.89, 72.78)];
const TOWER_R: f64 = 6.0;
const DOME_RISE: f64 = 7.0;
/// The OSM service way (way 232364459) that runs into the building, in OSM metres east / south, and its half width.
const SERVICE: [(f64, f64); 4] = [(17.2, 9.0), (16.8, 13.3), (13.3, 39.0), (10.8, 56.3)];
const SERVICE_HALF: f64 = 2.3;
/// Top layer of the passage under the way (the floor of the first storey bridges it).
const PASSAGE_TOP: i32 = 6;

// Palette: cream stone facade, white pilasters and trim, dark slate mansards, light zinc over the rear blocks.
const WALL: Block = SMOOTH_SANDSTONE;
const PIER: Block = SMOOTH_QUARTZ;
const BASE: Block = SANDSTONE;
const TRIM: Block = QUARTZ_BRICKS;
const ROOF: Block = DEEPSLATE_TILES;
const ZINC: Block = SMOOTH_STONE;
const GLASS_DARK: Block = TINTED_GLASS;

/// The mapped outline in the square frame, as a raster: footprint cells and each cell's distance in from the edge.
struct Plan {
    w: i32,
    h: i32,
    mask: Vec<bool>,
    dist: Vec<i32>,
    road: Vec<bool>,
    origin: (f64, f64),
}

fn rotate(p: (f64, f64)) -> (f64, f64) {
    let (s, c) = TURN_DEG.to_radians().sin_cos();
    (p.0 * c + p.1 * s, -p.0 * s + p.1 * c)
}

/// The inverse of `rotate`: a frame point back to OSM metres.
fn unrotate(p: (f64, f64)) -> (f64, f64) {
    let (s, c) = TURN_DEG.to_radians().sin_cos();
    (p.0 * c - p.1 * s, p.0 * s + p.1 * c)
}

fn inside(ring: &[(f64, f64)], x: f64, y: f64) -> bool {
    let mut odd = false;
    for i in 0..ring.len() {
        let ((x1, y1), (x2, y2)) = (ring[i], ring[(i + 1) % ring.len()]);
        if (y1 > y) != (y2 > y) && x < (x2 - x1) * (y - y1) / (y2 - y1) + x1 {
            odd = !odd;
        }
    }
    odd
}

/// Distance from a point to a segment.
fn seg_dist(p: (f64, f64), a: (f64, f64), b: (f64, f64)) -> f64 {
    let (dx, dy) = (b.0 - a.0, b.1 - a.1);
    let t = (((p.0 - a.0) * dx + (p.1 - a.1) * dy) / (dx * dx + dy * dy)).clamp(0.0, 1.0);
    (p.0 - a.0 - t * dx).hypot(p.1 - a.1 - t * dy)
}

impl Plan {
    fn new() -> Plan {
        let outer: Vec<(f64, f64)> = OUTER.iter().map(|&p| rotate(p)).collect();
        let hole: Vec<(f64, f64)> = HOLE.iter().map(|&p| rotate(p)).collect();
        let (u0, v0) = outer
            .iter()
            .fold((f64::MAX, f64::MAX), |a, p| (a.0.min(p.0), a.1.min(p.1)));
        let origin = (u0 - MARGIN, v0 - MARGIN);
        let umax = outer.iter().fold(f64::MIN, |a, p| a.max(p.0));
        let vmax = outer.iter().fold(f64::MIN, |a, p| a.max(p.1));
        let (w, h) = (
            (umax - origin.0).ceil() as i32 + 2,
            (vmax - origin.1).ceil() as i32 + 2,
        );
        let mut mask = vec![false; (w * h) as usize];
        let mut road = vec![false; (w * h) as usize];
        for v in 0..h {
            for u in 0..w {
                let (x, y) = (f64::from(u) + 0.5 + origin.0, f64::from(v) + 0.5 + origin.1);
                mask[(v * w + u) as usize] = inside(&outer, x, y) && !inside(&hole, x, y);
                let osm = unrotate((x, y));
                road[(v * w + u) as usize] = SERVICE
                    .windows(2)
                    .any(|s| seg_dist(osm, s[0], s[1]) <= SERVICE_HALF);
            }
        }
        let mut plan = Plan {
            w,
            h,
            mask,
            dist: vec![0; (w * h) as usize],
            road,
            origin,
        };
        for v in 0..h {
            for u in 0..w {
                if plan.at(u, v) {
                    let d = (1..=8)
                        .find(|&r| (-r..=r).any(|dv| (-r..=r).any(|du| !plan.at(u + du, v + dv))))
                        .unwrap_or(9);
                    plan.dist[(v * w + u) as usize] = d - 1;
                }
            }
        }
        plan
    }

    fn at(&self, u: i32, v: i32) -> bool {
        u >= 0 && v >= 0 && u < self.w && v < self.h && self.mask[(v * self.w + u) as usize]
    }

    /// 0 on the wall's outer ring, 1 on the second ring, and so on (8 and more are deep inside).
    fn d(&self, u: i32, v: i32) -> i32 {
        self.dist[(v * self.w + u) as usize]
    }

    /// Whether the cell lies on the service way that runs through the building.
    fn passage(&self, u: i32, v: i32) -> bool {
        self.road[(v * self.w + u) as usize]
    }

    /// Where the site point (OSM (0, 0)) lies in the frame, in cell-corner coordinates.
    fn pivot(&self) -> (f64, f64) {
        (-self.origin.0, -self.origin.1)
    }

    /// Whether the cell is inside one of the round corner towers.
    fn tower(&self, u: i32, v: i32) -> Option<f64> {
        TOWERS
            .iter()
            .map(|&(cu, cv)| (f64::from(u) + 0.5 - cu).hypot(f64::from(v) + 0.5 - cv))
            .find(|&r| r <= TOWER_R + 0.6)
    }

    /// Cornice layer for the cell: the palace ranges (front and north-west side) are higher than the rear blocks.
    fn cornice(&self, u: i32, v: i32) -> i32 {
        if v >= 56 || u <= 17 {
            CT_PALACE
        } else {
            CT_REAR
        }
    }

    /// Whether the cell is under the glazed reading-hall roof of the rear blocks.
    fn hall(&self, u: i32, v: i32) -> bool {
        self.cornice(u, v) == CT_REAR && self.d(u, v) >= HALL_RING && !self.passage(u, v)
    }
}

/// Which way a wall cell faces (+v is toward the street) and whether it sits on a plain wall face: one open side only,
/// neighbours along the wall present, and not on a round tower (small jogs of the rasterised outline are tolerated).
fn exposure(plan: &Plan, u: i32, v: i32) -> Option<(Dir, bool)> {
    let open: Vec<(Dir, (i32, i32))> = [
        (Dir::S, (0, 1)),
        (Dir::N, (0, -1)),
        (Dir::E, (1, 0)),
        (Dir::W, (-1, 0)),
    ]
    .into_iter()
    .filter(|&(_, (du, dv))| !plan.at(u + du, v + dv))
    .collect();
    let &(dir, (du, dv)) = open.first()?;
    let (ax, az) = if du == 0 { (1, 0) } else { (0, 1) };
    let plain = open.len() == 1
        && plan.tower(u, v).is_none()
        && (-2..=2).all(|k| plan.at(u + ax * k, v + az * k))
        && (-1..=1).all(|k| !plan.at(u + ax * k + du, v + az * k + dv));
    Some((dir, plain))
}

/// Window rows of the storeys: (lowest, highest) layer of the opening, by the palace's three floors.
fn window_rows(y: i32, ct: i32) -> Option<(i32, i32)> {
    match y {
        3..=5 => Some((3, 5)),
        9..=13 => Some((9, 12)),
        15..=18 if ct >= CT_PALACE => Some((16, 17)),
        _ => None,
    }
}

/// Whether the outer-ring cell is an opening: only on straight runs, bays of five cells with three open and a two-cell pier.
fn is_window(plan: &Plan, u: i32, v: i32, y: i32, ct: i32) -> bool {
    let Some((dir, true)) = exposure(plan, u, v) else {
        return false;
    };
    let pos = if matches!(dir, Dir::N | Dir::S) { u } else { v };
    let open = (1..=3).contains(&pos.rem_euclid(5));
    window_rows(y, ct).is_some_and(|(lo, hi)| y >= lo && y <= hi) && open
}

/// A wall cell of the outer ring (`ring` 0) or the second ring (1) at layer `y`, or `None` for an opening.
fn wall_part(plan: &Plan, u: i32, v: i32, y: i32, ct: i32) -> Option<Part> {
    let ring = plan.d(u, v);
    if ring == 1 {
        return Some(b(if y == 1 { STONE_BRICKS } else { WALL }));
    }
    // windows are flush dark glass in the skin, so the turn leaves clean bays instead of stepped reveals
    if is_window(plan, u, v, y, ct) {
        return Some(b(GLASS_DARK));
    }
    Some(match y {
        1 => b(STONE_BRICKS),
        2..=6 => b(BASE),
        7 => b(TRIM),
        14 => b(TRIM),
        _ if y == ct - 1 => b(PIER),
        _ => {
            let lintel = window_rows(y - 1, ct).is_some_and(|(_, hi)| y == hi + 1);
            let sill = window_rows(y + 1, ct).is_some_and(|(lo, _)| y + 1 == lo);
            if lintel || sill {
                b(TRIM)
            } else {
                let Some((dir, true)) = exposure(plan, u, v) else {
                    return Some(b(WALL));
                };
                let pos = if matches!(dir, Dir::N | Dir::S) { u } else { v };
                b(if matches!(pos.rem_euclid(5), 0 | 4) {
                    PIER
                } else {
                    WALL
                })
            }
        }
    })
}

/// One roof surface cell: its top layer and what covers it.
#[derive(Clone, Copy, PartialEq)]
enum Cover {
    Slate,
    Zinc,
    Glass,
}

#[derive(Clone, Copy)]
struct Roof {
    top: i32,
    cover: Cover,
}

fn roof_tops(plan: &Plan) -> BTreeMap<(i32, i32), Roof> {
    let mut tops = BTreeMap::new();
    for v in 0..plan.h {
        for u in 0..plan.w {
            if !plan.at(u, v) {
                continue;
            }
            let (d, ct) = (plan.d(u, v), plan.cornice(u, v));
            let rear = ct == CT_REAR;
            let rise = if rear { MANSARD_REAR } else { MANSARD }[d.min(5) as usize];
            // glazed bays between zinc ribs every eight cells
            let glass = plan.hall(u, v) && u % 8 != 0 && v % 8 != 0;
            let cover = if glass {
                Cover::Glass
            } else if rear {
                Cover::Zinc
            } else {
                Cover::Slate
            };
            tops.insert(
                (u, v),
                Roof {
                    top: ct + rise,
                    cover,
                },
            );
        }
    }
    // round towers: a flat cap under the dome
    for v in 0..plan.h {
        for u in 0..plan.w {
            if plan.tower(u, v).is_some() && plan.at(u, v) && v >= 62 {
                tops.insert(
                    (u, v),
                    Roof {
                        top: CT_PALACE,
                        cover: Cover::Slate,
                    },
                );
            }
        }
    }
    // entrance pavilion: a flat roof on the attic, under the drum
    for v in PAV_V.0..=PAV_V.1 {
        for u in PAV_U.0..=PAV_U.1 {
            tops.insert(
                (u, v),
                Roof {
                    top: CT_PAVILION,
                    cover: Cover::Slate,
                },
            );
        }
    }
    tops
}

/// Lays the roof shell: every column runs from the top of its lower neighbour up to its own top (full blocks only).
fn lay_roof(g: &mut Grid, tops: &BTreeMap<(i32, i32), Roof>) {
    const AROUND: [(i32, i32); 4] = [(0, -1), (1, 0), (0, 1), (-1, 0)];
    for (&(u, v), r) in tops {
        let from = AROUND
            .iter()
            .filter_map(|&(du, dv)| tops.get(&(u + du, v + dv)).map(|n| n.top))
            .fold(r.top, i32::min);
        let body = if r.cover == Cover::Slate { ROOF } else { ZINC };
        for y in from..r.top {
            g.set(u, y, v, b(body));
        }
        g.set(
            u,
            r.top,
            v,
            b(match r.cover {
                Cover::Slate => ROOF,
                Cover::Zinc => ZINC,
                Cover::Glass => GLASS,
            }),
        );
    }
}

/// The ground slab and the upper floors across the whole footprint, with the passage under the service way left open and
/// the reading halls open up to their skylight.
fn floors(g: &mut Grid, plan: &Plan) {
    for v in 0..plan.h {
        for u in 0..plan.w {
            if !plan.at(u, v) {
                continue;
            }
            let ct = plan.cornice(u, v);
            if !plan.passage(u, v) {
                g.set(u, 0, v, b(STONE_BRICKS));
            }
            for &y in &FLOORS {
                let open = plan.passage(u, v) && y <= PASSAGE_TOP;
                let hall = plan.hall(u, v) && y > 1;
                if y < ct && !open && !hall {
                    g.set(u, y, v, b(if y == 1 { STONE_BRICKS } else { SMOOTH_STONE }));
                }
            }
        }
    }
}

/// The walls of the footprint: the two outer rings from the plinth to the cornice, a gap where the service way passes.
fn walls(g: &mut Grid, plan: &Plan) {
    for v in 0..plan.h {
        for u in 0..plan.w {
            if !plan.at(u, v) || plan.d(u, v) > 1 {
                continue;
            }
            let ct = plan.cornice(u, v);
            for y in 1..ct {
                if plan.passage(u, v) && y <= PASSAGE_TOP {
                    continue;
                }
                if let Some(p) = wall_part(plan, u, v, y, ct) {
                    g.set(u, y, v, p);
                }
            }
            if plan.d(u, v) == 0 {
                g.set(u, ct, v, Part::Slab(SMOOTH_QUARTZ_SLAB, false));
            }
        }
    }
}

/// The entrance pavilion: attic walls on its cornice, the ground portal and the tall arched loggia of paired columns.
fn pavilion(g: &mut Grid) {
    let (u0, u1) = PAV_U;
    let (v0, v1) = PAV_V;
    // attic: two rings of wall from the entablature up to the attic cornice, windows on the four sides
    for v in v0..=v1 {
        for u in u0..=u1 {
            let ring = (u - u0).min(u1 - u).min(v - v0).min(v1 - v);
            if ring > 1 {
                continue;
            }
            for y in CT_PAVILION - 4..CT_PAVILION {
                let pos = if v == v0 || v == v1 { u } else { v };
                let corner = (u == u0 || u == u1) && (v == v0 || v == v1);
                let open =
                    (20..=21).contains(&y) && (1..=3).contains(&pos.rem_euclid(5)) && !corner;
                let part = if ring == 1 {
                    if open {
                        b(GLASS_DARK)
                    } else {
                        b(WALL)
                    }
                } else if open {
                    continue;
                } else if y == 19 {
                    b(TRIM)
                } else if y == 22 {
                    b(PIER)
                } else {
                    b(if matches!(pos.rem_euclid(5), 0 | 4) {
                        PIER
                    } else {
                        WALL
                    })
                };
                g.set(u, y, v, part);
            }
            if ring == 0 {
                g.set(u, CT_PAVILION, v, Part::Slab(SMOOTH_QUARTZ_SLAB, false));
            }
        }
    }
    portal(g);
    loggia(g);
}

/// The ground-floor entrance: a stepped arch five wide with dark doors, a glazed transom and trimmed jambs.
fn portal(g: &mut Grid) {
    let front = PAV_V.1;
    for v in (front - 2)..=front {
        for y in 2..=6 {
            for o in -2..=2i32 {
                if y < 6 || o.abs() <= 1 {
                    g.clear(PAV_CU + o, y, v);
                }
            }
        }
    }
    for o in [-3, 3] {
        for y in 2..=6 {
            g.set(PAV_CU + o, y, front, b(TRIM));
        }
    }
    for o in [-2, 2] {
        g.set(PAV_CU + o, 6, front, b(TRIM));
    }
    // doors and transom one block behind the opening
    let door = front - 1;
    for o in -2..=2 {
        g.set(PAV_CU + o, 2, door, b(DARK_OAK_PLANKS));
        g.set(PAV_CU + o, 3, door, b(DARK_OAK_PLANKS));
        g.set(PAV_CU + o, 4, door, b(GLASS_DARK));
        g.set(PAV_CU + o, 5, door, b(GLASS_DARK));
    }
    for o in -1..=1 {
        g.set(PAV_CU + o, 6, door, b(GLASS_DARK));
    }
}

/// The loggia over the portal: floor, back wall with tall windows, paired columns on the front line, a stepped arch over
/// the middle opening, the entablature and a balustrade.
fn loggia(g: &mut Grid) {
    let front = PAV_V.1;
    let (back, y_floor, y_top) = (front - 4, 7, 17);
    // carve the room, then close its sides, back and ceiling
    for v in back..=front {
        for u in PAV_CU - 4..=PAV_CU + 4 {
            for y in y_floor + 1..=y_top {
                g.clear(u, y, v);
            }
        }
    }
    for v in back..=front {
        for o in -5..=5 {
            g.set(PAV_CU + o, y_floor, v, b(PIER));
            g.set(PAV_CU + o, y_top + 1, v, b(TRIM));
        }
    }
    for y in y_floor + 1..=y_top {
        for v in back..front {
            g.set(PAV_CU - 5, y, v, b(WALL));
            g.set(PAV_CU + 5, y, v, b(WALL));
        }
        for o in -4..=4i32 {
            let window = (o.abs() <= 1 && (y_floor + 2..=14).contains(&y))
                || (o == 0 && y == 15)
                || (o.abs() == 3 && (y_floor + 3..=13).contains(&y));
            g.set(
                PAV_CU + o,
                y,
                back,
                if window { b(GLASS_DARK) } else { b(WALL) },
            );
        }
    }
    // front line: paired columns, slots between the pair, arch spandrels
    for y in y_floor + 1..=y_top {
        for o in [-5, -3, 3, 5] {
            let part = match y {
                8 => b(SMOOTH_QUARTZ),
                17 => b(CHISELED_QUARTZ_BLOCK),
                _ => b(QUARTZ_PILLAR),
            };
            g.set(PAV_CU + o, y, front, part);
            g.set(PAV_CU + o, y, front - 1, part);
        }
        for o in [-4, 4] {
            if y >= 15 {
                g.set(PAV_CU + o, y, front, b(PIER));
            }
        }
        // stepped arch: five wide to layer 14, three wide at 15, one wide at 16, closed at 17
        for o in -2..=2i32 {
            let closed = match y {
                ..=14 => false,
                15 => o.abs() == 2,
                16 => o != 0,
                _ => true,
            };
            if closed {
                g.set(PAV_CU + o, y, front, b(PIER));
            }
        }
    }
    // entablature across the whole pavilion front, and a balustrade in the middle opening
    for u in PAV_U.0..=PAV_U.1 {
        g.set(u, y_top + 1, front, b(TRIM));
        g.set(u, y_top + 2, front, Part::Slab(SMOOTH_QUARTZ_SLAB, false));
    }
    for o in -2..=2 {
        g.set(PAV_CU + o, y_floor + 1, front, Part::Joined(SANDSTONE_WALL));
    }
}

/// Where a frame point (cell-corner coordinates) lands in the turned grid.
fn to_world(p: (f64, f64), pivot: (f64, f64), anchor: (f64, f64)) -> (f64, f64) {
    let (s, c) = TURN_DEG.to_radians().sin_cos();
    let (a, d) = (p.0 - pivot.0, p.1 - pivot.1);
    (anchor.0 + c * a - s * d, anchor.1 + s * a + c * d)
}

/// A dome of full blocks and half slabs on the turned grid: base layer, radius and rise, solid columns under a clean
/// profile of revolution.
fn dome(g: &mut Grid, centre: (f64, f64), base: i32, r: f64, rise: f64, block: Block, slab: Block) {
    let (x0, z0) = (centre.0.floor() as i32, centre.1.floor() as i32);
    let reach = r.ceil() as i32 + 1;
    for z in z0 - reach..=z0 + reach {
        for x in x0 - reach..=x0 + reach {
            let d = (f64::from(x) + 0.5 - centre.0).hypot(f64::from(z) + 0.5 - centre.1);
            if d > r {
                continue;
            }
            let h = rise * (1.0 - (d / r).powi(2)).sqrt();
            let n = h.floor() as i32;
            for y in 0..n {
                g.set(x, base + y, z, b(block));
            }
            if h - f64::from(n) >= 0.5 {
                g.set(x, base + n, z, Part::Slab(slab, false));
            }
        }
    }
}

/// The pavilion drum under its dome: a round wall with dark windows at eight points and a pale band on top.
fn drum(g: &mut Grid, centre: (f64, f64), base: i32) {
    let (x0, z0) = (centre.0.floor() as i32, centre.1.floor() as i32);
    let reach = PAV_DOME_R.ceil() as i32 + 1;
    for z in z0 - reach..=z0 + reach {
        for x in x0 - reach..=x0 + reach {
            let (dx, dz) = (f64::from(x) + 0.5 - centre.0, f64::from(z) + 0.5 - centre.1);
            let d = dx.hypot(dz);
            if d > PAV_DOME_R {
                continue;
            }
            // the angle in the frame the building was drawn in, so the windows follow the facade
            let ang = dz.atan2(dx) - TURN_DEG.to_radians();
            let k = ang / std::f64::consts::FRAC_PI_4;
            let window = d > PAV_DOME_R - 1.2 && (k - k.round()).abs() < 0.17;
            for y in 0..PAV_DRUM {
                let wall = d > PAV_DOME_R - 1.2;
                let part = if y == PAV_DRUM - 1 {
                    b(TRIM)
                } else if window && y > 0 {
                    b(GLASS_DARK)
                } else if wall {
                    b(WALL)
                } else {
                    continue;
                };
                g.set(x, base + y, z, part);
            }
            if d <= PAV_DOME_R - 1.2 {
                g.set(x, base + PAV_DRUM - 1, z, b(TRIM));
            }
        }
    }
}

/// A gilded spire rising from a dome top.
fn spire(g: &mut Grid, centre: (f64, f64), from: i32, n: i32) {
    let (x, z) = (centre.0.floor() as i32, centre.1.floor() as i32);
    for k in 0..n {
        g.set(x, from + k, z, Part::Joined(IRON_BARS));
    }
    g.set(x, from + n, z, b(GOLD_BLOCK));
}

/// Domes, drum and spires of the pavilion and the corner towers, drawn on the turned grid.
fn domes(g: &mut Grid, pivot: (f64, f64), anchor: (f64, f64)) {
    for &t in &TOWERS {
        let c = to_world(t, pivot, anchor);
        let base = CT_PALACE + 1;
        dome(
            g,
            c,
            base,
            TOWER_R - 0.2,
            DOME_RISE,
            ROOF,
            DEEPSLATE_TILE_SLAB,
        );
        spire(g, c, base + DOME_RISE as i32, 3);
    }
    let c = to_world(PAV_DOME, pivot, anchor);
    let drum_base = CT_PAVILION + 1;
    drum(g, c, drum_base);
    let dome_base = drum_base + PAV_DRUM;
    dome(
        g,
        c,
        dome_base,
        PAV_DOME_R,
        PAV_DOME_RISE,
        ROOF,
        DEEPSLATE_TILE_SLAB,
    );
    spire(g, c, dome_base + PAV_DOME_RISE as i32, 5);
}

pub fn build() -> PalettizedSchematic {
    let plan = Plan::new();
    let mut g = Grid::default();
    let tops = roof_tops(&plan);
    lay_roof(&mut g, &tops);
    floors(&mut g, &plan);
    walls(&mut g, &plan);
    pavilion(&mut g);
    let pivot = plan.pivot();
    let (mut g, anchor) = turn(&g, TURN_DEG, pivot);
    debug_assert!(
        ((anchor.0 - ANCHOR_X).abs() + (anchor.1 - ANCHOR_Z).abs()) < 1e-6,
        "anchor moved: {anchor:?}"
    );
    domes(&mut g, pivot, anchor);
    finish(&g)
}

/// The OSM building outline (relation 19896250, outer ring) and its inner ring, metres east / south of (`LAT`, `LON`).
const OUTER: [(f64, f64); 80] = [
    (20.3, -42.8),
    (-19.8, -23.1),
    (-20.3, -23.9),
    (-35.1, -17.3),
    (-34.4, -16.2),
    (-36.2, -16.3),
    (-38.1, -15.8),
    (-39.6, -14.8),
    (-40.8, -13.3),
    (-41.5, -11.5),
    (-41.6, -9.8),
    (-41.2, -8.0),
    (-40.3, -6.5),
    (-39.0, -5.4),
    (-37.4, -4.6),
    (-35.6, -4.3),
    (-36.9, -3.2),
    (-32.5, 3.7),
    (-33.2, 4.2),
    (-26.9, 17.7),
    (-26.0, 17.5),
    (-24.4, 24.9),
    (-23.0, 24.8),
    (-23.6, 26.3),
    (-23.7, 28.0),
    (-23.2, 29.8),
    (-22.3, 31.3),
    (-21.0, 32.4),
    (-19.4, 33.2),
    (-17.7, 33.5),
    (-16.8, 33.3),
    (-16.9, 34.3),
    (-1.5, 36.6),
    (-1.3, 36.0),
    (7.7, 37.3),
    (10.7, 19.6),
    (3.8, 19.1),
    (3.5, 22.3),
    (-0.3, 21.9),
    (0.3, 16.7),
    (-0.9, 15.2),
    (-9.6, 14.0),
    (-11.3, 15.2),
    (-12.1, 20.0),
    (-14.9, 19.7),
    (-15.2, 16.6),
    (-15.9, 13.6),
    (-10.1, 10.7),
    (-10.9, 9.3),
    (-3.8, 11.2),
    (-3.5, 12.0),
    (2.3, 9.2),
    (6.8, 17.4),
    (16.8, 13.3),
    (17.6, 13.0),
    (20.7, 19.9),
    (17.5, 40.5),
    (29.0, 41.8),
    (29.7, 40.8),
    (30.3, 42.4),
    (31.2, 42.9),
    (40.1, 41.1),
    (40.6, 40.3),
    (40.1, 38.4),
    (41.5, 39.0),
    (50.6, 32.9),
    (44.5, 25.4),
    (47.7, 22.6),
    (39.9, 13.3),
    (39.6, 13.5),
    (32.7, -1.1),
    (35.2, -2.3),
    (35.4, -2.9),
    (33.9, -5.8),
    (39.7, -9.1),
    (37.1, -13.4),
    (41.3, -15.5),
    (39.0, -20.1),
    (30.4, -37.5),
    (24.7, -34.8),
];

const HOLE: [(f64, f64); 10] = [
    (-9.6, -17.1),
    (-7.4, -12.7),
    (-13.8, -9.6),
    (-15.8, -7.5),
    (-17.0, -4.4),
    (-17.6, -5.6),
    (-22.9, -2.9),
    (-26.0, -6.2),
    (-12.8, -12.3),
    (-14.0, -15.0),
];
