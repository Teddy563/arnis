//! Tower Bridge (London, Q83125) at one block per metre, x east, y up, z south.
//!
//! The combined bascule and suspension bridge over the Thames, opened 1894: two 65 m Gothic towers
//! (steel frames clad in Cornish granite and Portland stone, four corner pinnacles with slate
//! spires and a steep slate ridge roof each) 83 m apart, standing on rounded stone piers; the central
//! bascule span between them with the two high-level walkways (blue and white lattice, 40 to 45 m
//! above the water); and the two side spans, hung from blue lattice chains between the main towers
//! and the stone abutment towers (22 m, hipped slate roofs) at the shores. The roadway passes through
//! the towers and the abutment towers under pointed arches, two footways at its sides.
//!
//! Sources: Wikipedia and Wikidata (Q83125: 244 m long, 65 m high, 61 m bascule span, deck about 8.6 m
//! clear above high water, 42 m walkways), the Tower Bridge Exhibition pages, and the OSM mapping of
//! the bridge (tower bodies 10.3 m x 19.9 m, piers 21 m x 57 m, deck outline 19 m wide, the road ways
//! straight along one axis, bearing 112.84 degrees from east toward south, i.e. the bridge runs
//! from the north-north-east shore to the south-south-west one).
//!
//! The model is built square in the bridge's own frame, `u` along the bridge from the north abutment
//! (x) and `w` across it (z, `ZC + w`), and turned onto its bearing with `kit::turn`. The deck
//! follows the OSM road ways: it starts at ground level where the generated A100 approach ends,
//! climbs to the deck level the generator gives that road on the bridge (road surface 10 m above
//! the water) over the same 36 m as its own ramp and comes down the same way at the south end,
//! so the generator's approach roads meet it without a step. The generated deck, towers, piers and
//! their roofs (OSM building parts) are replaced by the model.

use super::kit::*;

/// Point on the ground the model anchor is pinned to: a spot on the quay off the roads, so the
/// ground level the placement samples is that of the land, not of the river bed.
pub const LAT: f64 = 51.506_519;
pub const LON: f64 = -0.074_436;
/// OSM elements the model replaces besides those tagged `wikidata=Q83125` (the bridge outline): the
/// deck parts, the walkway parts, the tower bodies, turrets, roofs and piers and the abutment gates.
pub const OSM_IDS: &[(&str, u64)] = &[
    // Deck parts (building:part=bridge) and the walkways.
    ("way", 934_056_842),
    ("way", 934_056_843),
    ("way", 934_056_844),
    ("way", 934_056_845),
    ("way", 367_652_753),
    ("way", 367_653_917),
    // North tower: body, piers, turrets, roofs, side stair houses.
    ("way", 367_652_746),
    ("way", 367_652_787),
    ("way", 367_652_759),
    ("way", 367_652_763),
    ("way", 367_652_771),
    ("way", 367_652_775),
    ("way", 934_056_831),
    ("way", 934_056_835),
    ("way", 934_056_836),
    ("way", 934_056_837),
    ("way", 367_657_974),
    ("way", 367_657_978),
    // South tower.
    ("way", 367_652_741),
    ("way", 367_652_791),
    ("way", 367_652_756),
    ("way", 367_652_767),
    ("way", 367_652_779),
    ("way", 367_652_783),
    ("way", 934_056_830),
    ("way", 934_056_832),
    ("way", 934_056_833),
    ("way", 934_056_834),
    ("way", 367_657_976),
    ("way", 367_657_979),
    // North abutment (Northern Gate) and its roof parts.
    ("way", 367_654_296),
    ("way", 934_173_812),
    ("way", 934_173_813),
    ("way", 934_056_839),
    ("way", 934_056_841),
    // South abutment (Southern Gate) and its parts.
    ("way", 934_173_814),
    ("way", 934_173_815),
    ("way", 934_173_816),
    ("way", 934_173_817),
    ("way", 934_056_838),
    ("way", 934_056_840),
];
/// Model XZ that lands on (`LAT`, `LON`).
pub const ANCHOR_X: f64 = 132.0;
pub const ANCHOR_Z: f64 = 33.0;
/// Model layer at ground level (layers below are dug in) and the shift against the sampled ground.
pub const GROUND_Y: i32 = G;
pub const GROUND_OFFSET: i32 = 0;
/// Blocks marking the interior that is dug out; empty digs out every column the model covers.
pub const INTERIOR_MARKER: &[Block] = &[];
pub const GROUND_OVERLAP: i32 = 0;
/// Half extents (m) of the box around the anchor whose OSM buildings the model hides (all the
/// bridge's parts are listed above; the box stays tiny so no neighbour goes).
pub const SUPPRESS_HALF_X: f64 = 2.0;
pub const SUPPRESS_HALF_Z: f64 = 2.0;
/// Farthest the model reaches from the anchor (m), and its height above `GROUND_Y` (top layer + 1 - GROUND_Y).
pub const REACH_M: i32 = 280;
pub const HEIGHT: i32 = 64;

