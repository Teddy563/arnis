//! `--live-map`: the built area as a wall of maps near the start, with a head and a name for
//! every player where they stand, and a map of it for every player to carry, moved by a data
//! pack. No plugin, no operator rights.
//!
//! The carried map uses the game's own player arrows, so it has tracking on and ids of its
//! own: on the wall's maps the frames would mark themselves.

use crate::coordinate_system::cartesian::{XZBBox, XZPoint};
use crate::map_art::Sketch;
use crate::map_renderer::PreviewAccumulator;
use std::path::Path;

const PACK: &str = "arnis_map";
/// The wall is at most this many maps wide and tall.
const MOST: i32 = 4;
/// Blocks of open ground kept in front of the wall.
const FRONT: i32 = 4;
/// How far from the start a place for the wall is looked for.
const REACH: i32 = 96;
/// Blocks a pixel on the carried map: a street is a few pixels wide.
const CARRIED_BPP: i32 = 2;
/// Most maps written for carrying, about 12 MB.
const MOST_CARRIED: i32 = 4096;
/// Fixed markers on the carried map.
const MARKERS: usize = 12;
/// What tells this pack's maps from every other item.
const OURS: &str = "filled_map[custom_data~{arnis_map:1b}]";

/// Which part of the world each map of the wall shows.
#[derive(Debug, PartialEq)]
struct Layout {
    /// Blocks one map covers each way.
    side: i32,
    cols: i32,
    rows: i32,
    /// The north-west corner of the top left map, in blocks.
    x0: i32,
    z0: i32,
}

/// At most `most` maps each way, all inside the area: the wall has no empty edge, and what
/// does not fit whole maps is cut off from both sides, never so that `start` falls outside: a
/// player there is to be seen.
fn layout(area: &XZBBox, most: i32, start: (i32, i32)) -> Layout {
    let (w, h) = (
        area.max_x() - area.min_x() + 1,
        area.max_z() - area.min_z() + 1,
    );
    let long = w.max(h);
    let longer = ((long + 64) / 128).clamp(1, most);
    let count = |len: i32| ((len * longer + long / 2) / long).clamp(1, most);
    let (cols, rows) = (count(w), count(h));
    let side = (w / cols).min(h / rows).max(1);
    Layout {
        side,
        cols,
        rows,
        x0: origin(area.min_x(), w, cols * side, start.0),
        z0: origin(area.min_z(), h, rows * side, start.1),
    }
}

/// Where a span of `covered` blocks begins inside `len` blocks from `min`: in the middle, or
/// moved so that it holds `at` with a little to spare.
fn origin(min: i32, len: i32, covered: i32, at: i32) -> i32 {
    let middle = min + (len - covered) / 2;
    let spare = (covered / 16).min(16);
    middle
        .max(at - covered + 1 + spare)
        .min(at - spare)
        .clamp(min, min + len - covered)
}

/// Where the wall stands: its west end, the row of its backing blocks and the floor under it.
#[derive(Debug, PartialEq)]
struct Spot {
    x: i32,
    z: i32,
    floor: i32,
}

/// The nearest place to `start` with `cols` blocks of level, open ground for the wall and the
/// viewers in front (to the north). `open(x, z)` is the floor of a free column off the streets.
fn spot(
    cols: i32,
    start: (i32, i32),
    mut open: impl FnMut(i32, i32) -> Option<i32>,
) -> Option<Spot> {
    let mut fits = |x: i32, z: i32| {
        let mut low = i32::MAX;
        let mut high = i32::MIN;
        for dz in -FRONT..=0 {
            for dx in -1..=cols {
                // Clear of the spawn point and what hangs beside it.
                if (x + dx - start.0).abs() <= 3 && (z + dz - start.1).abs() <= 4 {
                    return None;
                }
                let floor = open(x + dx, z + dz)?;
                (low, high) = (low.min(floor), high.max(floor));
                if high - low > 1 {
                    return None;
                }
            }
        }
        Some(Spot { x, z, floor: high })
    };
    for r in 0..=REACH {
        for d in -r..=r {
            for (x, z) in [
                (start.0 + d, start.1 + r),
                (start.0 + d, start.1 - r),
                (start.0 + r, start.1 + d),
                (start.0 - r, start.1 + d),
            ] {
                if let Some(found) = fits(x - cols / 2, z) {
                    return Some(found);
                }
            }
        }
    }
    None
}

impl Layout {
    fn centres(&self) -> Vec<(i32, i32)> {
        let side = self.side;
        (0..self.rows)
            .flat_map(|r| (0..self.cols).map(move |c| (c, r)))
            .map(|(c, r)| (self.x0 + c * side + side / 2, self.z0 + r * side + side / 2))
            .collect()
    }
}

/// The carried maps: `nx` x `nz` of them, their centres `step` blocks apart, so the one in
/// the hand can change as its holder walks and keep them near the middle.
#[derive(Debug, PartialEq)]
struct Grid {
    bpp: i32,
    step: i32,
    nx: i32,
    nz: i32,
    /// The centre of the first map.
    x0: i32,
    z0: i32,
}

