//! Decay v2 (`--style-decay2`): the decay plus small holes in walls and roofs, rubble beside
//! buildings, patches of moss and grass on streets, lawns and flat roofs, and areas more or
//! less worn. Everything is a function of world coordinates, the footprints, the terrain and
//! blocks of the same chunk, so every piece that holds a chunk decays it alike.
use super::*;
use crate::block_definitions::FERN;

const SALT_AREA: u32 = 0x4152_4541;
const SALT_SMALL_HOLE: u32 = 0x534D_484F;
const SALT_SMALL_GAP: u32 = 0x534D_4741;
const SALT_PILE: u32 = 0x5049_4C45;
const SALT_SLAB: u32 = 0x534C_4142;
const SALT_GROW_24: u32 = 0x4732_3234;
const SALT_GROW_8: u32 = 0x4738_3030;
const SALT_GROW_3: u32 = 0x4733_3030;
const SALT_GROW_KIND: u32 = 0x474B_4E44;

/// Patch strength on sealed ground at area = park = 1: about 18 % of it grows over.
const GROW_BASE: f64 = 0.18;
/// Pile centres sit one to a cell of this many blocks, in a share of the cells.
const PILE_CELL: i32 = 10;

fn smooth(v: f64) -> f64 {
    v * v * (3.0 - 2.0 * v)
}

/// How worn the neighbourhood is, 0.3 to 1.6 over cells of about 200 blocks.
pub(super) fn area(x: i32, z: i32) -> f64 {
    0.3 + 1.3 * smooth(patch_noise(x, z, 224, SALT_AREA))
}

/// `base` percent scaled by the area and the decay's strength, as the odds of a box.
pub(super) fn odds(base: f64, area: f64, strength: f64) -> u64 {
    (base * area * strength).round() as u64
}

/// A hole through a wall, 1 or 2 across and high.
pub(super) fn small_hole(x: i32, y: i32, z: i32, odds: u64) -> bool {
    in_box(x, y, z, (4, 3), 1, 2, odds, SALT_SMALL_HOLE)
}

/// A gap in a roof, 1 or 2 across.
pub(super) fn small_gap(x: i32, z: i32, odds: u64) -> bool {
    in_box(x, 0, z, (6, 1), 1, 2, odds, SALT_SMALL_GAP)
}

/// Not a chest, a furnace or any other block with contents: those are left as they are.
pub(super) fn plain(block: Block) -> bool {
    const HOLDS: [&str; 7] = [
        "chest", "barrel", "shulker", "spawner", "vault", "furnace", "hopper",
    ];
    !block
        .try_name()
        .is_some_and(|n| HOLDS.iter().any(|h| n.contains(h)))
}

/// What a chunk's v2 decay reads besides the blocks: how built-up it is, and the rubble
/// piles that reach it.
pub(in crate::world_editor::style) struct V2 {
    base: (i32, i32),
    /// Share of footprint cells around the chunk's four corners: (0,0), (16,0), (0,16), (16,16).
    dens: [f64; 4],
    piles: Vec<Pile>,
}

/// A rubble heap, or a fallen piece of wall, beside a building.
struct Pile {
    c: (i32, i32),
    ground: i32,
    r: f64,
    peak: i32,
    /// The wall cell nearest the centre.
    wall: (i32, i32),
    slab: Option<Slab>,
}

/// A flat piece of wall: `len` long out from the wall, `wide` across, from `start`.
struct Slab {
    out: (i32, i32),
    start: (i32, i32),
    len: i32,
    wide: i32,
}

impl Slab {
    /// Whether (x, z) is in the row of wall right behind the piece's first row.
    fn behind(&self, x: i32, z: i32) -> bool {
        let (dx, dz) = (x - self.start.0, z - self.start.1);
        let across = dx * self.out.1.abs() + dz * self.out.0.abs() + self.wide / 2;
        dx * self.out.0 + dz * self.out.1 == -1 && (0..self.wide).contains(&across)
    }

    /// The block of the piece at (x, z), if it covers it: the far row a slab, a few cells
    /// missing, the rest of what the wall was made of.
    fn at(&self, x: i32, z: i32, wall: Option<Block>) -> Option<Block> {
        let (dx, dz) = (x - self.start.0, z - self.start.1);
        let along = dx * self.out.0 + dz * self.out.1;
        let across = dx * self.out.1.abs() + dz * self.out.0.abs() + self.wide / 2;
        if !(0..self.len).contains(&along) || !(0..self.wide).contains(&across) {
            return None;
        }
        let h = cell_hash(x, 0, z, SALT_SLAB);
        if h % 100 < 15 {
            return None;
        }
        Some(if along == self.len - 1 {
            COBBLESTONE_SLAB
        } else {
            wall.unwrap_or(if h & 0x100 == 0 {
                STONE_BRICKS
            } else {
                COBBLESTONE
            })
        })
    }
}