/// Layer of the land surface plus one: layers below are the river bed and the piers' feet.
const G: i32 = 10;
/// Model z of `w = 0`, the road axis.
const ZC: i32 = 32;
/// Bearing of the bridge axis, degrees clockwise from east (toward south), from the OSM road ways.
const BEARING_DEG: f64 = 112.84;
/// Pivot of the turn (u, z) in the square frame; it lands on (`LAT`, `LON`).
const PIVOT: (f64, f64) = (35.5, 16.5);

/// The OSM bridge ways run 320.7 m from the north end to the south end; the ramp profile is laid
/// out over that length (`LEN` is its last cell) and the model covers the deck from `U0` to `U1`.
/// Beyond them the generator's own ramps (the same profile, 36 m up at the north end, 57 m down at
/// the south end) carry the A100 on over the Thames Path and Shad Thames, which pass under them.
const LEN: i32 = 320;
const U0: i32 = 12;
const U1: i32 = 308;
/// North ramp: ground level at u = 0 up to the deck at u = 36 (the generator's own ramp length).
const N_RAMP: i32 = 36;
/// South ramp: the deck comes down from u = 266 to ground level at the end.
const S_RAMP: i32 = 266;
/// Deck road surface layer above `G` on the level stretch (10 m above the water).
const DECK_REL: i32 = 8;
/// Embankment (solid, on land) up to this cell at the north end and from this cell at the south end.
const N_SOLID: i32 = 38;
const S_SOLID: i32 = 296;
/// Maps a north feature to the south one: u' = MIRROR - u.
const MIRROR: i32 = 326;
/// First cell of the north main tower (10 cells along the bridge, 21 across) and of the north
/// abutment tower (9 cells, 23 across).
const TOWER_N: i32 = 117;
const ABUT_N: i32 = 21;
/// Half width of the deck: 21 cells, `k = -10..=10` across the axis.
const HALF: i32 = 10;

/// Layer whose bottom face is `h` metres above the water surface.
fn yh(h: i32) -> i32 {
    G - 1 + h
}

fn put(g: &mut Grid, u: i32, y: i32, k: i32, p: Part) {
    g.set(u, y, ZC + k, p);
}

fn carve_h(g: &mut Grid, u: (i32, i32), h: (i32, i32), k: (i32, i32)) {
    for uu in u.0..=u.1 {
        for y in yh(h.0)..=yh(h.1) {
            for kk in k.0..=k.1 {
                g.clear(uu, y, ZC + kk);
            }
        }
    }
}

/// Stable hash for the subtle tone variation.
fn rnd(a: i32, b: i32, c: i32) -> u32 {
    let mut h = (a as u32).wrapping_mul(0x9E37_79B1)
        ^ (b as u32).wrapping_mul(0x85EB_CA6B)
        ^ (c as u32).wrapping_mul(0xC2B2_AE35);
    h ^= h >> 15;
    h = h.wrapping_mul(0x2C1B_3C6D);
    h ^ (h >> 12)
}