/// Centres over the whole area; a large one gets them further apart, and past an eighth of a
/// map's width apart they cover only the surroundings of `start`.
fn grid(area: &XZBBox, start: (i32, i32)) -> Grid {
    let bpp = CARRIED_BPP;
    let (w, h) = (
        area.max_x() - area.min_x() + 1,
        area.max_z() - area.min_z() + 1,
    );
    let count = |len: i32, step: i32| (len - 1 + step / 2) / step + 1;
    let mut step = 16 * bpp;
    while i64::from(count(w, step)) * i64::from(count(h, step)) > i64::from(MOST_CARRIED)
        && step < 64 * bpp
    {
        step *= 2;
    }
    let side = MOST_CARRIED.isqrt();
    let along = |len: i32, lo: i32, at: i32| {
        let n = count(len, step);
        if n <= side {
            (n, lo)
        } else {
            (
                side,
                (at - side / 2 * step).clamp(lo, lo + (n - side) * step),
            )
        }
    };
    let (nx, x0) = along(w, area.min_x(), start.0);
    let (nz, z0) = along(h, area.min_z(), start.1);
    Grid {
        bpp,
        step,
        nx,
        nz,
        x0,
        z0,
    }
}

impl Grid {
    /// Row by row, and one more for spectators, whom the game would otherwise draw on the
    /// maps of the players.
    fn centres(&self) -> Vec<(i32, i32)> {
        let mut out: Vec<(i32, i32)> = (0..self.nz)
            .flat_map(|j| (0..self.nx).map(move |i| (i, j)))
            .map(|(i, j)| (self.x0 + i * self.step, self.z0 + j * self.step))
            .collect();
        out.push(out[out.len() / 2]);
        out
    }
}

/// The maps written into a world, and where its wall goes.
pub struct Built {
    wall: Option<(Layout, Spot, i32)>,
    /// With their first id.
    carried: Option<(Grid, i32)>,
}

impl Built {
    /// Where the wall is looked at from, as (x, floor, z).
    pub fn wall_view(&self) -> Option<(i32, i32, i32)> {
        let (layout, at, _) = self.wall.as_ref()?;
        Some((at.x + layout.cols / 2, at.floor, at.z - 3))
    }

    pub fn carried(&self) -> bool {
        self.carried.is_some()
    }
}

/// Writes the maps of the finished world and picks the wall's place.
#[allow(clippy::too_many_arguments)]
pub fn maps(
    world: &Path,
    img: &image::RgbaImage,
    preview: &PreviewAccumulator,
    area: &XZBBox,
    start: (i32, i32),
    ground: &dyn Fn(i32, i32) -> i32,
    street: &dyn Fn(i32, i32) -> bool,
    sketch: Option<&Sketch>,
) -> Result<Built, String> {
    let data_version = crate::world_utils::level_data_version(world).unwrap_or(4189);
    if data_version < 4189 {
        return Err("it needs Minecraft 1.21.4 or later".into());
    }
    let large = layout(area, MOST, start);
    if img.width() == 0 || img.height() == 0 {
        return Err("empty preview image".into());
    }
    let colour_at = |x: i32, z: i32| {
        let step = preview.step().max(1) as i32;
        let (px, pz) = ((x - preview.min_x()) / step, (z - preview.min_z()) / step);
        let p = img.get_pixel_checked(u32::try_from(px).ok()?, u32::try_from(pz).ok()?)?;
        (p.0[3] > 0).then_some((p.0[0], p.0[1], p.0[2]))
    };
    let mut tops = crate::points::Tops::open(world).ok_or("the world has no region files")?;
    // Two blocks wider than the maps, for the posts.
    let at = spot(large.cols + 2, start, |x, z| {
        if !area.contains(&XZPoint::new(x, z)) || street(x, z) {
            return None;
        }
        let (feet, block) = tops.top(x, z)?;
        let terrain = ground(x, z);
        crate::go::standable(feet, block, terrain)
    })
    .map(|at| Spot { x: at.x + 1, ..at });
    let wall = match at {
        Some(at) => {
            // One picture, cut into the maps, so a name can run from one into the next.
            let size = (large.cols * 128, large.rows * 128);
            let pixel = f64::from(large.side) / 128.0;
            let whole = match sketch {
                Some(s) => {
                    // Players stand at the start and in front of the wall.
                    let heads = [start, (at.x + large.cols / 2, at.z - 2)];
                    s.draw((large.x0, large.z0), size, pixel, 2, &heads, &colour_at)
                }
                None => (0..size.1)
                    .flat_map(|j| (0..size.0).map(move |i| (i, j)))
                    .map(|(i, j)| {
                        let at = |origin: i32, n: i32| origin + (f64::from(n) * pixel) as i32;
                        let (r, g, b) =
                            colour_at(at(large.x0, i), at(large.z0, j)).unwrap_or((180, 177, 172));
                        crate::map_item_palette::nearest_map_color(r, g, b) as i8
                    })
                    .collect(),
            };
            let first = crate::map_item::write_area_maps(
                world,
                &large.centres(),
                (large.side / 128).max(1),
                false,
                |i, _| {
                    let (c, r) = (i % large.cols as usize, i / large.cols as usize);
                    let width = large.cols as usize * 128;
                    (0..128)
                        .flat_map(|y| {
                            let at = (r * 128 + y) * width + c * 128;
                            whole[at..at + 128].iter().copied()
                        })
                        .collect()
                },
            )?;
            println!(
                "Live map: a wall of {} x {} maps at {} {} {}.",
                large.cols,
                large.rows,
                at.x,
                at.floor + 1,
                at.z
            );
            Some((large, at, first))
        }
        None => {
            println!("Live map: no open, level ground near the start, so no wall.");
            None
        }
    };
    let grid = grid(area, start);
    let first =
        crate::map_item::write_area_maps(world, &grid.centres(), grid.bpp, true, |_, centre| {
            match sketch {
                Some(s) => {
                    let half = 64 * grid.bpp;
                    s.draw(
                        (centre.0 - half, centre.1 - half),
                        (128, 128),
                        f64::from(grid.bpp),
                        1,
                        &[],
                        &colour_at,
                    )
                }
                None => crate::map_item::preview_colors(img, preview, area, centre, grid.bpp),
            }
        })?;
    println!(
        "Live map: {} maps to carry, their centres {} blocks apart.",
        grid.nx * grid.nz,
        grid.step
    );
    if let Err(e) = steady_hand(world) {
        println!("Live map: the map will dip in the hand when it changes ({e}).");
    }
    let carried = Some((grid, first));
    Ok(Built { wall, carried })
}