/// A gap in a roof, 1 or 2 across, in the cells decay's gaps are in.
pub(super) fn roof_gap(x: i32, z: i32) -> bool {
    in_box(x, 0, z, (7, 1), 1, 2, 30, SALT_ROOF_GAP)
}

fn dens(f: &CoordinateBitmap, px: i32, pz: i32) -> f64 {
    let n = (-5..=5)
        .flat_map(|i| (-5..=5).map(move |j| (i, j)))
        .filter(|&(i, j)| f.contains(px + 4 * i, pz + 4 * j))
        .count();
    n as f64 / 121.0
}

/// The pile of cell (i, j) if its centre is in the open street beside a building that
/// gets one, else None.
fn pile_at(
    i: i32,
    j: i32,
    f: &CoordinateBitmap,
    ids: Option<&BuildingIds>,
    terrain: &Terrain,
) -> Option<Pile> {
    let h = cell_hash(i, 0, j, SALT_PILE);
    let c = (
        i * PILE_CELL + 1 + ((h >> 8) % 8) as i32,
        j * PILE_CELL + 1 + ((h >> 16) % 8) as i32,
    );
    if f.contains(c.0, c.1) {
        return None;
    }
    let (d, wx, wz) = nearest_within(f, c.0, c.1, 3)?;
    debug_assert!(d <= 3);
    let key = building_key(ids, f, wx, wz);
    let factor = match wear_at(key, 1.0)? {
        Wear::Light => 0.6,
        Wear::Damaged => 1.0,
        Wear::Heavy => 1.4,
    };
    let roll = unit(key.wrapping_add(h).wrapping_mul(0x9E37_79B9_7F4A_7C15) >> 24);
    if roll >= 0.55 * area(c.0, c.1) * factor {
        return None;
    }
    let (ox, oz) = (c.0 - wx, c.1 - wz);
    // Out from the wall: the axis the centre is furthest along, unless the wall goes on that way.
    let (sx, sz) = ((ox.signum(), 0), (0, oz.signum()));
    let (first, second) = if ox.abs() >= oz.abs() {
        (sx, sz)
    } else {
        (sz, sx)
    };
    let out = if first != (0, 0) && (!f.contains(wx + first.0, wz + first.1) || second == (0, 0)) {
        first
    } else {
        second
    };
    let slab = (unit(h >> 40) < 0.25).then(|| Slab {
        out,
        start: if out.0 != 0 {
            (wx + out.0, c.1)
        } else {
            (c.0, wz + out.1)
        },
        len: 3 + ((h >> 12) % 3) as i32,
        wide: 2 + ((h >> 14) % 3) as i32,
    });
    Some(Pile {
        c,
        ground: terrain.ground_y(c.0, c.1),
        r: 2.0 + 1.6 * unit(h >> 20),
        peak: 2 + ((h >> 34) % 2) as i32,
        wall: (wx, wz),
        slab,
    })
}

/// Which patch, if any, grows at (x, z) where the strength is `t`: `Some(true)` on a
/// ragged edge or a speck, which may take a carpet only.
fn patch_at(x: i32, z: i32, t: f64) -> Option<bool> {
    let n3 = patch_noise(x, z, 3, SALT_GROW_3);
    if patch_noise(x, z, 24, SALT_GROW_24) < t * 0.45 + 0.05 * (n3 - 0.5)
        || patch_noise(x, z, 8, SALT_GROW_8) < t * 0.35
    {
        Some(false)
    } else {
        (n3 < t * 0.25).then_some(true)
    }
}

/// Short grass, tall grass or a fern at `y` in 35 % of the cases it is asked.
fn sprout(chunk: &mut ChunkToModify, col: Column, y: i32, h: u64, fern: u64) {
    if h % 100 >= 35 || col.get(chunk, y).is_some() {
        return;
    }
    match (h >> 7) % 100 {
        r if r < fern => col.set(chunk, y, FERN),
        r if r < 70 => col.set(chunk, y, GRASS),
        _ if y < world_max_y() => {
            col.set(chunk, y, TALL_GRASS_BOTTOM);
            col.set(chunk, y + 1, TALL_GRASS_TOP);
        }
        _ => {}
    }
}