/// Portland stone: pale, with a lighter joint course every fourth layer.
fn portland(h: i32) -> Part {
    if h % 4 == 0 {
        b(POLISHED_DIORITE)
    } else {
        b(SMOOTH_STONE)
    }
}

/// Cornish granite plinth: grey bricks with a darker course every third layer.
fn granite(h: i32) -> Part {
    if h % 3 == 0 {
        b(POLISHED_ANDESITE)
    } else {
        b(STONE_BRICKS)
    }
}

/// Slate roof: cobbled deepslate with a polished course every third layer.
fn slate(h: i32) -> Part {
    if h % 3 == 0 {
        b(POLISHED_DEEPSLATE)
    } else {
        b(COBBLED_DEEPSLATE)
    }
}

/// Asphalt as the generator lays it on the approach roads (grey powder with cyan-grey speckle).
fn asphalt(u: i32, k: i32) -> Part {
    let r = rnd(u, 7, k) % 100;
    if r < 62 {
        b(GRAY_CONCRETE_POWDER)
    } else if r < 94 {
        b(CYAN_TERRACOTTA)
    } else {
        b(GRAY_CONCRETE)
    }
}

/// Road surface layer above `G` at deck cell `u`: ramps up from the ground at the north end, level
/// over the bridge, ramps down to the ground at the south end.
fn road_rel(u: i32) -> i32 {
    if u < N_RAMP {
        -1 + (9 * u + N_RAMP / 2) / N_RAMP
    } else if u > S_RAMP {
        -1 + (9 * (LEN - u) + (LEN - S_RAMP) / 2) / (LEN - S_RAMP)
    } else {
        DECK_REL
    }
}

/// Cells taken by the towers and abutment towers (their own walls stand there, not a parapet).
fn in_tower(u: i32) -> bool {
    (TOWER_N..TOWER_N + 10).contains(&u)
        || (MIRROR - TOWER_N - 9..=MIRROR - TOWER_N).contains(&u)
        || (ABUT_N..ABUT_N + 9).contains(&u)
        || (MIRROR - ABUT_N - 8..=MIRROR - ABUT_N).contains(&u)
}

/// The roadway: asphalt carriageway (k -5..5), kerbs, grey footways, a structure layer of blue
/// cross girders and edge girders under it, and a solid stone embankment at both shores.
fn deck(g: &mut Grid) {
    for u in U0..=U1 {
        let y = G + road_rel(u);
        let solid = u <= N_SOLID || u >= S_SOLID;
        for k in -HALF..=HALF {
            let top = if k.abs() <= 5 {
                if k == 0 && u % 6 < 3 {
                    b(WHITE_CONCRETE)
                } else {
                    asphalt(u, k)
                }
            } else if k.abs() == 6 || rnd(u, 3, k) % 100 < 24 {
                b(SMOOTH_STONE)
            } else {
                b(POLISHED_ANDESITE)
            };
            put(g, u, y, k, top);
            if solid {
                for yy in G - 6..y {
                    let face = if k.abs() >= HALF - 1 {
                        granite(yy)
                    } else {
                        b(STONE)
                    };
                    put(g, u, yy, k, face);
                }
            } else {
                let girder = k.abs() >= HALF - 1 || u % 4 == 0;
                put(
                    g,
                    u,
                    y - 1,
                    k,
                    if girder {
                        b(LAPIS_BLOCK)
                    } else {
                        b(LIGHT_GRAY_CONCRETE)
                    },
                );
            }
        }
        if !in_tower(u) {
            for k in [-HALF, HALF] {
                if solid {
                    put(g, u, y + 1, k, Part::Joined(STONE_BRICK_WALL));
                } else if u % 4 == 0 {
                    put(g, u, y + 1, k, b(WHITE_CONCRETE));
                    put(g, u, y + 2, k, b(WHITE_CONCRETE));
                } else {
                    put(g, u, y + 1, k, Part::Joined(BLUE_STAINED_GLASS_PANE));
                }
            }
        }
    }
    // Lamp posts on both edges, 12 cells apart: iron post, lantern on top.
    for u in (U0 / 12 * 12 + 6..=U1).step_by(12) {
        if in_tower(u) || (u - 37) % 9 == 0 || (MIRROR - u - 37) % 9 == 0 {
            continue;
        }
        let y = G + road_rel(u);
        for k in [-HALF, HALF] {
            for h in 1..=3 {
                put(g, u, y + h, k, Part::Joined(IRON_BARS));
            }
            put(g, u, y + 4, k, b(LANTERN));
        }
    }
    // The bascule seam, where the two leaves meet at mid-span.
    for k in -5..=5 {
        put(g, 163, G + DECK_REL, k, b(POLISHED_BLACKSTONE));
    }
}