/// The list's places as fixed markers: the player's own points first, then the start.
pub fn markers(list: &crate::go::List) -> Vec<(i32, i32, &'static str)> {
    let rank = |group: &str| match group {
        crate::go::MY_POINTS => (0, "red_marker"),
        "Spawn" => (1, "target_x"),
        _ => (2, "blue_marker"),
    };
    let mut places: Vec<_> = list
        .places
        .iter()
        .filter(|p| !p.gone && p.name != "Live map")
        .map(|p| (rank(&p.group), p.x, p.z))
        .collect();
    places.sort_by_key(|p| p.0 .0);
    places
        .into_iter()
        .take(MARKERS)
        .map(|((_, kind), x, z)| (x, z, kind))
        .collect()
}

/// The game dips the hand when the item in it changes, as the carried map does on the way.
/// An item definition in the world's resource pack turns that off for maps.
fn steady_hand(world: &Path) -> Result<(), String> {
    let definition = |dir: &str, tints: &str| {
        let text = format!(
            r#"{{"hand_animation_on_swap":false,"model":{{"type":"minecraft:model","model":"minecraft:item/filled_map"{tints}}}}}"#
        );
        let path = format!("{dir}assets/minecraft/items/filled_map.json");
        (path, text.into_bytes())
    };
    // The game tints the map's markings until 26.2; 26.3 (resource format 97) dropped the
    // tint and refuses a definition that names it. Both are overlays: the game asks for
    // `formats` on an overlay only when one of them reaches below format 65, and it takes
    // the later of two that both apply.
    let tinted = definition(
        "ov46/",
        r#","tints":[{"type":"minecraft:constant","value":-1},{"type":"minecraft:map_color","default":4603950}]"#,
    );
    let plain = definition("ov97/", "");
    crate::datapack::resources::install(
        world,
        false,
        &[&tinted, &plain],
        crate::mapillary::displays::RESOURCEPACK_FORMAT,
    )
}

/// Writes the data pack that runs the maps. `markers` are (x, z, decoration type).
pub fn pack(world: &Path, built: &Built, markers: &[(i32, i32, &str)]) -> Result<(), String> {
    let root = world.join("datapacks").join(PACK);
    let io = |e: std::io::Error| format!("{}: {e}", root.display());
    for (path, text) in files(built, markers) {
        let dest = root.join(path);
        std::fs::create_dir_all(dest.parent().unwrap_or(&root)).map_err(io)?;
        std::fs::write(dest, text).map_err(io)?;
    }
    crate::world_utils::enable_datapack_in_level_dat(world, PACK)
}

/// Every slot a player's own map can be in.
fn slots() -> impl Iterator<Item = String> {
    (0..36)
        .map(|i| format!("container.{i}"))
        .chain((0..4).map(|i| format!("player.crafting.{i}")))
        .chain(["weapon.offhand".into(), "player.cursor".into()])
}

