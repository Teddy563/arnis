//! Mini worlds: the cold biomes of the green north and the heights, too warm to snow. A flat world
//! counts its sea at -63, so vanilla taiga would snow on all our land. The pack's biome files are
//! our own, written from plain facts (temperature, colours, which animals live there), so a world
//! can be given away with them. One overlay per game format; other games keep their own biomes.

use serde_json::{json, Map, Value};
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};

/// Warm enough for the whole build height (no snow below Y 394 in a flat world).
const WARM: f64 = 0.7;

/// Data pack formats of the games the biomes are written for: 26.2 and 26.3.
const FORMATS: [(u32, &str); 2] = [(107, "v262"), (121, "v263")];

struct Biome {
    name: &'static str,
    downfall: f64,
    /// Grass, leaves, dry leaves: what the game gives the biome at its own temperature.
    colours: [&'static str; 3],
    water: &'static str,
    sky: &'static str,
    music: Option<&'static str>,
    /// What bone meal raises.
    flowers: &'static [&'static str],
    creatures: &'static [Spawn],
    /// Zombie and zombie villager weights.
    zombies: (u32, u32),
}

/// Mob, fewest, most, weight.
type Spawn = (&'static str, u32, u32, u32);

const TAIGA_ANIMALS: [Spawn; 7] = [
    ("sheep", 4, 4, 12),
    ("pig", 4, 4, 10),
    ("chicken", 4, 4, 10),
    ("cow", 4, 4, 8),
    ("wolf", 4, 4, 8),
    ("rabbit", 2, 3, 4),
    ("fox", 2, 4, 8),
];

const TAIGA: Biome = Biome {
    name: "taiga",
    downfall: 0.8,
    colours: ["#86b783", "#68a464", "#9a764f"],
    water: "#3f76e4",
    sky: "#7da3ff",
    music: None,
    flowers: &["flower_default"],
    creatures: &TAIGA_ANIMALS,
    zombies: (95, 5),
};

const BIOMES: [Biome; 4] = [
    TAIGA,
    Biome {
        name: "old_growth_pine_taiga",
        colours: ["#86b87f", "#68a55f", "#9c754d"],
        sky: "#7ca3ff",
        music: Some("music.overworld.old_growth_taiga"),
        zombies: (100, 25),
        ..TAIGA
    },
    Biome {
        name: "meadow",
        colours: ["#83bb6d", "#64a948", "#a17148"],
        water: "#0e4ecf",
        sky: "#7ba4ff",
        music: Some("music.overworld.meadow"),
        flowers: &["flower_meadow", "wildflowers_meadow"],
        creatures: &[("donkey", 1, 2, 1), ("rabbit", 2, 6, 2), ("sheep", 2, 4, 2)],
        ..TAIGA
    },
    Biome {
        name: "stony_shore",
        downfall: 0.3,
        colours: ["#8ab689", "#6da36b", "#967753"],
        sky: "#7da2ff",
        creatures: &[],
        ..TAIGA
    },
];

/// The biome's file in the format of 26.3 (`new`) or 26.2.
fn file(b: &Biome, new: bool) -> Value {
    let id = |n: &str| format!("minecraft:{n}");
    let entry = |&(mob, lo, hi, weight): &Spawn| {
        if !new {
            return json!({"type": id(mob), "minCount": lo, "maxCount": hi, "weight": weight});
        }
        let count = if lo == hi {
            json!(lo)
        } else {
            json!({"type": "minecraft:uniform", "min_inclusive": lo, "max_inclusive": hi})
        };
        json!({"type": id(mob), "count": count, "weight": weight})
    };
    let list = |l: &[Spawn]| Value::Array(l.iter().map(entry).collect());
    let monsters = [
        ("spider", 4, 4, 100),
        ("zombie", 4, 4, b.zombies.0),
        ("zombie_villager", 1, 1, b.zombies.1),
        ("skeleton", 4, 4, 100),
        ("creeper", 4, 4, 100),
        ("slime", 4, 4, 100),
        ("enderman", 1, 4, 10),
        ("witch", 1, 1, 5),
    ];
    let mut spawns = Map::new();
    spawns.insert("ambient".into(), list(&[("bat", 8, 8, 10)]));
    spawns.insert("creature".into(), list(b.creatures));
    spawns.insert("monster".into(), list(&monsters));
    let squid = [("glow_squid", 4, 6, 10)];
    spawns.insert("underground_water_creature".into(), list(&squid));
    let mut attributes = Map::new();
    attributes.insert("minecraft:visual/sky_color".into(), json!(b.sky));
    if let Some(sound) = b.music {
        attributes.insert(
            "minecraft:audio/background_music".into(),
            json!({"default": {"min_delay": 12000, "max_delay": 24000, "sound": id(sound)}}),
        );
    }
    // Only the flowers: the chunks are made already, nothing else is generated.
    let mut features = vec![Vec::new(); 10];
    features[9] = b.flowers.iter().map(|f| id(f)).collect();
    let mut v = json!({
        "has_precipitation": true,
        "temperature": WARM,
        "downfall": b.downfall,
        "effects": {
            "water_color": b.water,
            "grass_color": b.colours[0],
            "foliage_color": b.colours[1],
            "dry_foliage_color": b.colours[2],
        },
        "carvers": [],
        "features": features,
    });
    if new {
        attributes.insert(
            "minecraft:gameplay/natural_mob_spawns".into(),
            json!({"argument": {"spawn_costs": {}, "spawns_by_category": spawns}, "modifier": "overlay"}),
        );
    } else {
        v["spawners"] = Value::Object(spawns);
        v["spawn_costs"] = json!({});
    }
    v["attributes"] = Value::Object(attributes);
    v
}

fn mcmeta() -> Value {
    let min = |f: u32| json!([f, 0]);
    let max = |f: u32| json!([f, i32::MAX]);
    let entries: Vec<Value> = FORMATS
        .iter()
        .map(|&(f, dir)| json!({"directory": dir, "min_format": min(f), "max_format": max(f)}))
        .collect();
    json!({
        "pack": {
            "description": "Mini Earth: cold biomes without snow",
            "min_format": min(FORMATS[0].0),
            "max_format": max(FORMATS[1].0),
        },
        "overlays": {"entries": entries},
    })
}

static ON: AtomicBool = AtomicBool::new(false);

/// Set for a Mini world written for Java.
pub fn enable() {
    ON.store(true, Ordering::Relaxed);
}

/// Whether the world's pack keeps `name` from snowing, so it needs no stand-in.
pub fn keeps(name: &str) -> bool {
    ON.load(Ordering::Relaxed)
        && name
            .strip_prefix("minecraft:")
            .is_some_and(|n| BIOMES.iter().any(|b| b.name == n))
}

/// Writes the pack into `world`'s datapacks, in a Mini world.
pub fn install(world: &Path) -> Result<(), String> {
    if !ON.load(Ordering::Relaxed) {
        return Ok(());
    }
    let root = world.join("datapacks").join("arnis_mini");
    let put = |path: std::path::PathBuf, v: &Value| {
        std::fs::write(&path, v.to_string()).map_err(|e| format!("{}: {e}", path.display()))
    };
    for (format, dir) in FORMATS {
        let biomes = root.join(dir).join("data/minecraft/worldgen/biome");
        std::fs::create_dir_all(&biomes).map_err(|e| format!("{}: {e}", biomes.display()))?;
        for b in &BIOMES {
            let path = biomes.join(format!("{}.json", b.name));
            put(path, &file(b, format >= 121))?;
        }
    }
    put(root.join("pack.mcmeta"), &mcmeta())
}