/// Rounded stone pier under a tower: a stadium (OSM: 21.4 m x 57 m), cobbles under the water,
/// granite above it, a flat top 8 m above the water with a low wall round it.
fn pier(g: &mut Grid, uc: f64) {
    let (c0, c1, r) = (-17.3, 18.0, 10.7);
    let inside = |u: i32, k: i32| {
        let (x, w) = (f64::from(u) + 0.5 - uc, f64::from(k) + 0.5);
        let dw = if w < c0 {
            c0 - w
        } else if w > c1 {
            w - c1
        } else {
            0.0
        };
        x.hypot(dw) <= r
    };
    let (u0, u1) = ((uc - r).floor() as i32 - 1, (uc + r).ceil() as i32 + 1);
    for u in u0..=u1 {
        for k in -30..=30 {
            if !inside(u, k) {
                continue;
            }
            let edge =
                !inside(u - 1, k) || !inside(u + 1, k) || !inside(u, k - 1) || !inside(u, k + 1);
            for y in G - 8..=yh(7) {
                let p = if y < G - 2 {
                    b(COBBLESTONE)
                } else if edge && y == yh(4) {
                    b(POLISHED_DIORITE)
                } else if y == yh(7) {
                    if edge {
                        b(POLISHED_ANDESITE)
                    } else {
                        b(SMOOTH_STONE)
                    }
                } else {
                    granite(y)
                };
                put(g, u, y, k, p);
            }
            if edge && k.abs() > HALF {
                put(g, u, yh(8), k, Part::Joined(STONE_BRICK_WALL));
            }
        }
    }
}

/// Pointed (equilateral) arch opening of half width 5.5 around the road axis: whether the cell with
/// centre `x` across and `y` above the spring is open.
fn arch_open(x: f64, y: f64) -> bool {
    let w = 5.5;
    x.abs() <= w && (x - w).hypot(y) <= 2.0 * w && (x + w).hypot(y) <= 2.0 * w
}

/// Stair steps round the bare ring of a stepped roof stage: `(ua..=ub, ka..=kb)` is the stage, the
/// stairs go on the ring one cell wider, at layer `h0`, tall side inward.
fn roof_ring(g: &mut Grid, h0: i32, (ua, ub): (i32, i32), (ka, kb): (i32, i32)) {
    for u in ua - 1..=ub + 1 {
        for k in ka - 1..=kb + 1 {
            if (ua..=ub).contains(&u) && (ka..=kb).contains(&k) {
                continue;
            }
            let d = if u < ua {
                Dir::E
            } else if u > ub {
                Dir::W
            } else if k < ka {
                Dir::S
            } else {
                Dir::N
            };
            put(g, u, yh(h0), k, stair(COBBLED_DEEPSLATE_STAIRS, d));
        }
    }
}

