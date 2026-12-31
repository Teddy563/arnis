//! Basilica de la Sagrada Familia (Barcelona, Q48435) at one block per metre, x east, y up, z south.
//!
//! State modelled: Dec 2026, after the Tower of Jesus Christ was finished (exterior 20 Feb 2026, 172.5 m with its cross;
//! en.wikipedia "Sagrada Familia", sagradafamilia.org booklet "10 towers" diagram). Towers: Jesus Christ 172.5 m,
//! the four Evangelists 135 m each, Virgin Mary 138 m (with the 7 m twelve-pointed star), Nativity facade four spires
//! 98 / 107 m, Passion facade four spires 107 / 112 m (heights from the OSM tower ways, which sit inside the
//! 98.5-120 m range of the official diagram). The four Glory-facade towers (117 / 112 m) are not built: OSM maps them
//! as `proposed:`, the model leaves the Glory end (SE) closed by a plain wall.
//! Body: five aisles 45 m wide (central nave 15 m, vault 45 m; side aisles 30 m and 20 m, en.wikipedia), crossing 60 m
//! (OSM part 41.6 x 38.5 m, 60 m), apse with its seven-chapel ring, transept facades 40 m wide, the west sacristy
//! (OSM relation 16329170, 30 m). 90 m long overall (apse tip to the Glory end), as en.wikipedia.
//! Colours: Montjuic sandstone beige-grey (OSM `building:colour=tan`), spires capped by ochre / orange / yellow
//! ceramic and Venetian-glass mosaic, grey Passion facade stone, grey vault roofs.
//!
//! Frame (before the turn): u = nave axis toward the Glory facade (SE), v toward the Passion facade (SW), origin on
//! the Tower of Jesus. Streets (OSM): Carrer de la Marina / Sardenya run 45 deg, Provenca / Mallorca 135 deg east
//! toward south; the nave axis is 45 deg (apse NW, Glory facade SE, Nativity facade NE on Carrer de la Marina,
//! Passion facade SW on Carrer de Sardenya). The body is built square and turned by `kit::turn`; every tower is a
//! profile of revolution drawn after the turn straight into the world grid.

use super::kit::*;
use std::f64::consts::TAU;

pub const LAT: f64 = 41.4035919;
pub const LON: f64 = 2.1743484;
pub const OSM_IDS: &[(&str, u64)] = &[
    ("way", 359084975),
    ("way", 359084993),
    ("way", 359084980),
    ("way", 359084990),
    ("way", 359084991),
    ("way", 359084982),
    ("way", 359084983),
    ("way", 359084987),
    ("way", 359086378),
    ("relation", 16329175),
    ("way", 359086380),
    ("relation", 16329171),
    ("relation", 16329172),
    ("relation", 16329174),
    ("relation", 16329173),
    ("way", 1207779418),
    ("way", 1207779469),
    ("way", 1207779448),
    ("way", 661321474),
    ("way", 1207779447),
    ("way", 1207779427),
    ("way", 1207779425),
    ("way", 1207779428),
    ("way", 1207779426),
    ("relation", 16329170),
];
pub const ANCHOR_X: f64 = ANCH.0 as f64;
pub const ANCHOR_Z: f64 = ANCH.1 as f64;
pub const GROUND_Y: i32 = GY;
pub const GROUND_OFFSET: i32 = 0;
pub const INTERIOR_MARKER: &[Block] = &[];
pub const GROUND_OVERLAP: i32 = 0;
pub const SUPPRESS_HALF_X: f64 = 45.0;
pub const SUPPRESS_HALF_Z: f64 = 45.0;
pub const REACH_M: i32 = 70;
pub const HEIGHT: i32 = 173;

/// Where the Tower of Jesus lands after the turn (checked in `build`).
const ANCH: (i32, i32) = (71, 44);
/// Clockwise from east toward south: the nave axis runs NW (apse) to SE (Glory), 45 degrees.
const TURN_DEG: f64 = 45.0;
const GY: i32 = 2;
/// Grid index of the local origin (the Tower of Jesus) before the turn.
const OU: i32 = 66;
const OV: i32 = 50;
const NU: usize = 112;
const NV: usize = 102;
const NH: usize = 68;