/// Grows a patch on the ground block at `top` where one falls, in place; true if it did.
/// `lawn` is grass, which turns to dirt, podzol and moss rather than to grass.
pub(super) fn patch(chunk: &mut ChunkToModify, col: Column, top: i32, t: f64, lawn: bool) -> bool {
    let Some(edge) = patch_at(col.x, col.z, t) else {
        return false;
    };
    if top >= world_max_y() || !col.get(chunk, top).is_some_and(plain) {
        return false;
    }
    let h = col.hash(top);
    let m = patch_noise(col.x, col.z, 6, SALT_GROW_KIND);
    let ground = match (lawn, m) {
        _ if edge && h.is_multiple_of(2) => None,
        (false, m) if m < 0.3 => Some(MOSS_BLOCK),
        (false, m) if m < 0.6 => Some(GRASS_BLOCK),
        (false, m) if m < 0.8 => Some(COARSE_DIRT),
        (false, m) if m < 0.9 => Some(PODZOL),
        (true, m) if m < 0.4 => Some(COARSE_DIRT),
        (true, m) if m < 0.7 => Some(PODZOL),
        (true, _) => Some(MOSS_BLOCK),
        _ => None,
    };
    match ground {
        None => {
            if col.get(chunk, top + 1).is_none() {
                col.set(chunk, top + 1, MOSS_CARPET);
            }
        }
        Some(block) => {
            col.set(chunk, top, block);
            match block {
                GRASS_BLOCK | MOSS_BLOCK => {
                    sprout(chunk, col, top + 1, h >> 8, if lawn { 25 } else { 8 })
                }
                PODZOL if lawn => sprout(chunk, col, top + 1, h >> 8, 25),
                _ => {}
            }
        }
    }
    true
}

// The classes of `floatcheck.py`: what holds, what is held, what hangs on either.
const C_ROOT: u8 = 1;
const C_LOG: u8 = 3;
const C_ATTACH: u8 = 4;
const C_BUILT: u8 = 5;

const TERRAIN_NAMES: &[&str] = &[
    "stone",
    "granite",
    "diorite",
    "andesite",
    "deepslate",
    "tuff",
    "dirt",
    "coarse_dirt",
    "grass_block",
    "podzol",
    "mycelium",
    "dirt_path",
    "farmland",
    "rooted_dirt",
    "mud",
    "clay",
    "sand",
    "red_sand",
    "gravel",
    "bedrock",
    "netherrack",
    "snow_block",
    "packed_ice",
    "ice",
    "blue_ice",
    "calcite",
    "dripstone_block",
    "magma_block",
    "moss_block",
    "terracotta",
    "basalt",
    "blackstone",
    "soul_sand",
    "soul_soil",
    "end_stone",
    "sandstone",
    "red_sandstone",
    "cobbled_deepslate",
    "amethyst_block",
    "budding_amethyst",
];
const ATTACH_PARTS: &[&str] = &[
    "water",
    "lava",
    "flower",
    "tulip",
    "orchid",
    "allium",
    "bluet",
    "daisy",
    "cornflower",
    "lily",
    "dandelion",
    "poppy",
    "sunflower",
    "lilac",
    "rose_bush",
    "peony",
    "bush",
    "sapling",
    "seagrass",
    "kelp",
    "vine",
    "moss_carpet",
    "cactus",
    "sugar_cane",
    "bamboo",
    "dead_bush",
    "azalea",
    "lichen",
    "pumpkin",
    "melon",
    "cocoa",
    "dripleaf",
    "spore_blossom",
    "hanging_roots",
    "mangrove_roots",
    "coral",
    "fire",
    "cobweb",
    "propagule",
    "pitcher",
    "torchflower",
    "pink_petals",
    "leaf_litter",
    "wildflowers",
    "firefly",
];

fn class_of(name: &str) -> u8 {
    let n = name.strip_prefix("minecraft:").unwrap_or(name);
    if matches!(
        n,
        "air" | "cave_air" | "void_air" | "light" | "barrier" | "structure_void"
    ) {
        0
    } else if TERRAIN_NAMES.contains(&n)
        || n.ends_with("_ore")
        || n.ends_with("_nylium")
        || n.starts_with("infested_")
        || (n.starts_with("raw_") && n.ends_with("_block"))
        || matches!(n, "water" | "lava" | "bubble_column")
    {
        C_ROOT
    } else if n.ends_with("_leaves") {
        2
    } else if ["_log", "_wood", "_stem", "_hyphae"]
        .iter()
        .any(|s| n.ends_with(s))
    {
        C_LOG
    } else if !n.ends_with("_wall")
        && (ATTACH_PARTS.iter().any(|p| n.contains(p))
            || n.ends_with("grass")
            || n.ends_with("mushroom")
            || n.ends_with("fern")
            || n.ends_with("snow")
            || n.starts_with("bubble"))
        || n == "snow"
    {
        C_ATTACH
    } else {
        C_BUILT
    }
}

fn class(block: Block) -> u8 {
    static TABLE: OnceLock<Vec<u8>> = OnceLock::new();
    let table = TABLE.get_or_init(|| {
        (0..=u16::MAX)
            .map(|id| Block::from_raw_id(id).try_name().map_or(C_BUILT, class_of))
            .collect()
    });
    table[usize::from(block.id())]
}

/// A block that can float: built, or a trunk.
fn frame(block: Block) -> bool {
    matches!(class(block), C_LOG | C_BUILT)
}