/// A slate spire on a 3 x 3 turret centred on (`mu`, `mk`), starting at height `h`: a 5 x 5 stair
/// eave round a 3 x 3 cap, two courses of 3 x 3, a stair step, the shaft and a lightning rod (6 m).
fn spire(g: &mut Grid, mu: i32, mk: i32, h: i32) {
    let toward = |du: i32, dk: i32| {
        if du.abs() >= dk.abs() {
            if du < 0 {
                Dir::E
            } else {
                Dir::W
            }
        } else if dk < 0 {
            Dir::S
        } else {
            Dir::N
        }
    };
    for du in -2i32..=2 {
        for dk in -2i32..=2 {
            let (u, k) = (mu + du, mk + dk);
            if du.abs() == 2 || dk.abs() == 2 {
                put(
                    g,
                    u,
                    yh(h),
                    k,
                    stair(COBBLED_DEEPSLATE_STAIRS, toward(du, dk)),
                );
            } else {
                put(g, u, yh(h), k, slate(h));
                put(g, u, yh(h + 1), k, slate(h + 1));
                put(g, u, yh(h + 2), k, slate(h + 2));
                if (du, dk) != (0, 0) {
                    put(
                        g,
                        u,
                        yh(h + 3),
                        k,
                        stair(COBBLED_DEEPSLATE_STAIRS, toward(du, dk)),
                    );
                }
            }
        }
    }
    put(g, mu, yh(h + 3), mk, slate(h + 3));
    put(g, mu, yh(h + 4), mk, slate(h + 4));
    put(g, mu, yh(h + 5), mk, b(LIGHTNING_ROD));
}