const WALL: Block = SMOOTH_SANDSTONE;
const COURSE: Block = CUT_SANDSTONE;
const GLASS_DARK: Block = TINTED_GLASS;
/// Venetian-mosaic palette of the pinnacles: white, red, yellow, green.
const MOSAIC: [Block; 6] = [
    WHITE_CONCRETE,
    RED_CONCRETE,
    YELLOW_CONCRETE,
    WHITE_CONCRETE,
    GREEN_CONCRETE,
    RED_CONCRETE,
];

/// Regular 2 x 2 mosaic cells around a pinnacle; `a` = angle 0..1.
fn mosaic(h: i32, a: f64, n: i32) -> Block {
    MOSAIC[((h / 2 + (a * f64::from(n)) as i32).rem_euclid(6)) as usize]
}

#[derive(Clone, Copy, PartialEq)]
enum Zone {
    Body,
    Nativity,
    Passion,
}

/// Roof height (m above ground) of a nave / transept cross-section `d` metres from its axis.
fn prof(d: f64) -> i32 {
    if d <= 7.5 {
        45 + ((7.5 - d) * 0.6) as i32
    } else if d <= 15.0 {
        28 + ((15.0 - d) * 0.5) as i32
    } else if d <= 22.5 {
        17 + ((22.5 - d) * 0.5) as i32
    } else {
        0
    }
}

/// Height and zone of the body at local metres (u, v): 0 = empty.
fn height(u: f64, v: f64) -> (i32, Zone) {
    let mut best = (0, Zone::Body);
    let mut put = |h: i32, z: Zone| {
        if h > best.0 {
            best = (h, z);
        }
    };
    if u.abs() <= 19.5 && v.abs() <= 19.5 {
        put(60, Zone::Body);
    }
    if (-19.5..=38.0).contains(&u) && v.abs() <= 22.5 {
        put(prof(v.abs()), Zone::Body);
    }
    if u.abs() <= 19.5 && v.abs() <= 30.0 {
        put(prof(u.abs()), Zone::Body);
    }
    if u.abs() <= 19.5 && (-40.0..-30.0).contains(&v) {
        let gable = ((9.0 - u.abs()) * 2.4).max(0.0) as i32;
        put(40 + gable, Zone::Nativity);
    }
    if u.abs() <= 19.5 && (30.0..40.0).contains(&v) {
        let gable = ((10.0 - u.abs()) * 2.0).max(0.0) as i32;
        put(44 + gable, Zone::Passion);
    }
    // apse: ellipse with its seven-chapel ring folded into the low outer step
    if u < -19.5 {
        let e = (((u + 20.0) / 24.0).powi(2) + (v / 27.0).powi(2)).sqrt();
        if e <= 1.0 {
            put(
                if e <= 0.32 {
                    58
                } else if e <= 0.6 {
                    38
                } else if e <= 0.85 {
                    26
                } else {
                    16
                },
                Zone::Body,
            );
        }
    }
    // west sacristy: stepped pyramid roof
    if (-55.4..=-35.4).contains(&u) && (17.0..=43.2).contains(&v) {
        let edge = (u + 55.4).min(-35.4 - u).min(v - 17.0).min(43.2 - v);
        put(26 + (edge / 2.0).min(7.0) as i32, Zone::Body);
    }
    best
}

/// Volumes cut out of the solid massing: the Nativity portals and the Passion porch. `h` = metres above ground.
fn carved(u: f64, v: f64, h: f64, zone: Zone) -> bool {
    match zone {
        Zone::Nativity if v < -37.0 => {
            let arch = |uc: f64, w: f64, spring: f64, rise: f64| {
                let du = (u - uc).abs();
                du <= w
                    && (h <= spring || ((du / w).powi(2) + ((h - spring) / rise).powi(2)) <= 1.0)
            };
            arch(0.0, 5.0, 15.0, 8.0) || arch(-12.5, 3.5, 10.0, 6.0) || arch(12.5, 3.5, 10.0, 6.0)
        }
        Zone::Passion if v >= 35.0 && h < 25.0 => {
            let col = [-16.0, -9.6, -3.2, 3.2, 9.6, 16.0]
                .iter()
                .any(|c| (u - c).abs() <= 1.5);
            !col
        }
        _ => false,
    }
}

/// One sandstone tone everywhere; a cut-sandstone course every 12 m.
fn skin_block(h: i32) -> Block {
    if h % 12 == 0 {
        COURSE
    } else {
        WALL
    }
}

