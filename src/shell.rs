//! The pack a Java shell world (`--crust`) carries: whoever gets under the bedrock floor is put
//! back on top. A data pack cannot read the floor grid, so it looks at the blocks: a player is under
//! the world when there is bedrock over them (their column or one close by) and none below them.

use std::path::Path;

const PACK: &str = "arnis_shell";
const LINE: &str = "You went under the world. Back on top.";
/// Columns asked for the bedrock overhead: the player's own, and the rims of a hole broken in the floor.
const ABOVE: [(i32, i32); 9] = [
    (0, 0),
    (1, 0),
    (-1, 0),
    (0, 1),
    (0, -1),
    (4, 0),
    (-4, 0),
    (0, 4),
    (0, -4),
];

/// Writes the pack for a floor `crust` under the land with `bedrock` solid layers, in a world of
/// `height` blocks.
pub fn write(world: &Path, crust: i32, bedrock: i32, height: i32) -> Result<(), String> {
    let root = world.join("datapacks").join(PACK);
    let io = |e: std::io::Error| format!("{}: {e}", root.display());
    let data_version = crate::world_utils::level_data_version(world).unwrap_or(4189);
    for (path, text) in files(crust, bedrock, height, data_version) {
        let dest = root.join(path);
        std::fs::create_dir_all(dest.parent().unwrap_or(&root)).map_err(io)?;
        std::fs::write(dest, text).map_err(io)?;
    }
    crate::world_utils::enable_datapack_in_level_dat(world, PACK)
}