const FACES: [(i32, i32, i32); 6] = [
    (1, 0, 0),
    (-1, 0, 0),
    (0, 1, 0),
    (0, -1, 0),
    (0, 0, 1),
    (0, 0, -1),
];

/// Clears what the cells in `removed` (local x, z, y) left floating: from each block beside
/// one, the blocks joined to it inside this chunk, up to 16. A piece that grows past that,
/// touches the chunk's edge or comes down to the ground is held; any other floats and goes,
/// unless it holds a chest or the like. Returns how many blocks went.
pub(super) fn clear_floating(
    chunk: &mut ChunkToModify,
    columns: &[(Column, i32)],
    removed: &[(u8, u8, i32)],
) -> usize {
    const CAP: usize = 16;
    const GLASS_CAP: usize = 64;
    let at = |x: i32, z: i32| columns[z as usize * 16 + x as usize];
    let inside = |x: i32, z: i32| (0..16).contains(&x) && (0..16).contains(&z);
    // Each block looked at, with the number of the flood that took it.
    let mut seen: FnvHashMap<(i32, i32, i32), u32> = FnvHashMap::default();
    let (mut cells, mut flood, mut gone) = (Vec::new(), 0u32, 0);
    for &(lx, lz, y) in removed {
        for (dx, dy, dz) in FACES {
            let seed = (i32::from(lx) + dx, y + dy, i32::from(lz) + dz);
            if !inside(seed.0, seed.2)
                || seen.contains_key(&seed)
                || !at(seed.0, seed.2).0.get(chunk, seed.1).is_some_and(frame)
            {
                continue;
            }
            flood += 1;
            seen.insert(seed, flood);
            cells.clear();
            cells.push(seed);
            let (mut held, mut edge, mut i) = (false, false, 0);
            let glass = |chunk: &ChunkToModify, c: (i32, i32, i32)| {
                at(c.0, c.2)
                    .0
                    .get(chunk, c.1)
                    .is_some_and(|b| kind(b) == Kind::Glass)
            };
            let mut all_glass = glass(chunk, seed);
            while i < cells.len() {
                let (x, y, z) = cells[i];
                i += 1;
                edge |= x == 0 || x == 15 || z == 0 || z == 15;
                held |= y <= at(x, z).1 + 1;
                for (dx, dy, dz) in FACES {
                    let n = (x + dx, y + dy, z + dz);
                    if !inside(n.0, n.2) {
                        continue;
                    }
                    match at(n.0, n.2).0.get(chunk, n.1).map(class) {
                        Some(C_ROOT) => {
                            held = true;
                            continue;
                        }
                        Some(C_LOG | C_BUILT) => {}
                        _ => continue,
                    }
                    // Met a piece looked at before: it is held, unless it is this one.
                    match seen.get(&n) {
                        Some(&id) if id == flood => {}
                        Some(_) => held = true,
                        None => {
                            all_glass &= glass(chunk, n);
                            if cells.len() >= if all_glass { GLASS_CAP } else { CAP } {
                                held = true;
                            } else {
                                seen.insert(n, flood);
                                cells.push(n);
                            }
                        }
                    }
                }
            }
            // A window unit at a chunk edge is its own: 2 blocks aligned to even coordinates
            // never reach into the next chunk, so a small piece of glass alone is not held there.
            held |= !all_glass && cells.len() > CAP;
            held |= edge && !(cells.len() <= 4 || all_glass && cells.len() <= 8);
            if held
                || !cells
                    .iter()
                    .all(|&(x, y, z)| at(x, z).0.get(chunk, y).is_some_and(plain))
            {
                continue;
            }
            for &(x, y, z) in &cells {
                let col = at(x, z).0;
                col.set(chunk, y, AIR);
                // What sat on the block goes with it.
                for up in y + 1..=y + 2 {
                    if col.get(chunk, up).is_some_and(|b| class(b) == C_ATTACH) {
                        col.set(chunk, up, AIR);
                    }
                }
            }
            gone += cells.len();
        }
    }
    gone
}

impl V2 {
    pub(in crate::world_editor::style) fn new(
        base: (i32, i32),
        style: &WorldStyle,
        terrain: &Terrain,
    ) -> Self {
        let Some(f) = style.footprints else {
            return Self {
                base,
                dens: [0.0; 4],
                piles: Vec::new(),
            };
        };
        let dens =
            [(0, 0), (16, 0), (0, 16), (16, 16)].map(|(dx, dz)| dens(f, base.0 + dx, base.1 + dz));
        // A piece of wall reaches 8 blocks from its centre, so the cells that matter are these.
        let cells = |b: i32| (b - 8).div_euclid(PILE_CELL)..=(b + 23).div_euclid(PILE_CELL);
        let piles = cells(base.0)
            .flat_map(|i| cells(base.1).map(move |j| (i, j)))
            .filter_map(|(i, j)| pile_at(i, j, f, style.ids, terrain))
            .collect();
        Self { base, dens, piles }
    }