/// The functions of the carried map.
fn carried_files(grid: &Grid, first: i32, markers: &[(i32, i32, &str)]) -> Vec<(String, String)> {
    let score = |name: &str| format!("{name} arnis.map");
    let function =
        |name: &str, text: String| (format!("data/{PACK}/function/{name}.mcfunction"), text);
    let decorations = markers
        .iter()
        .take(MARKERS)
        .enumerate()
        .map(|(i, (x, z, kind))| {
            format!("\"arnis{i}\":{{type:\"minecraft:{kind}\",x:{x}.5d,z:{z}.5d,rotation:180.0f}}")
        })
        .collect::<Vec<_>>()
        .join(",");
    let decorations = if decorations.is_empty() {
        String::new()
    } else {
        format!(",minecraft:map_decorations={{{decorations}}}")
    };
    let mut out = Vec::new();
    // `arnis.tile` -1: the next look puts the right map in it.
    out.push(function(
        "give",
        format!(
            "tag @s add arnis.has_map\n\
             execute unless score #host arnis.map matches 1 run tag @s add arnis.host\n\
             scoreboard players set #host arnis.map 1\n\
             give @s minecraft:filled_map[minecraft:map_id={first},minecraft:custom_data={{arnis_map:1b}}{decorations}]\n\
             scoreboard players set @s arnis.tile -1\n"
        ),
    ));
    let missing: String = slots()
        .map(|slot| format!("unless items entity @s {slot} {OURS} "))
        .collect();
    out.push(function(
        "again",
        format!(
            "scoreboard players set @s arnis_map 0\nexecute {missing}run function {PACK}:give\n"
        ),
    ));

    // Frames from the last look are killed, which takes their marks off the maps.
    out.push(function(
        "held",
        format!(
            "scoreboard players set {} 0\n\
             kill @e[type=item_frame,tag=arnis.dot]\n\
             execute as @a at @s if dimension minecraft:overworld run function {PACK}:tile\n\
             execute as @a[gamemode=!spectator] at @s if items entity @s weapon.* {OURS} run function {PACK}:near\n\
             execute as @a[gamemode=!spectator] at @s if dimension minecraft:overworld if items entity @s weapon.* {OURS} run function {PACK}:dots\n",
            score("#h")
        ),
    ));

    // The map with the nearest centre.
    // Guests of a LAN world do not get the world's resource pack, so their hand dips at each
    // change: they get every second map, half as many changes. The first player of a new world
    // is its host. `#mode` 1 or 2, set by every_map and fewer_changes, is for everyone.
    let mut tile = format!(
        "scoreboard players set {skip} 2\n\
         execute if entity @s[tag=arnis.host] run scoreboard players set {skip} 1\n\
         execute if score {mode} matches 1.. run scoreboard players operation {skip} = {mode}\n\
         scoreboard players operation {wide} = {step}\n\
         scoreboard players operation {wide} *= {skip}\n\
         scoreboard players operation {half} = {wide}\n\
         scoreboard players operation {half} /= {two}\n",
        skip = score("#skip"),
        mode = score("#mode"),
        wide = score("#wide"),
        step = score("#step"),
        half = score("#half"),
        two = score("#2"),
    );
    for (pos, v, from, count) in [(0, "#i", grid.x0, grid.nx), (2, "#j", grid.z0, grid.nz)] {
        let v = score(v);
        tile += &format!(
            "execute store result score {v} run data get entity @s Pos[{pos}]\n\
             scoreboard players {} {v} {}\n\
             scoreboard players operation {v} += {}\n\
             scoreboard players operation {v} /= {}\n\
             scoreboard players operation {v} *= {}\n\
             execute if score {v} matches ..-1 run scoreboard players set {v} 0\n\
             execute if score {v} matches {count}.. run scoreboard players set {v} {}\n",
            if from < 0 { "add" } else { "remove" },
            from.unsigned_abs(),
            score("#half"),
            score("#wide"),
            score("#skip"),
            count - 1,
        );
    }
    let (i, j) = (score("#i"), score("#j"));
    tile += &format!(
        "scoreboard players operation {j} *= {}\n\
         scoreboard players operation {i} += {j}\n\
         scoreboard players add {i} {first}\n\
         execute if entity @s[gamemode=spectator] run scoreboard players set {i} {}\n\
         execute unless score @s arnis.tile = {i} run function {PACK}:swap\n",
        score("#nx"),
        first + grid.nx * grid.nz,
    );
    out.push(function("tile", tile));
    // Every map in turn, or every second one, for a server with or without the resource pack.
    for (name, mode) in [("every_map", 1), ("fewer_changes", 2)] {
        out.push(function(
            name,
            format!(
                "scoreboard players set {} {mode}\nscoreboard players set @a arnis.tile -1\n",
                score("#mode")
            ),
        ));
    }
    out.push(function(
        "swap",
        format!(
            "scoreboard players operation @s arnis.tile = {i}\n\
             execute store result storage {PACK}:at id int 1 run scoreboard players get {i}\n\
             function {PACK}:put with storage {PACK}:at\n",
        ),
    ));
    // Only the map number changes, in the slot the item is in: nothing can be lost or doubled.
    out.push(function(
        "put",
        slots()
            .map(|slot| {
                format!("$execute if items entity @s {slot} {OURS} run item modify entity @s {slot} {{function:\"minecraft:set_components\",components:{{\"minecraft:map_id\":$(id)}}}}\n")
            })
            .collect(),
    ));

    // The game draws only holders of the same map, and each has their own: an unseen frame
    // with the viewer's map at every other player draws them as a green pointer.
    out.push(function(
        "dots",
        format!(
            "tag @s add arnis.me\n\
             execute store result storage {PACK}:at id int 1 run scoreboard players get @s arnis.tile\n\
             execute as @a[tag=!arnis.me,gamemode=!spectator,distance=..400] at @s run function {PACK}:dot with storage {PACK}:at\n\
             tag @s remove arnis.me\n"
        ),
    ));
    let under = crate::world_editor::min_y() + 1;
    out.push(function(
        "dot",
        [("-45..45", 3), ("45..135", 4), ("135..-135", 2), ("-135..-45", 5)]
            .iter()
            .map(|(yaw, facing)| {
                format!("$execute if entity @s[y_rotation={yaw}] run summon minecraft:item_frame ~ {under} ~ {{block_pos:[0,0,0],Tags:[\"arnis.dot\"],Invisible:1b,Fixed:1b,Facing:{facing}b,Item:{{id:\"minecraft:filled_map\",count:1,components:{{\"minecraft:map_id\":$(id)}}}}}}\n")
            })
            .collect(),
    ));
    out.extend(
        near_files()
            .into_iter()
            .map(|(name, text)| function(name, text)),
    );
    out
}