fn files(crust: i32, bedrock: i32, height: i32, data_version: i32) -> Vec<(String, String)> {
    // A scan in steps thinner than the solid floor cannot pass through it.
    let step = (bedrock - 1).clamp(1, 4);
    let steps = height / step + 1;
    // Under `surface - depth` the exact test runs. Caves stay 8 over the floor, so they stay above it.
    let depth = (crust - 2).max(1);
    let score = |name: &str| format!("{name} arnis.void");
    let (n, below, above, ok) = (score("#n"), score("#below"), score("#above"), score("#ok"));
    let call = |f: &str| format!("function {PACK}:{f}");
    let scan = |found: &str, dy: i32, name: &str| {
        format!(
            "execute if block ~ ~ ~ minecraft:bedrock run scoreboard players set {found} 1\n\
             scoreboard players remove {n} 1\n\
             execute if score {found} matches 0 if score {n} matches 1.. positioned ~ ~{dy} ~ run {}\n",
            call(name)
        )
    };

    let tick = format!(
        "execute as @a[gamemode=!spectator] at @s if dimension minecraft:overworld positioned over world_surface \
         positioned ~-0.5 ~-{} ~-0.5 if entity @s[dx=0,dy={height},dz=0] at @s run {}\n",
        height + depth + 1,
        call("deep")
    );
    let deep = format!(
        "scoreboard players set {below} 0\nscoreboard players set {above} 0\n\
         scoreboard players set {n} {steps}\n{}\n\
         execute if score {below} matches 0 run {}\n\
         execute if score {above} matches 1 run {}\n",
        call("down"),
        call("over"),
        call("rescue")
    );
    let over: String = ABOVE
        .iter()
        .map(|(dx, dz)| {
            format!(
                "scoreboard players set {n} {steps}\n\
                 execute if score {above} matches 0 positioned ~{dx} ~ ~{dz} run {}\n",
                call("up")
            )
        })
        .collect();
    // Blocks put under the floor before the player was moved: only cells with no bedrock below
    // and bedrock over them, where nothing was ever generated.
    let mut clean = String::new();
    for dy in -3..=2 {
        for dz in -1..=1 {
            for dx in -1..=1 {
                clean.push_str(&format!(
                    "execute positioned ~{dx} ~{dy} ~{dz} unless block ~ ~ ~ #{PACK}:air \
                     unless block ~ ~ ~ minecraft:bedrock run {}\n",
                    call("cell")
                ));
            }
        }
    }
    let cell = format!(
        "scoreboard players set {below} 0\nscoreboard players set {above} 0\n\
         scoreboard players set {n} {steps}\n{}\n\
         execute if score {below} matches 0 run {}\n\
         execute if score {above} matches 1 run setblock ~ ~ ~ minecraft:air\n",
        call("down"),
        call("over")
    );
    // The top of the column, or the nearest column that has one.
    let spread: String = [8, 32, 128]
        .iter()
        .map(|r| format!("execute if score {ok} matches 0 store success score {ok} run spreadplayers ~ ~ 0 {r} false @s\n"))
        .collect();
    let rescue = format!(
        "{}\n\
         execute on vehicle run tag @s add arnis.veh\n\
         ride @s dismount\n\
         effect give @s minecraft:slow_falling 2 0 true\n\
         scoreboard players set {ok} 0\n\
         execute positioned over motion_blocking_no_leaves unless block ~ ~-1 ~ #{PACK}:no_top \
         store success score {ok} run tp @s ~ ~ ~\n\
         {spread}\
         execute if score {ok} matches 0 positioned over motion_blocking_no_leaves run tp @s ~ ~ ~\n\
         execute at @s run tp @e[tag=arnis.veh] ~ ~ ~\n\
         tag @e[tag=arnis.veh] remove arnis.veh\n\
         title @s actionbar {{\"text\":\"{LINE}\"}}\n",
        call("clean")
    );

    let (fdir, tdir) = if data_version >= 3953 {
        ("function", "block")
    } else {
        ("functions", "blocks")
    };
    let base = match data_version {
        ..3837 => 15,
        3837..3953 => 41,
        _ => 48,
    };
    let meta = serde_json::json!({ "pack": {
        "description": "Arnis shell world",
        "pack_format": base,
        "supported_formats": { "min_inclusive": base, "max_inclusive": 999 },
        "min_format": [base, 0],
        "max_format": [999, 0],
    }});
    let function =
        |name: &str, text: String| (format!("data/{PACK}/{fdir}/{name}.mcfunction"), text);
    let tag = |path: String, values: serde_json::Value| {
        (path, serde_json::json!({ "values": values }).to_string())
    };
    let air = ["minecraft:air", "minecraft:cave_air", "minecraft:void_air"];
    let mut no_top = air.to_vec();
    no_top.extend(["minecraft:water", "minecraft:lava"]);
    vec![
        ("pack.mcmeta".into(), meta.to_string()),
        function(
            "load",
            "scoreboard objectives add arnis.void dummy\n".into(),
        ),
        function("tick", tick),
        function("deep", deep),
        function("down", scan(&below, -step, "down")),
        function("up", scan(&above, step, "up")),
        function("over", over),
        function("rescue", rescue),
        function("clean", clean),
        function("cell", cell),
        tag(
            format!("data/{PACK}/tags/{tdir}/air.json"),
            serde_json::json!(air),
        ),
        tag(
            format!("data/{PACK}/tags/{tdir}/no_top.json"),
            serde_json::json!(no_top),
        ),
        tag(
            format!("data/minecraft/tags/{fdir}/load.json"),
            serde_json::json!([format!("{PACK}:load")]),
        ),
        tag(
            format!("data/minecraft/tags/{fdir}/tick.json"),
            serde_json::json!([format!("{PACK}:tick")]),
        ),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_guard_follows_the_world_and_never_passes_through_its_floor() {
        let file = |bedrock, height, version, path: &str| {
            files(64, bedrock, height, version)
                .into_iter()
                .find(|f| f.0 == path)
                .unwrap()
                .1
        };
        // A tall world: the height and the scan come from the world, not from 384.
        assert!(
            file(5, 4064, 4189, "data/arnis_shell/function/tick.mcfunction")
                .contains("~-4127 ~-0.5 if entity @s[dx=0,dy=4064,")
        );
        assert!(
            file(5, 4064, 4189, "data/arnis_shell/function/deep.mcfunction")
                .contains("#n arnis.void 1017")
        );
        // Steps thinner than the bedrock.
        assert!(
            file(5, 384, 4189, "data/arnis_shell/function/down.mcfunction").contains("~ ~-4 ~")
        );
        assert!(
            file(2, 384, 4189, "data/arnis_shell/function/down.mcfunction").contains("~ ~-1 ~")
        );
        assert!(
            file(5, 384, 3700, "data/arnis_shell/functions/tick.mcfunction")
                .contains("arnis_shell:deep")
        );
    }
}