/// A main tower: granite plinth and mass with the road arch and the two footway passages, a hollow
/// Portland stone shell with lancet windows recessed in the walls, the walkway openings at 40 to 44 m,
/// four pinnacle turrets with slate spires and the steep stepped slate roof. `walk_hi` tells which
/// end face the walkways join (the one toward the central span).
fn tower(g: &mut Grid, u0: i32, walk_hi: bool) {
    let u1 = u0 + 9;
    // Mass from the pier top to the ceiling of the arch.
    for u in u0..=u1 {
        for k in -HALF..=HALF {
            for h in 8..24 {
                if h < 10 && g.get(u, yh(h), ZC + k).is_some() {
                    continue;
                }
                let p = if h == 20 {
                    b(POLISHED_DIORITE)
                } else if h == 23 {
                    b(CALCITE)
                } else if h < 20 {
                    granite(h)
                } else {
                    portland(h)
                };
                put(g, u, yh(h), k, p);
            }
        }
    }
    // The road arch and the two footway passages, right through.
    for u in u0..=u1 {
        for k in -5..=5 {
            for h in 10..24 {
                if h < 14 || arch_open(f64::from(k), f64::from(h - 14) + 0.5) {
                    g.clear(u, yh(h), ZC + k);
                }
            }
        }
        for side in [-1, 1] {
            for kk in 7..=9 {
                for h in 10..14 {
                    g.clear(u, yh(h), ZC + side * kk);
                }
            }
        }
    }
    // Hollow shell, two thick, floors at 24, 34 and 40 and a ceiling at 46. Above the string
    // courses (24, 30, 36, 40, 46) the outer course stands only as pilasters (every fourth cell on
    // the long faces, every third on the short ones): the bays between them are recessed one cell.
    let band = |h: i32| matches!(h, 24 | 30 | 36 | 40 | 46);
    let pilaster_k = |k: i32| (k + HALF) % 4 == 0;
    let pilaster_u = |u: i32| (u - u0) % 3 == 0;
    for h in 24..47 {
        let floor = matches!(h, 24 | 34 | 40 | 46);
        for u in u0..=u1 {
            for k in -HALF..=HALF {
                let wall = u < u0 + 2 || u > u1 - 2 || k.abs() > HALF - 2;
                if !(wall || floor) {
                    continue;
                }
                let bay = !band(h)
                    && (((u == u0 || u == u1) && !pilaster_k(k))
                        || (k.abs() == HALF && !pilaster_u(u)));
                if bay {
                    continue;
                }
                let p = if matches!(h, 30 | 36 | 46) {
                    b(POLISHED_DIORITE)
                } else if (u == u0 || u == u1) && k.abs() == HALF {
                    b(STONE_BRICKS)
                } else {
                    portland(h)
                };
                put(g, u, yh(h), k, p);
            }
        }
    }
    // Lancet windows: tinted glass in the back of the bays, three high, in three rows.
    let pane = Part::Joined(GRAY_STAINED_GLASS_PANE);
    let glass = b(TINTED_GLASS);
    for hs in [26..29, 32..35, 38..41] {
        for h in hs {
            for kw in [-8, -4, 0, 4, 8] {
                put(g, u0 + 1, yh(h), kw, glass);
                put(g, u1 - 1, yh(h), kw, glass);
            }
            for uw in [u0 + 1, u0 + 2, u0 + 4, u0 + 5, u0 + 7, u0 + 8] {
                put(g, uw, yh(h), -HALF + 1, glass);
                put(g, uw, yh(h), HALF - 1, glass);
            }
        }
    }
    // Where the walkways join: a 4 wide, 3 high opening through the end wall on each side.
    let wu = if walk_hi { (u1 - 1, u1) } else { (u0, u0 + 1) };
    for k in [(-9, -6), (6, 9)] {
        carve_h(g, wu, (41, 43), k);
    }
    // Pinnacle turrets at the four corners (3 x 3, 36 to 58 m) with a slate spire.
    for cu in [u0, u1 - 2] {
        for ck in [-HALF, HALF - 2] {
            for h in 36..58 {
                for u in cu..cu + 3 {
                    for k in ck..ck + 3 {
                        let corner = (u == u0 || u == u1) && k.abs() == HALF;
                        let p = if h == 47 || h == 57 {
                            b(POLISHED_DIORITE)
                        } else if corner {
                            b(STONE_BRICKS)
                        } else {
                            portland(h)
                        };
                        put(g, u, yh(h), k, p);
                    }
                }
            }
            // Slit windows high on the two outer faces.
            let ou = if cu == u0 { cu } else { cu + 2 };
            let ok = if ck == -HALF { ck } else { ck + 2 };
            for h in 50..53 {
                put(g, ou, yh(h), ck + 1, pane);
                put(g, cu + 1, yh(h), ok, pane);
            }
            spire(g, cu + 1, ck + 1, 58);
        }
    }
    // Crenellated parapet on the end walls between the turrets.
    for k in -HALF + 3..=HALF - 3 {
        if (k + HALF) % 2 == 0 {
            put(g, u0, yh(47), k, b(POLISHED_DIORITE));
            put(g, u1, yh(47), k, b(POLISHED_DIORITE));
        }
    }
    // The steep ridge roof between the turrets: four stepped stages, 8 x 17 narrowing to 2 x 11.
    for (s, (h0, h1)) in [(47, 51), (51, 55), (55, 59), (59, 65)]
        .into_iter()
        .enumerate()
    {
        let s = s as i32;
        let (us, ks) = ((u0 + 1 + s, u1 - 1 - s), (-HALF + 2 + s, HALF - 2 - s));
        for h in h0..h1 {
            for u in us.0..=us.1 {
                for k in ks.0..=ks.1 {
                    put(g, u, yh(h), k, slate(h));
                }
            }
        }
        if s > 0 {
            roof_ring(g, h0, us, ks);
        }
    }
}