/// The line above the hotbar while the map is in a hand: the three nearest players.
fn near_files() -> Vec<(&'static str, String)> {
    let s = |name: &str| format!("{name} arnis.map");
    let op = |a: &str, op: &str, b: &str| {
        format!("scoreboard players operation {a} arnis.map {op} {b} arnis.map\n")
    };
    let word = |test: String, w: &str| {
        format!("execute {test}run data modify storage {PACK}:at w set value \"{w}\"\n")
    };
    let ew = format!("if score {} < {} ", s("#az2"), s("#ax"));
    let diagonal = format!(
        "unless score {} < {} unless score {} < {} ",
        s("#az2"),
        s("#ax"),
        s("#ax2"),
        s("#az")
    );
    let at = |v: &str, range: &str| format!("if score {} matches {range} ", s(v));

    let mut one = format!("scoreboard players add {} 1\n", s("#k"));
    for (pos, d, a, mine) in [(0, "#dx", "#ax", "#mx"), (2, "#dz", "#az", "#mz")] {
        one += &format!(
            "execute store result score {} run data get entity @s Pos[{pos}]\n",
            s(d)
        );
        one += &op(d, "-=", mine);
        one += &op(a, "=", d);
        one += &format!(
            "execute {}run scoreboard players operation {} *= {}\n",
            at(a, "..-1"),
            s(a),
            s("#-1")
        );
    }
    // The distance, by Newton's method from the sum of the two sides.
    one += &op("#d", "=", "#ax");
    one += &op("#d", "+=", "#az");
    one += &op("#n", "=", "#ax");
    one += &op("#n", "*=", "#ax");
    one += &op("#t", "=", "#az");
    one += &op("#t", "*=", "#az");
    one += &op("#n", "+=", "#t");
    for _ in 0..4 {
        one += &format!("execute {}run function {PACK}:root\n", at("#d", "1.."));
    }
    one += &op("#az2", "=", "#az");
    one += &op("#az2", "+=", "#az");
    one += &op("#ax2", "=", "#ax");
    one += &op("#ax2", "+=", "#ax");
    one += &word(String::new(), "north");
    one += &word(at("#dz", "1.."), "south");
    one += &word(format!("{ew}{}", at("#dx", "1..")), "east");
    one += &word(format!("{ew}{}", at("#dx", "..-1")), "west");
    for (x, z, w) in [
        ("1..", "..-1", "north-east"),
        ("..-1", "..-1", "north-west"),
        ("1..", "1..", "south-east"),
        ("..-1", "1..", "south-west"),
    ] {
        one += &word(format!("{diagonal}{}{}", at("#dx", x), at("#dz", z)), w);
    }
    for k in 1..=3 {
        let when = at("#k", &k.to_string());
        one += &format!(
            "execute {when}run tag @s add arnis.n{k}\n\
             execute {when}run scoreboard players operation {} = {}\n\
             execute {when}run data modify storage {PACK}:at w{k} set from storage {PACK}:at w\n",
            s(&format!("#d{k}")),
            s("#d")
        );
    }

    let mut root = op("#q", "=", "#n");
    root += &op("#q", "/=", "#d");
    root += &op("#d", "+=", "#q");
    root += &op("#d", "/=", "#2");

    let mut near = String::new();
    for (pos, v) in [(0, "#mx"), (2, "#mz")] {
        near += &format!(
            "execute store result score {} run data get entity @s Pos[{pos}]\n",
            s(v)
        );
    }
    near += &format!(
        "tag @s add arnis.me\n\
         scoreboard players set {} 0\n\
         execute as @a[tag=!arnis.me,gamemode=!spectator,distance=0..,sort=nearest,limit=3] run function {PACK}:one\n",
        s("#k")
    );
    let entry = |k: i32| {
        format!(
            "{{\"selector\":\"@a[tag=arnis.n{k},limit=1]\"}},\", \",{{\"score\":{{\"name\":\"#d{k}\",\"objective\":\"arnis.map\"}}}},\" blocks \",{{\"nbt\":\"w{k}\",\"storage\":\"{PACK}:at\",\"interpret\":true}}"
        )
    };
    for count in 1..=3 {
        let line = (1..=count)
            .map(entry)
            .collect::<Vec<_>>()
            .join(",\"  |  \",");
        near += &format!(
            "execute {}run title @s actionbar [\"\",{line}]\n",
            at("#k", &count.to_string())
        );
    }
    near += "tag @s remove arnis.me\ntag @a remove arnis.n1\ntag @a remove arnis.n2\ntag @a remove arnis.n3\n";
    vec![("near", near), ("one", one), ("root", root)]
}