/// The square-frame massing: dense solid from the height field, hollowed to a two-thick shell, dressed with windows.
fn body(g: &mut Grid) {
    let uc = |i: usize| i as f64 - f64::from(OU) + 0.5;
    let vc = |k: usize| k as f64 - f64::from(OV) + 0.5;
    let mut hf = vec![(0i32, Zone::Body); NU * NV];
    for i in 0..NU {
        for k in 0..NV {
            hf[i * NV + k] = height(uc(i), vc(k));
        }
    }
    let idx = |i: usize, y: usize, k: usize| (i * NH + y) * NV + k;
    let mut solid = vec![false; NU * NH * NV];
    for i in 0..NU {
        for k in 0..NV {
            let (h, z) = hf[i * NV + k];
            if h <= 0 {
                continue;
            }
            for y in 0..(GY + h) as usize {
                let hh = y as i32 - GY;
                if y >= GY as usize && carved(uc(i), vc(k), f64::from(hh) + 0.5, z) {
                    continue;
                }
                solid[idx(i, y, k)] = true;
            }
        }
    }
    // erosion by 2 along each axis: what survives is deep interior
    let mut deep = solid.clone();
    for axis in 0..3 {
        let src = deep.clone();
        let (n0, n1, n2) = (NU as i32, NH as i32, NV as i32);
        for i in 0..n0 {
            for y in 0..n1 {
                for k in 0..n2 {
                    let mut all = true;
                    for d in -2..=2 {
                        let (a, b2, c) = match axis {
                            0 => (i + d, y, k),
                            1 => (i, y + d, k),
                            _ => (i, y, k + d),
                        };
                        let inside = a >= 0 && a < n0 && c >= 0 && c < n2;
                        let ok = if b2 < 0 {
                            true
                        } else if b2 >= n1 {
                            false
                        } else {
                            inside && src[idx(a as usize, b2 as usize, c as usize)]
                        };
                        if !ok {
                            all = false;
                            break;
                        }
                    }
                    deep[idx(i as usize, y as usize, k as usize)] = all;
                }
            }
        }
    }
    for i in 0..NU {
        for k in 0..NV {
            let (h, _zone) = hf[i * NV + k];
            for y in 0..NH {
                if !solid[idx(i, y, k)] || (deep[idx(i, y, k)] && y as i32 > GY + 1) {
                    continue;
                }
                let hh = y as i32 - GY;
                let top = y + 1 >= NH || !solid[idx(i, y + 1, k)];
                let mut blk = skin_block(hh);
                // windows: on a wall face exposed from the neighbour's roof height up to this cell's top
                if hh >= 0 && !top && h > 0 {
                    let faces = [(1i32, 0i32), (-1, 0), (0, 1), (0, -1)];
                    let mut open = Vec::new();
                    for (di, dk) in faces {
                        let (ni, nk) = (i as i32 + di, k as i32 + dk);
                        let nh = if ni < 0 || nk < 0 || ni >= NU as i32 || nk >= NV as i32 {
                            0
                        } else {
                            hf[ni as usize * NV + nk as usize].0
                        };
                        if hh >= nh {
                            open.push((di, nh));
                        }
                    }
                    if open.len() == 1 {
                        let (di, nh) = open[0];
                        let seg = h - nh;
                        let along = if di != 0 { k as i32 } else { i as i32 };
                        let lo = nh + seg / 6;
                        let hi = nh + seg * 9 / 10;
                        let a = along.rem_euclid(8);
                        // tall pointed window: 3 wide, 1 wide in the top quarter
                        let wide = (hh - lo) * 4 < (hi - lo) * 3;
                        if seg >= 8
                            && hh >= lo
                            && hh < hi
                            && (a == 4 || (wide && (a == 3 || a == 5)))
                        {
                            blk = GLASS_DARK;
                        }
                    }
                }
                // large skylights in the vault roofs, period 16
                if top && hh >= 17 && _zone == Zone::Body && (i % 16 < 3) && (k % 16 < 3) && h < 60
                {
                    blk = LIGHT_GRAY_STAINED_GLASS;
                }
                g.set(i as i32, y as i32, k as i32, b(blk));
            }
        }
    }
}

// ---------------------------------------------------------------------------------------------- towers

fn put_h(g: &mut Grid, x: i32, h: i32, z: i32, blk: Block) {
    g.set(x, GY + h, z, b(blk));
}