/// An abutment tower: granite and Portland stone mass (22 m, 9 cells along the bridge, 23 across)
/// pierced by the roadway arch and two footway passages, with recessed windows and a stepped hipped
/// slate roof (22 to 30 m).
fn abutment(g: &mut Grid, u0: i32) {
    let u1 = u0 + 8;
    let kk: i32 = 11;
    let top = 22;
    for u in u0..=u1 {
        let y_road = G + road_rel(u);
        for k in -kk..=kk {
            for y in G - 6..=yh(top) {
                if k.abs() <= HALF && y <= y_road {
                    continue;
                }
                let h = y - (G - 1);
                let p = if h < 6 {
                    granite(h)
                } else if h == 14 || h == top {
                    b(POLISHED_DIORITE)
                } else {
                    portland(h)
                };
                put(g, u, y, k, p);
            }
        }
        // Passages following the ramp: pointed carriageway arch, rectangular footways.
        for k in -5..=5 {
            for h in 1..=13 {
                if h <= 2 || arch_open(f64::from(k), f64::from(h - 2) + 0.5) {
                    g.clear(u, y_road + h, ZC + k);
                }
            }
        }
        for side in [-1, 1] {
            for k in 7..=9 {
                for h in 1..=4 {
                    g.clear(u, y_road + h, ZC + side * k);
                }
            }
        }
    }
    // Recessed windows high on the walls, clear of the arch.
    let glass = b(TINTED_GLASS);
    for h in 17..21 {
        for kw in [-8, 8] {
            for (uo, ui) in [(u0, u0 + 1), (u1, u1 - 1)] {
                g.clear(uo, yh(h), ZC + kw);
                put(g, ui, yh(h), kw, glass);
            }
        }
        for uw in [u0 + 2, u0 + 6] {
            for (ko, ki) in [(-kk, -kk + 1), (kk, kk - 1)] {
                g.clear(uw, yh(h), ZC + ko);
                put(g, uw, yh(h), ki, glass);
            }
        }
    }
    // Hipped roof, four stepped stages: 7 x 21 narrowing to 1 x 15, ringed by a stair eave.
    for (s, (h0, h1)) in [
        (top + 1, top + 3),
        (top + 3, top + 5),
        (top + 5, top + 7),
        (top + 7, top + 9),
    ]
    .into_iter()
    .enumerate()
    {
        let s = s as i32;
        let (us, ks) = ((u0 + 1 + s, u1 - 1 - s), (-kk + 1 + s, kk - 1 - s));
        for h in h0..h1 {
            for u in us.0..=us.1 {
                for k in ks.0..=ks.1 {
                    put(g, u, yh(h), k, slate(h));
                }
            }
        }
        roof_ring(g, h0, us, ks);
    }
    // Corner turrets, 3 x 3, 18 to 26 m, with small spires.
    for cu in [u0, u1 - 2] {
        for ck in [-kk, kk - 2] {
            for h in 18..26 {
                for u in cu..cu + 3 {
                    for k in ck..ck + 3 {
                        put(
                            g,
                            u,
                            yh(h),
                            k,
                            if h == 25 {
                                b(POLISHED_DIORITE)
                            } else {
                                portland(h)
                            },
                        );
                    }
                }
            }
            spire(g, cu + 1, ck + 1, 26);
        }
    }
    put(g, u0 + 4, yh(top + 9), 0, b(LIGHTNING_ROD));
}

/// The two high-level walkways between the towers: 4 wide, floor at 40 m, roof at 44 to 45 m, blue
/// chords, white posts every four cells, a blue Warren diagonal and clear glazing between them.
fn walkways(g: &mut Grid) {
    let (ua, ub) = (TOWER_N + 10, MIRROR - TOWER_N - 10);
    for side in [-1, 1] {
        let (k_in, k_out): (i32, i32) = (6, 9);
        for u in ua..=ub {
            let panel = (u - ua) / 4;
            let j = (u - ua) % 4;
            for kk in k_in..=k_out {
                let k = side * kk;
                let edge = kk == k_in || kk == k_out;
                put(
                    g,
                    u,
                    yh(40),
                    k,
                    if edge {
                        b(LAPIS_BLOCK)
                    } else {
                        b(LIGHT_GRAY_CONCRETE)
                    },
                );
                put(
                    g,
                    u,
                    yh(44),
                    k,
                    if edge {
                        b(LAPIS_BLOCK)
                    } else {
                        b(WHITE_CONCRETE)
                    },
                );
                if !edge {
                    continue;
                }
                for h in 41..=43 {
                    let diag = h - 40 == if panel % 2 == 0 { j } else { 4 - j };
                    let p = if j == 0 {
                        b(WHITE_CONCRETE)
                    } else if kk == k_out && diag {
                        b(LAPIS_BLOCK)
                    } else {
                        Part::Joined(GLASS_PANE)
                    };
                    put(g, u, yh(h), k, p);
                }
            }
        }
    }
}