/// The wall's load lines, tick lines and files.
fn wall_files(
    layout: &Layout,
    at: &Spot,
    first_map: i32,
) -> (String, String, Vec<(String, String)>) {
    let Layout {
        side,
        cols,
        rows,
        x0,
        z0,
    } = *layout;
    let Spot { x, z, floor } = *at;
    let (bottom, top, face) = (floor + 1, floor + rows, z - 1);
    let score = |name: &str| format!("{name} arnis.map");
    let call = |f: &str| format!("function {PACK}:{f}");

    // The wall and its frames, once, when the game first has the ground loaded. A column's
    // map is seen from the south-facing side, so the west map is at the high end of x.
    let mut setup = format!(
        "fill {x} {floor} {z} {} {top} {z} minecraft:smooth_stone\n\
         fill {x} {bottom} {} {} {top} {face} minecraft:air\n\
         fill {left} {floor} {z} {left} {top} {z} minecraft:stripped_dark_oak_log\n\
         fill {right} {floor} {z} {right} {top} {z} minecraft:stripped_dark_oak_log\n\
         fill {left} {cap} {z} {right} {cap} {z} minecraft:dark_oak_slab\n",
        x + cols - 1,
        z - FRONT,
        x + cols - 1,
        left = x - 1,
        right = x + cols,
        cap = top + 1,
    );
    for r in 0..rows {
        for c in 0..cols {
            let end = match c {
                0 => ",\"arnis.west\"",
                c if c == cols - 1 => ",\"arnis.east\"",
                _ => "",
            };
            let end = if cols == 1 {
                ",\"arnis.west\",\"arnis.east\""
            } else {
                end
            };
            let (fx, fy) = (x + cols - 1 - c, top - r);
            // The game reads an entity before the command moves it, at 0 0 0: a block_pos there is
            // the one it accepts without logging an error, and the move sets the real one.
            setup.push_str(&format!(
                "summon minecraft:item_frame {fx} {fy} {face} {{block_pos:[0,0,0],Facing:2b,Fixed:1b,Invisible:1b,Tags:[\"arnis.wall\"{end}],Item:{{id:\"minecraft:filled_map\",count:1,components:{{\"minecraft:map_id\":{}}}}}}}\n",
                first_map + r * cols + c
            ));
        }
    }
    setup.push_str(&format!("scoreboard players set {} 1\n", score("#built")));

    let consts = [("#1000", 1000), ("#side", side), ("#x0", x0), ("#z0", z0)];
    let load = format!(
        "scoreboard objectives add arnis.pid dummy\n{}",
        consts
            .iter()
            .map(|(n, v)| format!("scoreboard players set {} {v}\n", score(n)))
            .collect::<String>()
    );
    // Both ends of the wall must be there, so heads are never made for entities not yet loaded.
    let tick = format!(
        "execute unless score {built} matches 1 if loaded {x} {bottom} {face} if loaded {east} {bottom} {face} run {}\n\
         scoreboard players add {t} 1\n\
         execute if score {t} matches 5.. if entity @e[type=item_frame,tag=arnis.west] if entity @e[type=item_frame,tag=arnis.east] run {}\n",
        call("setup"),
        call("update"),
        built = score("#built"),
        t = score("#t"),
        east = x + cols - 1,
    );
    let update = format!(
        "scoreboard players set {} 0\n\
         tag @e[type=item_display,tag=arnis.head] add arnis.stale\n\
         tag @e[type=text_display,tag=arnis.name] add arnis.stale\n\
         execute as @a[gamemode=!spectator,x={x0},y=-2048,z={z0},dx={},dy=4096,dz={}] at @s if dimension minecraft:overworld run {}\n\
         kill @e[type=item_display,tag=arnis.stale]\n\
         kill @e[type=text_display,tag=arnis.stale]\n",
        score("#t"),
        cols * side - 1,
        rows * side - 1,
        call("player")
    );
    // Across: the player's blocks from the west edge in thousandths of a wall block, held to
    // the wall, taken from its west end (the high x). Down the same from the top.
    let axis = |pos: usize, origin: &str, from: i32, sign: &str, low: i32, high: i32, out: &str| {
        let v = score("#v");
        let w = score("#w");
        format!(
            "execute store result score {v} run data get entity @s Pos[{pos}]\n\
             scoreboard players operation {v} -= {origin}\n\
             scoreboard players operation {v} *= {thousand}\n\
             scoreboard players operation {v} /= {side}\n\
             scoreboard players set {w} {from}\n\
             scoreboard players operation {w} {sign} {v}\n\
             execute if score {w} matches ..{} run scoreboard players set {w} {low}\n\
             execute if score {w} matches {}.. run scoreboard players set {w} {high}\n\
             execute store result storage {PACK}:at {out} double 0.001 run scoreboard players get {w}\n",
            low - 1,
            high + 1,
            origin = score(origin),
            thousand = score("#1000"),
            side = score("#side"),
        )
    };
    let across = axis(
        0,
        "#x0",
        (x + cols) * 1000,
        "-=",
        x * 1000 + 200,
        (x + cols) * 1000 - 200,
        "x",
    );
    let down = axis(
        2,
        "#z0",
        (top + 1) * 1000,
        "-=",
        bottom * 1000 + 50,
        (top + 1) * 1000 - 450,
        "y",
    );
    let pid = score("#cur").replace("arnis.map", "arnis.pid");
    let next = score("#next").replace("arnis.map", "arnis.pid");
    // One head and one name stay per player; extras and those of players who left are killed.
    let keep = |of: &str, kind: &str| {
        format!(
            "execute as @e[type={of},tag={kind}] if score @s arnis.pid = {pid} run tag @s add arnis.mine\n\
             execute as @e[type={of},tag=arnis.mine,limit=1] run {}\n\
             tag @e[type={of},tag=arnis.mine] remove arnis.mine\n",
            call("move")
        )
    };
    let player = format!(
        "execute unless score @s arnis.pid matches 1.. store result score @s arnis.pid run scoreboard players add {next} 1\n\
         scoreboard players operation {pid} = @s arnis.pid\n\
         {across}{down}\
         tag @s add arnis.me\n\
         execute as @e[type=item_display,tag=arnis.head] if score @s arnis.pid = {pid} run tag @s add arnis.mine\n\
         execute unless entity @e[type=item_display,tag=arnis.mine] run {}\n\
         tag @e[type=item_display,tag=arnis.mine] remove arnis.mine\n\
         {}{}\
         tag @s remove arnis.me\n",
        call("new"),
        keep("item_display", "arnis.head"),
        keep("text_display", "arnis.name"),
    );
    let mv = format!(
        "tag @s remove arnis.stale\n\
         data modify entity @s Pos[0] set from storage {PACK}:at x\n\
         data modify entity @s Pos[1] set from storage {PACK}:at y\n"
    );
    let place = format!("{}.5 {bottom} {}", x + cols / 2, f64::from(z) - 0.15);
    let shape = |lift: f64, scale: f64| {
        format!("transformation:{{left_rotation:[0f,0f,0f,1f],right_rotation:[0f,0f,0f,1f],translation:[0f,{lift}f,0f],scale:[{scale}f,{scale}f,{scale}f]}}")
    };
    // `text` is a component in SNBT from 1.21.5 and a JSON string before.
    let new = |name: &str| {
        format!(
            "summon minecraft:item_display {place} {{Tags:[\"arnis.mark\",\"arnis.head\",\"arnis.new\"],Rotation:[0f,0f],item_display:\"head\",teleport_duration:5,{}}}\n\
             summon minecraft:text_display {place} {{Tags:[\"arnis.mark\",\"arnis.name\",\"arnis.new\"],Rotation:[180f,0f],teleport_duration:5,text:{name},{}}}\n\
             scoreboard players operation @e[tag=arnis.new] arnis.pid = {pid}\n\
             loot replace entity @e[tag=arnis.new,tag=arnis.head,limit=1] contents loot {PACK}:head\n\
             tag @e[tag=arnis.new] remove arnis.new\n",
            shape(0.1, 0.35),
            shape(0.22, 0.45),
        )
    };
    let selector = "@a[tag=arnis.me,limit=1]";
    let head = serde_json::json!({ "pools": [{ "rolls": 1, "entries": [{
        "type": "minecraft:item", "name": "minecraft:player_head",
        "functions": [{ "function": "minecraft:fill_player_head", "entity": "this" }],
    }]}]});
    let function =
        |name: &str, text: String| (format!("data/{PACK}/function/{name}.mcfunction"), text);
    let files = vec![
        (
            format!("data/{PACK}/loot_table/head.json"),
            head.to_string(),
        ),
        function("setup", setup),
        function("update", update),
        function("player", player),
        function("move", mv),
        function("new", new(&format!("'{{\"selector\":\"{selector}\"}}'"))),
        (
            format!("ov71/data/{PACK}/function/new.mcfunction"),
            new(&format!("{{selector:\"{selector}\"}}")),
        ),
    ];
    (load, tick, files)
}