/// World position (cell units from the anchor) of local metres (u, v).
fn world(anchor: (f64, f64), u: f64, v: f64) -> (f64, f64) {
    let (s, c) = TURN_DEG.to_radians().sin_cos();
    (anchor.0 + c * u - s * v, anchor.1 + s * u + c * v)
}

/// A hollow (two thick) or, when thin, solid shaft of revolution about `c`, layers `h0..=h1`; `mat` may leave a cell out.
fn shaft(
    g: &mut Grid,
    c: (f64, f64),
    h0: i32,
    h1: i32,
    rad: &dyn Fn(i32, f64) -> f64,
    mat: &dyn Fn(i32, f64, f64) -> Option<Block>,
) {
    for h in h0..=h1 {
        let rmax = rad(h, 0.0).max(rad(h, 0.5)) + 1.5;
        let (x0, x1) = ((c.0 - rmax).floor() as i32, (c.0 + rmax).ceil() as i32);
        let (z0, z1) = ((c.1 - rmax).floor() as i32, (c.1 + rmax).ceil() as i32);
        for x in x0..=x1 {
            for z in z0..=z1 {
                let (dx, dz) = (f64::from(x) + 0.5 - c.0, f64::from(z) + 0.5 - c.1);
                let d = dx.hypot(dz);
                let ang = (dz.atan2(dx) / TAU).rem_euclid(1.0);
                let r = rad(h, ang);
                if d <= r && (r <= 2.7 || d > r - 2.2) {
                    if let Some(blk) = mat(h, d, ang) {
                        put_h(g, x, h, z, blk);
                    }
                }
            }
        }
    }
}

/// Slender perforated spindle: parabolic profile of revolution, 1-cell dark slots every 4 m (staggered spiral rows),
/// capped by a small multicoloured mosaic pinnacle with a cross.
fn spire(g: &mut Grid, c: (f64, f64), base: i32, top: i32) {
    let tip = top - 9; // spindle ends, pinnacle above
    let rmax = 2.7;
    let rad = move |h: i32, _a: f64| {
        if h > tip {
            let t = f64::from(top - h); // 0..9 pinnacle: bulb, neck, point
            return if t > 5.5 {
                1.4
            } else if t > 3.5 {
                1.9
            } else if t > 1.5 {
                1.2
            } else {
                0.6
            };
        }
        let t = f64::from(h - base) / f64::from(tip - base);
        if t <= 0.3 {
            rmax * (0.9 + 0.1 * (1.0 - ((0.3 - t) / 0.3).powi(2)))
        } else {
            (rmax * (1.0 - 0.8 * ((t - 0.3) / 0.7).powi(2))).max(1.2)
        }
    };
    let mat = move |h: i32, _d: f64, a: f64| {
        if h > tip {
            return Some(mosaic(h, a, 6));
        }
        if h > base + 3 && h < tip - 2 && (h - base) % 4 == 0 {
            // 6 slots per row, rows offset by half a pitch alternately
            let row = (h - base) / 4;
            let ph = (a * 6.0 + if row % 2 == 0 { 0.0 } else { 0.5 }).fract();
            if ph < 0.16 {
                return Some(GLASS_DARK);
            }
        }
        Some(if (h - base) % 12 == 0 { COURSE } else { WALL })
    };
    shaft(g, c, base, top, &rad, &mat);
    // cross of 3 cells above the pinnacle, white shaft with a red bar
    let (cx, cz) = (c.0.floor() as i32, c.1.floor() as i32);
    put_h(g, cx, top + 1, cz, WHITE_CONCRETE);
    put_h(g, cx, top + 2, cz, RED_CONCRETE);
    put_h(g, cx, top + 3, cz, WHITE_CONCRETE);
    for (dx, dz) in [(1, 0), (-1, 0), (0, 1), (0, -1)] {
        put_h(g, cx + dx, top + 2, cz + dz, WHITE_CONCRETE);
    }
}

/// Small apse pinnacle: slim white-stone cone with a mosaic tip.
fn pinnacle(g: &mut Grid, c: (f64, f64), base: i32, top: i32) {
    let rad =
        move |h: i32, _a: f64| (1.9 - 1.3 * f64::from(h - base) / f64::from(top - base)).max(0.5);
    let mat = move |h: i32, _d: f64, a: f64| {
        Some(if h > top - 4 {
            mosaic(h, a, 4)
        } else if (h - base) % 6 == 0 {
            COURSE
        } else {
            WALL
        })
    };
    shaft(g, c, base, top, &rad, &mat);
}