/// Height (m above the water) of the top boom of a side-span chain at `u` (cell coordinates of the
/// north span; the south span mirrors it): a parabola from 27 m at the abutment tower to 41 m at the
/// main tower with its low point 19 m above the water 62 m from the shore.
fn chain_top(u: f64) -> f64 {
    19.0 + 0.0073 * (u - 62.1).powi(2)
}

/// The side-span chains (blue lattice: two booms three cells apart, blue panes between them with a
/// white post every fourth cell, on both faces of the deck) and the hanger rods down to the deck.
fn chains(g: &mut Grid) {
    for south in [false, true] {
        let at = |n: i32| if south { MIRROR - n } else { n };
        for n in ABUT_N + 9..TOWER_N {
            let (t0, t1) = (chain_top(f64::from(n)), chain_top(f64::from(n) + 1.0));
            let (lo, hi) = (t0.min(t1).floor() as i32, t0.max(t1).floor() as i32);
            for side in [-HALF, HALF] {
                for y in lo..=hi {
                    for kk in [side, side - side.signum()] {
                        put(g, at(n), yh(y), kk, b(LAPIS_BLOCK));
                        put(g, at(n), yh(y - 2), kk, b(LAPIS_BLOCK));
                    }
                    let web = if n % 4 == 0 {
                        b(WHITE_CONCRETE)
                    } else {
                        Part::Joined(BLUE_STAINED_GLASS_PANE)
                    };
                    put(g, at(n), yh(y - 1), side, web);
                }
            }
        }
        // Hanger rods every 9 cells from under the chain's bottom boom to the deck.
        for i in 0..9 {
            let n = ABUT_N + 16 + 9 * i;
            let u = at(n);
            let (t0, t1) = (chain_top(f64::from(n)), chain_top(f64::from(n) + 1.0));
            let top = t0.min(t1).floor() as i32 - 3;
            for side in [-HALF, HALF] {
                for y in G + road_rel(u) + 1..=yh(top) {
                    put(g, u, y, side, Part::Joined(IRON_BARS));
                }
            }
        }
    }
}

pub fn build() -> PalettizedSchematic {
    let mut g = Grid::default();
    deck(&mut g);
    pier(&mut g, 122.0);
    pier(&mut g, 205.0);
    tower(&mut g, TOWER_N, true);
    tower(&mut g, MIRROR - TOWER_N - 9, false);
    abutment(&mut g, ABUT_N);
    abutment(&mut g, MIRROR - ABUT_N - 8);
    walkways(&mut g);
    chains(&mut g);
    let (turned, _anchor) = turn(&g, BEARING_DEG, PIVOT);
    finish(&turned)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The turn pins `PIVOT` to `LAT`, `LON`: the constants must be where it lands.
    #[test]
    fn anchor_is_where_the_pivot_lands() {
        let mut g = Grid::default();
        deck(&mut g);
        pier(&mut g, 122.0);
        pier(&mut g, 205.0);
        let (_, at) = turn(&g, BEARING_DEG, PIVOT);
        eprintln!("ANCHOR {at:?}");
        assert!(
            (at.0 - ANCHOR_X).abs() < 1.0 && (at.1 - ANCHOR_Z).abs() < 1.0,
            "{at:?}"
        );
    }
}