fn files(built: &Built, markers: &[(i32, i32, &str)]) -> Vec<(String, String)> {
    let mut load = "scoreboard objectives add arnis.map dummy\n".to_string();
    let mut tick = String::new();
    let mut out = Vec::new();
    if let Some((layout, at, first)) = &built.wall {
        let (l, t, files) = wall_files(layout, at, *first);
        load += &l;
        tick += &t;
        out.extend(files);
    }
    if let Some((grid, first)) = &built.carried {
        load += "scoreboard objectives add arnis_map trigger\nscoreboard objectives add arnis.tile dummy\n";
        for (name, v) in [
            ("#nx", grid.nx),
            ("#step", grid.step),
            ("#2", 2),
            ("#-1", -1),
        ] {
            load += &format!("scoreboard players set {name} arnis.map {v}\n");
        }
        // The map moves on once a second; a map out of a chest is put right within ten.
        tick += &format!(
            "scoreboard players enable @a arnis_map\n\
             execute as @a[tag=!arnis.has_map] run function {PACK}:give\n\
             execute as @a[scores={{arnis_map=1..}}] run function {PACK}:again\n\
             scoreboard players add #h arnis.map 1\n\
             execute if score #h arnis.map matches 20.. run function {PACK}:held\n\
             scoreboard players add #r arnis.map 1\n\
             execute if score #r arnis.map matches 200.. run scoreboard players set @a arnis.tile -1\n\
             execute if score #r arnis.map matches 200.. run scoreboard players set #r arnis.map 0\n"
        );
        out.extend(carried_files(grid, *first, markers));
    }
    // After 26.2 item modifiers and loot functions say "type" where they said "function".
    let renamed: Vec<(String, String)> = out
        .iter()
        .filter(|(path, _)| path.ends_with("/put.mcfunction") || path.ends_with("/head.json"))
        .map(|(path, text)| {
            let text = text
                .replace(
                    "{function:\"minecraft:set_components\"",
                    "{type:\"minecraft:set_components\"",
                )
                .replace("\"function\":", "\"type\":");
            (format!("ov108/{path}"), text)
        })
        .collect();
    out.extend(renamed);
    let meta = serde_json::json!({
        "pack": {
            "description": "Arnis live map",
            "pack_format": 61,
            "supported_formats": { "min_inclusive": 61, "max_inclusive": 999 },
            "min_format": [61, 0],
            "max_format": [999, 0],
        },
        "overlays": { "entries": [{
            "formats": { "min_inclusive": 71, "max_inclusive": 999 },
            "min_format": [71, 0],
            "max_format": [999, 0],
            "directory": "ov71",
        }, {
            "formats": { "min_inclusive": 108, "max_inclusive": 999 },
            "min_format": [108, 0],
            "max_format": [999, 0],
            "directory": "ov108",
        }]},
    });
    let tag = |name: &str| {
        (
            format!("data/minecraft/tags/function/{name}.json"),
            serde_json::json!({ "values": [format!("{PACK}:{name}")] }).to_string(),
        )
    };
    out.extend([
        ("pack.mcmeta".into(), meta.to_string()),
        (format!("data/{PACK}/function/load.mcfunction"), load),
        (format!("data/{PACK}/function/tick.mcfunction"), tick),
        tag("load"),
        tag("tick"),
    ]);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn area(x0: i32, z0: i32, x1: i32, z1: i32) -> XZBBox {
        XZBBox::rect_from_min_max(x0, z0, x1, z1).unwrap()
    }

    #[test]
    fn the_steady_map_keeps_its_tint_until_26_3() {
        let dir = tempfile::tempdir().unwrap();
        steady_hand(dir.path()).unwrap();
        let file = std::fs::File::open(dir.path().join("resources.zip")).unwrap();
        let mut zip = zip::ZipArchive::new(file).unwrap();
        let mut read = |name: &str| std::io::read_to_string(zip.by_name(name).unwrap()).unwrap();
        let older = read("ov46/assets/minecraft/items/filled_map.json");
        let newer = read("ov97/assets/minecraft/items/filled_map.json");
        assert!(older.contains("map_color") && !newer.contains("map_color"));
        assert!(older.contains("\"hand_animation_on_swap\":false"));
        assert!(newer.contains("\"hand_animation_on_swap\":false"));
        let meta = read("pack.mcmeta");
        assert_eq!(meta.matches("\"formats\"").count(), 2, "{meta}");
    }

    #[test]
    fn wall_is_whole_maps_inside_the_area() {
        for (bw, bh) in [(60, 60), (483, 445), (440, 440), (2000, 300), (9000, 9000)] {
            let l = layout(&area(-7, -7, bw - 8, bh - 8), MOST, (-3, -3));
            assert!(
                l.cols <= MOST && l.rows <= MOST && l.cols >= 1 && l.rows >= 1,
                "{l:?}"
            );
            assert!(
                l.x0 >= -7 && l.x0 + l.cols * l.side <= bw - 7,
                "{bw}: {l:?}"
            );
            assert!(
                l.z0 >= -7 && l.z0 + l.rows * l.side <= bh - 7,
                "{bh}: {l:?}"
            );
            // The start, at a corner of the area, is on the wall.
            assert!(l.x0 <= -3 && l.z0 <= -3, "{l:?}");
        }
    }

    #[test]
    fn the_wall_takes_only_free_level_ground() {
        // A street west of x = 20, a house from x = 30, open ground between.
        let open = |x: i32, _: i32| (20..30).contains(&x).then_some(64);
        let at = spot(4, (10, 10), open).unwrap();
        assert!(at.x > 20 && at.x + 4 < 30 && at.floor == 64, "{at:?}");
        assert_eq!(
            spot(4, (10, 10), |x, _| Some(x)),
            None,
            "a slope is no place"
        );
    }

    #[test]
    fn carried_maps_keep_the_holder_near_the_middle() {
        let g = grid(&area(0, 0, 439, 439), (10, 10));
        assert_eq!((g.bpp, g.step, g.nx, g.nz, g.x0), (2, 32, 15, 15, 0));
        assert!(g.x0 + (g.nx - 1) * g.step + g.step / 2 >= 439);
        // 4 km: further apart. 40 km: around the start only, inside the area.
        let g = grid(&area(0, 0, 3999, 3999), (0, 0));
        assert!(g.nx * g.nz <= MOST_CARRIED && g.step > 32, "{g:?}");
        let g = grid(&area(0, 0, 39_999, 999), (39_990, 10));
        assert!(
            g.nx <= 64 && g.x0 + (g.nx - 1) * g.step <= 40_100 && g.x0 > 30_000,
            "{g:?}"
        );
    }

    #[test]
    fn a_carried_map_stays_in_its_slot() {
        let built = Built {
            wall: None,
            carried: Some((grid(&area(0, 0, 439, 439), (0, 0)), 1_000_020)),
        };
        let out = files(&built, &[(5, 6, "red_marker"); 20]);
        let text = |path: &str| out.iter().find(|f| f.0 == path).unwrap().1.clone();
        assert_eq!(
            text("data/arnis_map/function/put.mcfunction")
                .lines()
                .count(),
            42
        );
        assert!(!text("data/arnis_map/function/put.mcfunction").contains("item replace"));
        assert!(text("ov108/data/arnis_map/function/put.mcfunction")
            .contains("{type:\"minecraft:set_components\""));
        assert_eq!(
            text("data/arnis_map/function/give.mcfunction")
                .matches("red_marker")
                .count(),
            MARKERS
        );
        // The host of a new world changes maps at every step, a guest at every second one.
        assert!(text("data/arnis_map/function/tile.mcfunction").contains("tag=arnis.host"));
        assert!(text("data/arnis_map/function/give.mcfunction").contains("tag @s add arnis.host"));
        assert!(text("data/arnis_map/function/held.mcfunction")
            .starts_with("scoreboard players set #h arnis.map 0\nkill"));
    }

    #[test]
    fn the_pack_keeps_one_head_and_one_name_a_player() {
        let l = layout(&area(0, 0, 511, 511), MOST, (255, 255));
        let built = Built {
            wall: Some((
                l,
                Spot {
                    x: 10,
                    z: 20,
                    floor: 64,
                },
                1_000_005,
            )),
            carried: None,
        };
        let out = files(&built, &[]);
        let text = |path: &str| out.iter().find(|f| f.0 == path).unwrap().1.clone();
        assert_eq!(
            text("data/arnis_map/function/setup.mcfunction")
                .matches("summon")
                .count(),
            16
        );
        // The west map (the first id) hangs at the high end of x.
        assert!(text("data/arnis_map/function/setup.mcfunction").contains("item_frame 13 68 19"));
        let tick = text("data/arnis_map/function/tick.mcfunction");
        assert!(tick.contains("tag=arnis.west") && tick.contains("tag=arnis.east"));
        assert!(text("data/arnis_map/function/player.mcfunction")
            .contains("type=item_display,tag=arnis.mine,limit=1"));
        assert!(
            text("data/arnis_map/function/update.mcfunction").contains("gamemode=!spectator,x=")
        );
    }
}