    /// How long the fallen piece of wall is whose wall stands in this column, if any.
    pub(super) fn slab_hole(&self, x: i32, z: i32) -> Option<i32> {
        self.piles
            .iter()
            .find_map(|p| p.slab.as_ref().filter(|s| s.behind(x, z)).map(|s| s.len))
    }

    /// 1.6 in the open, 0.45 where half the ground is built on.
    fn park(&self, x: i32, z: i32) -> f64 {
        let (u, v) = (
            f64::from(x - self.base.0) / 16.0,
            f64::from(z - self.base.1) / 16.0,
        );
        let [a, b, c, d] = self.dens;
        let dens = (a * (1.0 - u) + b * u) * (1.0 - v) + (c * (1.0 - u) + d * u) * v;
        1.6 - 1.15 * (dens / 0.5).min(1.0)
    }

    /// How strong a patch is at (x, z) on sealed ground.
    pub(super) fn growth_t(&self, area: f64, x: i32, z: i32, strength: f64) -> f64 {
        GROW_BASE * area * self.park(x, z) * strength
    }

    /// The same where the buildings lie in ruins: stronger, and in the streets as well as in
    /// the open.
    pub(in crate::world_editor::style) fn ruin_growth_t(&self, x: i32, z: i32) -> f64 {
        GROW_BASE * 1.5 * (0.7 + 0.5 * area(x, z)) * self.park(x, z).max(0.9)
    }