/// Evangelist tower: slim shaft with slot rows, mosaic pinnacle.
fn evangelist(g: &mut Grid, c: (f64, f64)) {
    let rad = |h: i32, _a: f64| {
        if h < 100 {
            4.6 - 0.02 * f64::from(h - 57)
        } else if h < 122 {
            3.8 - 0.07 * f64::from(h - 100)
        } else {
            (2.3 - 0.1 * f64::from(h - 122)).max(0.8)
        }
    };
    let mat = |h: i32, _d: f64, a: f64| {
        if h >= 122 {
            return Some(mosaic(h, a, 8));
        }
        if h > 64 && h % 4 == 0 {
            let ph = (a * 8.0 + if (h / 4) % 2 == 0 { 0.0 } else { 0.5 }).fract();
            if ph < 0.14 {
                return Some(GLASS_DARK);
            }
        }
        Some(if h % 12 == 0 { COURSE } else { WALL })
    };
    shaft(g, c, 57, 135, &rad, &mat);
}

/// The central tower of Jesus Christ: twelve-lobed ogive shaft, yellow-gold crown, glass-and-stone cross to 172.5 m.
fn jesus(g: &mut Grid, c: (f64, f64)) {
    let pts: [(i32, f64); 9] = [
        (57, 9.5),
        (80, 9.2),
        (100, 9.4),
        (120, 9.2),
        (130, 8.4),
        (140, 7.2),
        (150, 5.6),
        (158, 3.4),
        (164, 1.2),
    ];
    let base = |h: i32| -> f64 {
        for w in pts.windows(2) {
            if h <= w[1].0 {
                let t = f64::from(h - w[0].0) / f64::from(w[1].0 - w[0].0);
                return w[0].1 + (w[1].1 - w[0].1) * t;
            }
        }
        1.2
    };
    let rad = |h: i32, a: f64| {
        let lobes = if (100..=136).contains(&h) {
            1.0 + 0.08 * (a * TAU * 12.0).cos()
        } else {
            1.0
        };
        base(h) * lobes
    };
    let mat = |h: i32, _d: f64, a: f64| {
        if h >= 140 {
            // smooth spire: pale stone with a thin yellow mosaic band every 8 m
            return Some(if h % 8 == 0 {
                YELLOW_CONCRETE
            } else {
                SMOOTH_QUARTZ
            });
        }
        if h > 84 && h % 4 == 0 {
            let ph = (a * 12.0 + if (h / 4) % 2 == 0 { 0.0 } else { 0.5 }).fract();
            if ph < 0.12 {
                return Some(GLASS_DARK);
            }
        }
        Some(if h % 12 == 0 { COURSE } else { WALL })
    };
    shaft(g, c, 57, 164, &rad, &mat);
    // cross 165..=172: post 2 x 2, arms 10 wide at 168..=169
    let (cx, cz) = (c.0.round() as i32 - 1, c.1.round() as i32 - 1);
    for h in 165..=172 {
        for (dx, dz) in [(0, 0), (1, 0), (0, 1), (1, 1)] {
            put_h(
                g,
                cx + dx,
                h,
                cz + dz,
                if h % 2 == 0 {
                    SMOOTH_QUARTZ
                } else {
                    QUARTZ_BLOCK
                },
            );
        }
    }
    for h in 168..=169 {
        for d in -4..=5 {
            put_h(g, cx + d, h, cz, SMOOTH_QUARTZ);
            put_h(g, cx + d, h, cz + 1, SMOOTH_QUARTZ);
        }
    }
}

/// Tower of the Virgin Mary: wide shaft over the apse, ochre crown, a twelve-pointed star of 7 m.
fn mary(g: &mut Grid, c: (f64, f64)) {
    let pts: [(i32, f64); 6] = [
        (46, 8.0),
        (70, 7.4),
        (95, 6.0),
        (115, 4.6),
        (124, 3.0),
        (131, 1.4),
    ];
    let rad = |h: i32, _a: f64| {
        for w in pts.windows(2) {
            if h <= w[1].0 {
                let t = f64::from(h - w[0].0) / f64::from(w[1].0 - w[0].0);
                return w[0].1 + (w[1].1 - w[0].1) * t;
            }
        }
        1.4
    };
    let mat = |h: i32, _d: f64, a: f64| {
        if h >= 118 {
            return Some(mosaic(h, a, 10));
        }
        if h > 62 && h % 4 == 0 {
            let ph = (a * 10.0 + if (h / 4) % 2 == 0 { 0.0 } else { 0.5 }).fract();
            if ph < 0.14 {
                return Some(GLASS_DARK);
            }
        }
        Some(if h % 12 == 0 { COURSE } else { WALL })
    };
    shaft(g, c, 46, 133, &rad, &mat);
    // star: core and rays in the u-y and v-y planes plus the horizontal axes, 4 m long
    let (cx, cz) = (c.0.floor() as i32, c.1.floor() as i32);
    let hc = 134;
    for dx in -1..=1 {
        for dz in -1..=1 {
            for dh in -1..=1 {
                put_h(g, cx + dx, hc + dh, cz + dz, SEA_LANTERN);
            }
        }
    }
    for t in 2..=3 {
        for (dx, dz, dh) in [
            (t, 0, 0),
            (-t, 0, 0),
            (0, t, 0),
            (0, -t, 0),
            (0, 0, t),
            (t, 0, t),
            (t - 1, 0, t),
            (-t, 0, t),
            (1 - t, 0, t),
            (0, t, t),
            (0, t - 1, t),
            (0, -t, t),
            (0, 1 - t, t),
        ] {
            put_h(g, cx + dx, hc + dh, cz + dz, WHITE_CONCRETE);
        }
    }
}

/// Cypress of the Tree of Life above the Nativity portal and the Calvary above the Passion gable.
fn finials(g: &mut Grid, anchor: (f64, f64)) {
    let c = world(anchor, 0.0, -35.0);
    let rad = |h: i32, _a: f64| (2.6 - 0.14 * f64::from(h - 60)).max(0.6);
    shaft(g, c, 60, 76, &rad, &|_, _, _| {
        Some(GREEN_STAINED_HARDENED_CLAY)
    });
    let p = world(anchor, 0.0, 35.0);
    let (px, pz) = (p.0.round() as i32 - 1, p.1.round() as i32 - 1);
    for h in 62..=76 {
        for (dx, dz) in [(0, 0), (1, 0), (0, 1), (1, 1)] {
            put_h(
                g,
                px + dx,
                h,
                pz + dz,
                if h < 66 { WALL } else { SMOOTH_QUARTZ },
            );
        }
    }
    for h in 72..=73 {
        for d in -3..=4 {
            put_h(g, px + d, h, pz, SMOOTH_QUARTZ);
            put_h(g, px + d, h, pz + 1, SMOOTH_QUARTZ);
        }
    }
}

fn towers(g: &mut Grid, anchor: (f64, f64)) {
    let at = |u: f64, v: f64| world(anchor, u, v);
    // Nativity facade (NE): outer 98 m, inner 107 m; rise from the 40 m facade roof
    for (u, top) in [(-15.1, 98), (-7.7, 107), (7.7, 107), (15.1, 98)] {
        spire(g, at(u, -33.5), 37, top);
    }
    // Passion facade (SW): inner 112 m, outer 107 m; rise from the 44 m bridge level
    for (u, top) in [(-14.2, 107), (-7.0, 112), (7.0, 112), (14.2, 107)] {
        spire(g, at(u, 36.2), 41, top);
    }
    for (u, v) in [(-10.7, -10.7), (10.7, -10.7), (-10.7, 10.7), (10.7, 10.7)] {
        evangelist(g, at(u, v));
    }
    // apse ring: seven small pinnacles on the outer chapel step (roof 16 m)
    for k in -3..=3 {
        let f = f64::from(k) * 21.0_f64.to_radians();
        let (u, v) = (-20.0 - 22.5 * f.cos(), 25.0 * f.sin());
        pinnacle(g, at(u, v), 14, 30);
    }
    jesus(g, at(0.0, 0.0));
    mary(g, at(-23.1, 1.1));
    finials(g, anchor);
}

pub fn build() -> PalettizedSchematic {
    let mut g = Grid::default();
    body(&mut g);
    let (mut world_grid, anchor) = turn(&g, TURN_DEG, (f64::from(OU), f64::from(OV)));
    towers(&mut world_grid, anchor);
    finish(&world_grid)
}