    /// Lays this column's share of the street rubble, if it has any: a heap, or a flat piece
    /// of wall. True if it did.
    pub(super) fn rubble(
        &self,
        chunk: &mut ChunkToModify,
        col: Column,
        ground_y: i32,
        top: i32,
        fires: &mut Vec<FireSpot>,
    ) -> bool {
        if self.piles.is_empty() {
            return false;
        }
        let near = |p: &&Pile| (p.ground - ground_y).abs() <= 1;
        for p in self.piles.iter().filter(near) {
            let Some(slab) = &p.slab else { continue };
            let wall = wall_material(chunk, col, p.wall.0, p.wall.1, ground_y);
            if let Some(block) = slab.at(col.x, col.z, wall) {
                if col.get(chunk, top + 1).is_none() {
                    col.set(chunk, top + 1, block);
                }
                return true;
            }
        }
        let h = col.hash(top);
        let jitter = unit(h >> 8) * 0.8 - 0.4;
        let heap = |p: &&Pile| {
            let d = f64::from(col.x - p.c.0).hypot(f64::from(col.z - p.c.1));
            let peak = f64::from(p.peak);
            let height = (peak * (1.0 - d / p.r) + jitter).round().clamp(0.0, peak) as i32;
            (p.slab.is_none() && d < p.r).then_some((height, p.wall))
        };
        let Some((height, (wx, wz))) = self
            .piles
            .iter()
            .filter(near)
            .filter_map(|p| heap(&p))
            .max_by_key(|&(h, _)| h)
        else {
            return false;
        };
        if height == 0 {
            return false;
        }
        let material = wall_material(chunk, col, wx, wz, ground_y);
        pile_up(chunk, col, top + 1, height, material, h >> 8, fires);
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::coordinate_system::cartesian::XZBBox;

    #[test]
    fn patches_cover_a_tenth_in_blobs_and_specks() {
        let n = 512usize;
        let hit: Vec<bool> = (0..n * n)
            .map(|i| patch_at((i % n) as i32, (i / n) as i32, GROW_BASE).is_some())
            .collect();
        let share = hit.iter().filter(|&&h| h).count() as f64 / (n * n) as f64;
        assert!((0.12..0.26).contains(&share), "{share}");
        // Components, four-connected.
        let mut seen = vec![false; n * n];
        let (mut small, mut big) = (0, 0);
        for start in (0..n * n).filter(|&i| hit[i]) {
            if seen[start] {
                continue;
            }
            let (mut stack, mut size) = (vec![start], 0);
            seen[start] = true;
            while let Some(i) = stack.pop() {
                size += 1;
                let (x, z) = (i % n, i / n);
                for (nx, nz) in [
                    (x.wrapping_sub(1), z),
                    (x + 1, z),
                    (x, z.wrapping_sub(1)),
                    (x, z + 1),
                ] {
                    let j = nz.wrapping_mul(n).wrapping_add(nx);
                    if nx < n && nz < n && hit[j] && !seen[j] {
                        seen[j] = true;
                        stack.push(j);
                    }
                }
            }
            small += usize::from(size <= 3);
            big += usize::from(size >= 60);
        }
        assert!(small > 0 && big > 0, "{small} small, {big} big");
    }

    #[test]
    fn some_areas_are_barely_touched_and_some_worn() {
        let all: Vec<f64> = (0..4096).map(|x| area(x, 0)).collect();
        let (lo, hi) = all
            .iter()
            .fold((9.0f64, 0.0f64), |(l, h), &a| (l.min(a), h.max(a)));
        assert!(lo < 0.5 && hi > 1.3, "{lo} {hi}");
        assert!(all.iter().all(|a| (0.3..=1.6).contains(a)));
    }

    /// A street at ground 0 across the chunk at `base` with a building of 8 by 8 in it.
    fn street(
        base: (i32, i32),
        far: bool,
        size: u8,
    ) -> (
        ChunkToModify,
        Vec<(Column, i32)>,
        CoordinateBitmap,
        CoordinateBitmap,
    ) {
        let reach = if far { 300 } else { 64 };
        let bbox = XZBBox::rect_from_min_max(
            base.0 - reach,
            base.1 - reach,
            base.0 + reach,
            base.1 + reach,
        )
        .unwrap();
        let (mut fp, mut sealed) = (CoordinateBitmap::new(&bbox), CoordinateBitmap::new(&bbox));
        let mut chunk = ChunkToModify::default();
        for (lx, lz) in (0..16u8).flat_map(|lx| (0..16u8).map(move |lz| (lx, lz))) {
            let (x, z) = (base.0 + i32::from(lx), base.1 + i32::from(lz));
            sealed.set(x, z);
            chunk.set_block(lx, 0, lz, STONE);
            let (lo, hi) = (8 - size / 2, 8 + size / 2);
            if (lo..hi).contains(&lx) && (lo..hi).contains(&lz) {
                fp.set(x, z);
                let wall = lx == lo || lx == hi - 1 || lz == lo || lz == hi - 1;
                for y in 1..=10 {
                    if wall || y % 4 == 0 || y == 10 {
                        chunk.set_block(lx, y, lz, STONE_BRICKS);
                    }
                }
            }
        }
        if far {
            for (x, z) in (0..8).flat_map(|i| (0..8).map(move |j| (i, j))) {
                fp.set(base.0 + 200 + x, base.1 + 200 + z);
            }
        }
        let columns = (0..16u8)
            .flat_map(|lz| (0..16u8).map(move |lx| (lx, lz)))
            .map(|(lx, lz)| {
                let col = Column {
                    lx,
                    lz,
                    x: base.0 + i32::from(lx),
                    z: base.1 + i32::from(lz),
                };
                (col, 0)
            })
            .collect();
        (chunk, columns, fp, sealed)
    }

    fn style<'a>(fp: &'a CoordinateBitmap) -> WorldStyle<'a> {
        WorldStyle {
            winter: false,
            ruins: false,
            decay: true,
            decay2: true,
            clean: &[],
            footprints: Some(fp),
            ids: None,
            ruin_outlines: None,
            bare: None,
        }
    }

    #[test]
    fn piles_stand_on_the_ground_and_stay_low() {
        let overrides = Default::default();
        let snow = WorldColumnBitVec::default();
        let (mut piled, mut slabs) = (0, 0);
        for k in 0..300 {
            let base = (k * 16, (k % 7) * 16);
            let (mut chunk, columns, fp, sealed) = street(base, false, 8);
            let terrain = Terrain {
                ground: None,
                origin: (0, 0),
                overrides: &overrides,
                sealed: Some(&sealed),
                sunk: None,
                transparent_to_snow: &snow,
            };
            let v2 = V2::new(base, &style(&fp), &terrain);
            slabs += v2.piles.iter().filter(|p| p.slab.is_some()).count();
            for &(col, g) in &columns {
                if !fp.contains(col.x, col.z) {
                    piled += usize::from(v2.rubble(&mut chunk, col, g, 0, &mut Vec::new()));
                }
            }
            for &(col, _) in &columns {
                if fp.contains(col.x, col.z) {
                    continue;
                }
                let up = (1..8).filter(|&y| col.get(&chunk, y).is_some()).count() as i32;
                assert!(up <= 3, "{col:?} {up}");
                assert!((1..8)
                    .all(|y| col.get(&chunk, y).is_none() || col.get(&chunk, y - 1).is_some()));
            }
        }
        assert!(
            piled > 0 && slabs > 0,
            "{piled} columns, {slabs} fallen pieces"
        );
    }

    #[test]
    fn a_chunk_decays_alike_whatever_lies_far_off() {
        let overrides = Default::default();
        let snow = WorldColumnBitVec::default();
        let mut changed = 0;
        for k in 0..30 {
            let base = (k * 16, (k % 5) * 16);
            let run = |far: bool| {
                let (mut chunk, columns, fp, sealed) = street(base, far, 8);
                let terrain = Terrain {
                    ground: None,
                    origin: (0, 0),
                    overrides: &overrides,
                    sealed: Some(&sealed),
                    sunk: None,
                    transparent_to_snow: &snow,
                };
                let at = ((base.0 >> 4) & 31, (base.1 >> 4) & 31);
                let mut region = RegionTops::default();
                region.add_region(
                    (base.0 >> 9, base.1 >> 9),
                    std::iter::once((at, &chunk)),
                    &fp,
                    None,
                );
                decay_chunk(
                    &mut chunk,
                    base,
                    &columns,
                    &terrain,
                    &style(&fp),
                    Some(&region),
                );
                let blocks: Vec<_> = (0..16u8)
                    .flat_map(|lx| (0..16u8).flat_map(move |lz| (0..14).map(move |y| (lx, y, lz))))
                    .map(|(lx, y, lz)| chunk.get_block(lx, y, lz))
                    .collect();
                blocks
            };
            let (near, far) = (run(false), run(true));
            assert_eq!(near, far, "chunk {k}");
            changed += near
                .iter()
                .filter(|b| matches!(b, Some(b) if *b == MOSS_BLOCK || *b == MOSS_CARPET))
                .count();
        }
        assert!(changed > 0);
    }

    #[test]
    fn a_stack_left_beside_a_hole_goes_but_a_holed_wall_stays() {
        use crate::block_definitions::GLASS;
        let columns: Vec<(Column, i32)> = (0..16u8)
            .flat_map(|lz| {
                (0..16u8).map(move |lx| {
                    (
                        Column {
                            lx,
                            lz,
                            x: i32::from(lx),
                            z: i32::from(lz),
                        },
                        0,
                    )
                })
            })
            .collect();
        let mut chunk = ChunkToModify::default();
        for lz in 3..13u8 {
            for y in 1..=10 {
                chunk.set_block(5, y, lz, STONE_BRICKS);
            }
        }
        for y in 5..=7 {
            chunk.set_block(6, y, 8, GLASS);
        }
        // A hole 2 by 2 in the wall, and the wall cells the stack hung from.
        let hole = [(4, 5), (4, 6), (5, 5), (5, 6)].map(|(z, y)| (5u8, z, y));
        let stack = [5, 6, 7].map(|y| (5u8, 8u8, y));
        let removed: Vec<_> = hole.into_iter().chain(stack).collect();
        for &(lx, lz, y) in &removed {
            chunk.set_block(lx, y, lz, AIR);
        }
        let count = |c: &ChunkToModify| {
            (0..16u8)
                .flat_map(|x| (0..16u8).flat_map(move |z| (0..12).map(move |y| (x, y, z))))
                .filter(|&(x, y, z)| c.get_block(x, y, z).is_some_and(|b| b != AIR))
                .count()
        };
        let before = count(&chunk);
        assert_eq!(clear_floating(&mut chunk, &columns, &removed), 3);
        assert_eq!(count(&chunk), before - 3);
        assert_eq!(clear_floating(&mut chunk, &columns, &removed), 0);
    }

    #[test]
    fn a_window_unit_at_the_chunk_edge_goes_when_its_wall_did() {
        use crate::block_definitions::GLASS;
        let columns: Vec<(Column, i32)> = (0..16u8)
            .flat_map(|lz| {
                (0..16u8).map(move |lx| {
                    (
                        Column {
                            lx,
                            lz,
                            x: i32::from(lx),
                            z: i32::from(lz),
                        },
                        0,
                    )
                })
            })
            .collect();
        let mut chunk = ChunkToModify::default();
        for (x, y) in [(0, 5), (1, 5), (0, 6), (1, 6)] {
            chunk.set_block(x, y, 8, GLASS);
        }
        assert_eq!(clear_floating(&mut chunk, &columns, &[(2, 8, 5)]), 4);
        assert!(chunk.get_block(0, 5, 8).is_none_or(|b| b == AIR));
    }

    fn heavy() -> u64 {
        (0..1000)
            .map(id_key)
            .find(|&k| wear_of(k) == Wear::Heavy)
            .unwrap()
    }

    /// Decays the building of `street(base, false, size)` whole with `key`'s wear.
    fn decayed(
        base: (i32, i32),
        size: u8,
        key: u64,
    ) -> (ChunkToModify, Vec<(Column, i32)>, V2, CoordinateBitmap) {
        let overrides = Default::default();
        let snow = WorldColumnBitVec::default();
        let (mut chunk, columns, fp, sealed) = street(base, false, size);
        let terrain = Terrain {
            ground: None,
            origin: (0, 0),
            overrides: &overrides,
            sealed: Some(&sealed),
            sunk: None,
            transparent_to_snow: &snow,
        };
        let v2 = V2::new(base, &style(&fp), &terrain);
        let mut region = RegionTops::default();
        let at = ((base.0 >> 4) & 31, (base.1 >> 4) & 31);
        region.add_region(
            (base.0 >> 9, base.1 >> 9),
            std::iter::once((at, &chunk)),
            &fp,
            None,
        );
        let plans = plan_ruins(&columns, &fp, &region, None);
        let mut removed = Vec::new();
        for &(col, g) in &columns {
            if let Some(plan) = plans[usize::from(col.lz)][usize::from(col.lx)]
                .filter(|_| fp.contains(col.x, col.z))
            {
                let plan = RuinPlan { key, ..plan };
                decay_building(
                    &mut chunk,
                    col,
                    g,
                    plan,
                    &fp,
                    1.0,
                    &mut Vec::new(),
                    Some(&v2),
                    Some(&mut removed),
                );
            }
        }
        (chunk, columns, v2, fp)
    }

    #[test]
    fn a_small_building_keeps_its_roof_under_heavy_wear() {
        let (mut kept, mut all) = (0, 0);
        for k in 0..200 {
            let (chunk, columns, _, fp) = decayed((k * 16, (k % 9) * 16), 4, heavy());
            for &(col, _) in columns.iter().filter(|(c, _)| fp.contains(c.x, c.z)) {
                all += 1;
                kept += usize::from(col.get(&chunk, 10).is_some());
            }
        }
        assert!(kept * 100 >= all * 75, "{kept} of {all}");
    }

    #[test]
    fn a_fallen_piece_of_wall_leaves_a_hole_behind_it() {
        let mut holes = 0;
        for k in 0..300 {
            let base = (k * 16, (k % 7) * 16);
            let (chunk, columns, v2, fp) = decayed(base, 8, key_light());
            for &(col, _) in &columns {
                let edge = matches!(col.lx, 0 | 15) || matches!(col.lz, 0 | 15);
                if let Some(len) = v2
                    .slab_hole(col.x, col.z)
                    .filter(|_| fp.contains(col.x, col.z) && !edge)
                {
                    assert!(
                        (2..=1 + len).all(|y| col.get(&chunk, y).is_none()),
                        "{col:?} {len}"
                    );
                    holes += 1;
                }
            }
        }
        assert!(holes > 0);
    }

    #[test]
    fn a_heavily_damaged_building_loses_no_section() {
        let mut checked = 0;
        for k in 0..300 {
            let (chunk, columns, v2, fp) = decayed((k * 16, (k % 7) * 16), 14, heavy());
            for &(col, _) in columns.iter().filter(|(c, _)| fp.contains(c.x, c.z)) {
                assert!(section_near(&fp, col.x, col.z, Some(&v2)).is_none());
                // A section would bring the column down to 4..7; holes and gaps take 2 at most.
                let top = (0..=10)
                    .rev()
                    .find(|&y| col.get(&chunk, y).is_some_and(|b| kind(b) == Kind::Solid));
                assert!(top.is_some_and(|t| t >= 8), "{col:?} {top:?}");
                checked += 1;
            }
        }
        assert!(checked > 0);
    }

    #[test]
    fn a_mapped_outline_wall_weathers_with_the_building_beside_it() {
        let overrides = Default::default();
        let snow = WorldColumnBitVec::default();
        let (mut weathered, mut plain) = (0, 0);
        for k in 0..300 {
            let base = (k * 16, (k % 7) * 16);
            let run = |outlined: bool| {
                let (mut chunk, columns, fp, sealed) = street(base, false, 8);
                // The wall stands on the street, one column outside the footprint.
                for y in 1..=10 {
                    chunk.set_block(3, y, 8, STONE_BRICKS);
                }
                let mut outlines = fp.clone();
                outlines.set(base.0 + 3, base.1 + 8);
                let terrain = Terrain {
                    ground: None,
                    origin: (0, 0),
                    overrides: &overrides,
                    sealed: Some(&sealed),
                    sunk: None,
                    transparent_to_snow: &snow,
                };
                let at = ((base.0 >> 4) & 31, (base.1 >> 4) & 31);
                let mut region = RegionTops::default();
                region.add_region(
                    (base.0 >> 9, base.1 >> 9),
                    std::iter::once((at, &chunk)),
                    &fp,
                    outlined.then_some(&outlines),
                );
                let style = WorldStyle {
                    ruin_outlines: outlined.then_some(&outlines),
                    ..style(&fp)
                };
                decay_chunk(&mut chunk, base, &columns, &terrain, &style, Some(&region));
                (1..=10)
                    .map(|y| chunk.get_block(3, y, 8))
                    .collect::<Vec<_>>()
            };
            let (with, without) = (run(true), run(false));
            weathered += usize::from(with != without);
            plain += usize::from(without.iter().all(|b| *b == Some(STONE_BRICKS)));
        }
        assert!(weathered > 0, "no outline wall weathered");
        assert!(plain > 0);
    }

    fn key_light() -> u64 {
        (0..1000)
            .map(id_key)
            .find(|&k| wear_of(k) == Wear::Light)
            .unwrap()
    }
}
