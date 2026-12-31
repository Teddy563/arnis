//! "Arnis Go": one list of places per Java world, the data pack that takes any player to them
//! with `/trigger arnis.go`, and the start book that lists them. `arnis_places.json` in the world
//! is the source of all of it (a server plugin may read it too); ids never change once given, so
//! a book handed out earlier still leads to the same place.

use crate::args::Args;
use crate::coordinate_system::cartesian::{XZBBox, XZPoint};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::BTreeMap;
use std::path::Path;

pub const PACK: &str = "arnis_go";
pub const PLACES_FILE: &str = "arnis_places.json";
/// Marks the pack as ours, so a folder of the same name made by someone else is left alone.
const PACK_TEXT: &str = "Arnis Go: /trigger arnis.go";
/// The group of the places the user saved on the map.
pub const MY_POINTS: &str = "My points";

/// Places on one page of the list.
const PAGE: usize = 20;
/// Up to this many places the list shows them all at once, without letters.
const FLAT: usize = 24;
/// Most names the book lists before it shows letters instead.
const BOOK_NAMES: usize = 100;
const BOOK_LINES: usize = 11;
/// Trigger values: 1 is the list, 100 * (letter + 1) + page a letter page, GO + id a place.
const GO: usize = 10_000;
/// Letters A to Z, then everything else, then the user's points.
const OTHER: usize = 26;
const POINTS: usize = 27;

#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
#[serde(default)]
pub struct Place {
    pub name: String,
    pub group: String,
    pub x: i32,
    pub z: i32,
    /// Ground height there; none when not known.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub y: Option<i32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub yaw: Option<f64>,
    /// `/function arnis:go/<command>`, for players with operator rights.
    pub command: String,
    /// No longer listed; its id stays taken.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub gone: bool,
}

/// Adds a Live tile's places to the world's list and pack; true when the list grew. In a city
/// without end every tile names its own districts, so a name is listed once there.
pub fn merge(world: &Path, mut places: Vec<Place>, once_by_name: bool) -> Result<bool, String> {
    let mut list = List::load(world);
    if once_by_name {
        places.retain(|p| list.places.iter().all(|old| old.name != p.name));
    }
    if places.is_empty() {
        return Ok(false);
    }
    let had = list.places.len();
    // Commands are only unique within the list that gave them.
    places.iter_mut().for_each(|p| p.command.clear());
    list.add(places, None);
    list.write(world)?;
    Ok(list.places.len() > had)
}

/// What the start book says about the world.
#[derive(Serialize, Deserialize, Clone, Debug, Default)]
#[serde(default)]
pub struct Book {
    pub title: String,
    /// "Real world", "Mini Earth 1:500" and so on.
    pub kind: String,
    pub about: Vec<String>,
    /// A second page under "The idea", for the invented city.
    #[serde(default)]
    pub idea: Option<String>,
    pub how: Vec<String>,
    pub credits: Vec<String>,
}

#[derive(Serialize, Deserialize, Clone, Debug, Default)]
#[serde(default)]
pub struct List {
    pub version: u32,
    /// None: players get no book.
    pub book: Option<Book>,
    /// The players carry a map (the live map's pack gives it).
    #[serde(default)]
    pub carried_map: bool,
    pub places: Vec<Place>,
}

impl List {
    pub fn load(world: &Path) -> Self {
        std::fs::read_to_string(world.join(PLACES_FILE))
            .ok()
            .and_then(|t| serde_json::from_str(&t).ok())
            .unwrap_or_default()
    }

    /// Adds places, keeping the ids of those already known. `replace` names a group whose
    /// places not among `new` are dropped from the list.
    pub fn add(&mut self, new: Vec<Place>, replace: Option<&str>) {
        if let Some(group) = replace {
            for p in self.places.iter_mut().filter(|p| p.group == group) {
                p.gone = true;
            }
        }
        for mut place in new {
            place.name = clean(&place.name);
            if place.name.is_empty() {
                continue;
            }
            // A place found again, as when an area is built twice or a point saved again.
            let known = self.places.iter_mut().find(|p| {
                p.name == place.name && (p.x - place.x).abs() <= 64 && (p.z - place.z).abs() <= 64
            });
            match known {
                Some(old) => {
                    place.command = std::mem::take(&mut old.command);
                    *old = place;
                }
                None => {
                    if place.command.is_empty() {
                        let mut used = self.places.iter().map(|p| p.command.clone()).collect();
                        place.command =
                            crate::points::slug(&place.name, self.places.len(), &mut used);
                    }
                    self.places.push(place);
                }
            }
        }
    }

    /// (id, place) of everything listed, by name.
    fn listed(&self) -> Vec<(usize, &Place)> {
        let mut out: Vec<_> = self
            .places
            .iter()
            .enumerate()
            .filter(|(_, p)| !p.gone)
            .collect();
        out.sort_by_cached_key(|(i, p)| (p.name.to_lowercase(), *i));
        out
    }

    /// Writes the list and the pack made from it into the world.
    pub fn write(&mut self, world: &Path) -> Result<(), String> {
        self.version = 1;
        let root = world.join("datapacks").join(PACK);
        let io = |e: std::io::Error| format!("{}: {e}", root.display());
        if root.exists() {
            let meta = std::fs::read_to_string(root.join("pack.mcmeta")).unwrap_or_default();
            if !meta.contains("Arnis Go") {
                return Err(format!(
                    "{} is not Arnis's own pack; it is left alone.",
                    root.display()
                ));
            }
            std::fs::remove_dir_all(&root).map_err(io)?;
        }
        let data_version = crate::world_utils::level_data_version(world).unwrap_or(4189);
        for (path, text) in files(self, data_version) {
            let dest = root.join(path);
            std::fs::create_dir_all(dest.parent().unwrap_or(&root)).map_err(io)?;
            std::fs::write(dest, text).map_err(io)?;
        }
        let text = serde_json::to_vec_pretty(self).map_err(|e| e.to_string())?;
        crate::world_utils::replace_file_atomically(&world.join(PLACES_FILE), &text)
            .map_err(|e| format!("{}: {e}", world.display()))
    }
}

/// A name as one line of plain text.
fn clean(name: &str) -> String {
    name.chars()
        .map(|c| if c.is_control() { ' ' } else { c })
        .collect::<String>()
        .trim()
        .chars()
        .take(48)
        .collect()
}

fn letter(name: &str) -> usize {
    let Some(first) = name.chars().next() else {
        return OTHER;
    };
    let plain = crate::points::slug(&first.to_string(), 0, &mut Default::default());
    match plain.bytes().next() {
        Some(c @ b'a'..=b'z') if !plain.starts_with("point_") => usize::from(c - b'a'),
        _ => OTHER,
    }
}

fn letter_name(i: usize) -> String {
    match i {
        OTHER => "#".into(),
        POINTS => MY_POINTS.into(),
        _ => char::from(b'A' + i as u8).to_string(),
    }
}

/// A line of text that runs `command` when clicked, in both spellings the game has used.
fn link(text: &str, command: &str) -> Value {
    json!({
        "text": text, "color": "blue", "underlined": true,
        "click_event": { "action": "run_command", "command": command },
        "clickEvent": { "action": "run_command", "value": command },
    })
}

fn go(value: usize) -> String {
    format!("/trigger arnis.go set {value}")
}

/// One page of the list: its trigger value, title and entries (label, value).
struct Menu {
    value: usize,
    title: String,
    entries: Vec<(String, usize)>,
}

fn menus(list: &List) -> Vec<Menu> {
    let listed = list.listed();
    let entry = |&(i, p): &(usize, &Place)| (p.name.clone(), GO + i);
    let mut out = Vec::new();
    if listed.len() <= FLAT {
        // Saved points first: the user looks for those.
        let (points, rest): (Vec<_>, Vec<_>) =
            listed.iter().partition(|(_, p)| p.group == MY_POINTS);
        out.push(Menu {
            value: 1,
            title: "Arnis places".into(),
            entries: points.iter().chain(&rest).map(&entry).collect(),
        });
        return out;
    }
    let mut groups: BTreeMap<usize, Vec<(String, usize)>> = BTreeMap::new();
    for p in &listed {
        groups.entry(letter(&p.1.name)).or_default().push(entry(p));
        if p.1.group == MY_POINTS {
            groups.entry(POINTS).or_default().push(entry(p));
        }
    }
    let mut root: Vec<(String, usize)> = groups
        .iter()
        .map(|(&i, v)| (format!("{} ({})", letter_name(i), v.len()), 100 * (i + 1)))
        .collect();
    if let Some(at) = groups.keys().position(|&i| i == POINTS) {
        let mine = root.remove(at);
        root.insert(0, mine);
    }
    out.push(Menu {
        value: 1,
        title: "Arnis places".into(),
        entries: root,
    });
    for (i, all) in groups {
        let pages = all.len().div_ceil(PAGE).min(100);
        for (page, chunk) in all.chunks(PAGE).take(pages).enumerate() {
            let value = 100 * (i + 1) + page;
            let mut entries = chunk.to_vec();
            if page + 1 < pages {
                entries.push(("Next page".into(), value + 1));
            }
            entries.push(("All letters".into(), 1));
            out.push(Menu {
                value,
                title: format!("{}, {} of {pages}", letter_name(i), page + 1),
                entries,
            });
        }
    }
    out
}

/// The list in chat, for versions without dialogs.
fn chat_menu(m: &Menu) -> String {
    let mut out = format!(
        "tellraw @s {}\n",
        json!({ "text": m.title, "color": "gold" })
    );
    if m.entries.is_empty() {
        out += "tellraw @s \"No places yet.\"\n";
    }
    for (label, value) in &m.entries {
        out += &format!("tellraw @s {}\n", link(label, &go(*value)));
    }
    out
}

/// The list as a dialog, 1.21.6 and later.
fn dialog_menu(m: &Menu) -> String {
    let actions: Vec<Value> = m
        .entries
        .iter()
        .map(|(label, value)| {
            json!({ "label": label, "action": { "type": "run_command", "command": go(*value)[1..] } })
        })
        .collect();
    if actions.is_empty() {
        return chat_menu(m);
    }
    let dialog = json!({
        "type": "minecraft:multi_action",
        "title": { "text": m.title },
        "actions": actions,
        "columns": 2,
        "exit_action": { "label": "Close" },
        "pause": false,
    });
    format!("dialog show @s {dialog}\n")
}

/// The pages of the start book, each a list of text components.
/// The lines a name takes in a book, which holds about 18 letters a line and breaks at spaces.
fn wrapped(name: &str) -> usize {
    const WIDE: usize = 18;
    let mut lines = 1;
    let mut at = 0;
    for word in name.split_whitespace() {
        let len = word.chars().count();
        if at > 0 && at + 1 + len > WIDE {
            lines += 1;
            at = 0;
        }
        at += len + usize::from(at > 0);
        lines += (at - 1) / WIDE;
        at = (at - 1) % WIDE + 1;
    }
    lines
}

fn book_pages(list: &List, book: &Book) -> Vec<Vec<Value>> {
    let line = |s: &str| json!({ "text": format!("{s}\n") });
    let bold = |s: &str| json!({ "text": format!("{s}\n"), "bold": true });
    let mut pages = vec![vec![bold(&book.title), line(""), line(&book.kind)]];
    let heading = if book.idea.is_some() {
        "This city"
    } else {
        "This world"
    };
    let mut about = vec![bold(heading)];
    about.extend(book.about.iter().map(|s| line(&format!("{s}\n"))));
    pages.push(about);
    if let Some(idea) = &book.idea {
        pages.push(vec![bold("The idea"), line(idea)]);
    }

    let listed = list.listed();
    let clicked =
        |&(i, p): &(usize, &Place)| ([link(&p.name, &go(GO + i)), line("")], wrapped(&p.name));
    // A line under the heading of the first page says what a click does. A long name takes
    // two lines or more, so a page is filled by lines.
    let mut add = |title: &str, hint: &str, rows: Vec<([Value; 2], usize)>| {
        let mut page = vec![bold(title), line(&format!("{hint}\n"))];
        let mut used = 3;
        let mut empty = true;
        for (row, lines) in rows {
            if !empty && used + lines > BOOK_LINES {
                pages.push(std::mem::replace(&mut page, vec![bold(title)]));
                used = 0;
            }
            page.extend(row);
            used += lines;
            empty = false;
        }
        if !empty {
            pages.push(page);
        }
    };
    let (mine, rest): (Vec<_>, Vec<_>) = listed.iter().partition(|(_, p)| p.group == MY_POINTS);
    add(
        MY_POINTS,
        "The points you set in Arnis. Click one to go there.",
        mine.iter().take(BOOK_NAMES).map(&clicked).collect(),
    );
    if rest.len() <= BOOK_NAMES {
        let rows = rest.iter().map(&clicked).collect();
        add("Places", "Click a name to go there.", rows);
    } else {
        // Too many for a book: the letters open the list.
        let mut letters: Vec<usize> = rest.iter().map(|(_, p)| letter(&p.name)).collect();
        letters.sort_unstable();
        letters.dedup();
        let mut page = vec![bold("Places"), line("Pick a letter:"), line("")];
        for (n, l) in letters.iter().enumerate() {
            page.push(link(&format!(" {} ", letter_name(*l)), &go(100 * (l + 1))));
            page.push(if n % 5 == 4 {
                line("")
            } else {
                json!({ "text": "  " })
            });
        }
        pages.push(page);
    }

    let mut how = vec![bold("How to")];
    how.extend(book.how.iter().map(|s| line(&format!("{s}\n"))));
    how.push(link("Open the list of places", &go(1)));
    pages.push(how);

    let mut page = vec![bold("Credits")];
    let mut used = 0;
    for credit in &book.credits {
        if used > 0 && used + credit.len() > 190 {
            pages.push(std::mem::take(&mut page));
            used = 0;
        }
        used += credit.len();
        page.push(line(&format!("{credit}\n")));
    }
    pages.push(page);
    pages.truncate(100);
    pages
}

/// A string in SNBT single quotes, as older books hold their pages.
fn quoted(s: &str) -> String {
    format!("'{}'", s.replace('\\', "\\\\").replace('\'', "\\'"))
}

/// `items`: items have components (1.20.5); `components`: pages are text components, not the
/// strings older versions hold (1.21.5).
fn give_book(list: &List, book: &Book, items: bool, components: bool) -> String {
    let pages = book_pages(list, book);
    let title: String = book.title.chars().take(32).collect();
    let title = Value::from(title);
    let component = |page: &Vec<Value>| {
        let mut parts = vec![json!({ "text": "" })];
        parts.extend(page.iter().cloned());
        Value::from(parts).to_string()
    };
    let text: Vec<String> = pages
        .iter()
        .map(|p| {
            if components {
                component(p)
            } else {
                quoted(&component(p))
            }
        })
        .collect();
    let text = text.join(",");
    if items {
        format!(
            "give @s minecraft:written_book[minecraft:written_book_content={{title:{title},author:\"Arnis\",pages:[{text}]}}]\n"
        )
    } else {
        format!("give @s minecraft:written_book{{title:{title},author:\"Arnis\",pages:[{text}]}}\n")
    }
}

/// Takes the player to a place: the spot checked when the place was listed, or where the
/// height is not known, the ground found by the game.
fn teleport(p: &Place) -> String {
    let (x, z) = (p.x, p.z);
    let mut out = match p.y {
        Some(y) => format!(
            "execute in minecraft:overworld run tp @s {x}.5 {} {z}.5\n",
            y + 1
        ),
        None => format!("execute in minecraft:overworld run spreadplayers {x} {z} 0 3 false @s\n"),
    };
    if let Some(yaw) = p.yaw {
        out += &format!("execute at @s run tp @s ~ ~ ~ {yaw:.1} 0\n");
    }
    let shown = json!({ "text": p.name, "color": "yellow" });
    out += &format!("title @s actionbar {shown}\n");
    out
}

const DONE: &str = "scoreboard players set @s arnis.book 1\n";

/// Every file of the pack, as (path in the pack, contents), for a world of `data_version`.
fn files(list: &List, data_version: i32) -> Vec<(String, String)> {
    // Opening the list gives back a lost book (1.21 on) and carried map.
    let mut lost = String::new();
    if list.book.is_some() && data_version >= 3953 {
        let has = "items entity @s {} minecraft:written_book[minecraft:written_book_content~{author:\"Arnis\"}]";
        let unless: String = ["container.*", "weapon.offhand", "player.cursor"]
            .iter()
            .map(|slot| format!("unless {} ", has.replacen("{}", slot, 1)))
            .collect();
        lost = format!("execute {unless}run function arnis_go:book\n");
    }
    if list.carried_map {
        lost += "function arnis_map:again\n";
    }
    // 1.21 renamed the folders to the singular.
    let dir = if data_version >= 3953 {
        "function"
    } else {
        "functions"
    };
    let mut out: Vec<(String, String)> = Vec::new();
    let mut add = |ns: &str, name: &str, text: String| {
        out.push((format!("data/{ns}/{dir}/{name}.mcfunction"), text));
    };

    add(
        PACK,
        "load",
        "scoreboard objectives add arnis.go trigger\nscoreboard objectives add arnis.book dummy\nscoreboard objectives add arnis_go dummy\n".into(),
    );
    let mut tick = String::from(
        "scoreboard players enable @a arnis.go\nexecute as @a[scores={arnis.go=1..}] at @s run function arnis_go:run\n",
    );
    if let Some(book) = &list.book {
        tick +=
            "execute as @a unless score @s arnis.book matches 1 run function arnis_go:welcome\n";
        let give = give_book(list, book, data_version >= 3837, false);
        add(PACK, "book", give.clone());
        add(PACK, "welcome", give + DONE);
    }
    add(PACK, "tick", tick);

    let menus = menus(list);
    let mut run = String::new();
    for m in &menus {
        run += &format!(
            "execute if score @s arnis.go matches {} run function arnis_go:menu/{}\n",
            m.value, m.value
        );
        let before = if m.value == 1 { lost.as_str() } else { "" };
        add(
            PACK,
            &format!("menu/{}", m.value),
            before.to_string() + &chat_menu(m),
        );
    }
    for (i, p) in list.places.iter().enumerate() {
        let value = GO + i;
        run +=
            &format!("execute if score @s arnis.go matches {value} run function arnis_go:to/{i}\n");
        let body = if p.gone {
            "tellraw @s \"That place is no longer in the list.\"\n".to_string()
        } else {
            teleport(p)
        };
        add(PACK, &format!("to/{i}"), body);
    }
    run += "scoreboard players set @s arnis.go 0\n";
    add(PACK, "run", run);

    add("arnis", "go", "function arnis_go:menu/1\n".into());
    for (i, p) in list.places.iter().enumerate().filter(|(_, p)| !p.gone) {
        add(
            "arnis",
            &format!("go/{}", p.command),
            format!("function arnis_go:to/{i}\n"),
        );
    }

    // A world is written for 1.21.1 or later and may run on any of them: pack format 71
    // (1.21.5) changed the book's pages, 80 (1.21.6) brought dialogs.
    if data_version >= 3953 {
        if let Some(book) = &list.book {
            let give = give_book(list, book, true, true);
            out.push((
                format!("ov71/data/{PACK}/function/book.mcfunction"),
                give.clone(),
            ));
            out.push((
                format!("ov71/data/{PACK}/function/welcome.mcfunction"),
                give + DONE,
            ));
        }
        for m in &menus {
            out.push((
                format!("ov80/data/{PACK}/function/menu/{}.mcfunction", m.value),
                {
                    let before = if m.value == 1 { lost.as_str() } else { "" };
                    before.to_string() + &dialog_menu(m)
                },
            ));
        }
    }
    let tag = if data_version >= 3953 {
        "function"
    } else {
        "functions"
    };
    for name in ["load", "tick"] {
        out.push((
            format!("data/minecraft/tags/{tag}/{name}.json"),
            json!({ "values": [format!("{PACK}:{name}")] }).to_string(),
        ));
    }
    let base = match data_version {
        ..3837 => 15,
        3837..3953 => 41,
        _ => 48,
    };
    let mut meta = json!({ "pack": {
        "description": PACK_TEXT,
        "pack_format": base,
        "supported_formats": { "min_inclusive": base, "max_inclusive": 999 },
        "min_format": [base, 0],
        "max_format": [999, 0],
    }});
    if base == 48 {
        let overlay = |from: u32| {
            json!({
                "formats": { "min_inclusive": from, "max_inclusive": 999 },
                "min_format": [from, 0],
                "max_format": [999, 0],
                "directory": format!("ov{from}"),
            })
        };
        meta["overlays"] = json!({ "entries": [overlay(71), overlay(80)] });
    }
    out.push(("pack.mcmeta".into(), meta.to_string()));
    out
}

/// What a finished Java generation knows about its world.
pub struct Run<'a> {
    pub world: &'a Path,
    pub args: &'a Args,
    /// The block rectangle this run wrote.
    pub built: &'a XZBBox,
    pub area: String,
    pub places: &'a [crate::datapack::discoveries::Place],
    /// Named towns and quarters, as (name, x, z).
    pub towns: &'a [(String, i32, i32)],
    pub spawn: (i32, i32),
    /// The terrain's ground height at a column of the built area.
    pub ground: &'a dyn Fn(i32, i32) -> i32,
    /// Whether a column is a street.
    pub street: &'a dyn Fn(i32, i32) -> bool,
    /// Where the live map is looked at from, as (x, floor, z).
    pub wall: Option<(i32, i32, i32)>,
    /// Whether every player gets a live map to carry.
    pub carried_map: bool,
}

/// Adds this run's places to the world's list and writes the pack and book.
pub fn after_generation(run: &Run) -> Result<(), String> {
    let args = run.args;
    std::fs::create_dir_all(run.world).map_err(|e| e.to_string())?;
    // Pieces of one job may finish at the same time.
    let lock =
        std::fs::File::create(run.world.join("arnis_places.lock")).map_err(|e| e.to_string())?;
    fs2::FileExt::lock_exclusive(&lock).map_err(|e| e.to_string())?;

    let inside = |x: i32, z: i32| run.built.contains(&XZPoint::new(x, z));
    let mut tops = crate::points::Tops::open(run.world).ok_or("The world has no region files.")?;
    let mut new = Vec::new();
    let mut push = |name: &str, group: &str, x: i32, z: i32, yaw: Option<f64>| {
        if !inside(x, z) {
            return;
        }
        let open = |x: i32, z: i32| {
            // Two blocks in from the edge: beside it there may be nothing at all.
            if ![(-2, -2), (2, 2)]
                .iter()
                .all(|(dx, dz)| inside(x + dx, z + dz))
            {
                return None;
            }
            let ground = (run.ground)(x, z);
            let (feet, block) = tops.top(x, z)?;
            standable(feet, block, ground)
        };
        let Some(((x, z), y)) = land((x, z), open, run.street) else {
            return;
        };
        new.push(Place {
            name: name.to_string(),
            group: group.to_string(),
            x,
            z,
            y: Some(y),
            yaw,
            ..Place::default()
        });
    };
    let mut list = List::load(run.world);
    if list.places.iter().all(|p| p.group != "Spawn") {
        push("Spawn", "Spawn", run.spawn.0, run.spawn.1, None);
    }
    for p in run.places {
        // A name in lower case is a label of some kind, not a place to visit.
        if p.name.starts_with(char::is_lowercase) {
            continue;
        }
        push(&p.name, p.category.title(), p.anchor.0, p.anchor.1, None);
    }
    for (name, x, z) in run.towns {
        push(name, "Towns", *x, *z, None);
    }
    if args.infinite_city {
        for (name, group, x, z) in infinite_places(args.seed.unwrap_or(0), run.built, run.spawn) {
            // A city built in pieces: each district is listed once.
            if list.places.iter().all(|p| p.name != name) {
                push(&name, group, x, z, None);
            }
        }
    }
    for point in crate::points::wanted(run.world, args)? {
        push(&point.name, MY_POINTS, point.x, point.z, point.yaw);
    }
    if let Some((x, y, z)) = run.wall {
        // Checked when the wall was placed; looking south, at it.
        new.push(Place {
            name: "Live map".into(),
            group: "Spawn".into(),
            x,
            z,
            y: Some(y),
            yaw: Some(0.0),
            ..Place::default()
        });
    }
    list.add(new, None);
    list.carried_map |= run.carried_map;
    list.book = args.start_book.then(|| {
        let lost = if run.carried_map {
            "Lost the book or the map?"
        } else {
            "Lost the book?"
        };
        let mut book = book_of(args, run.world, run.area.clone());
        book.how = vec![format!(
            "{lost} Type /trigger arnis.go. The list there is sorted by first letter."
        )];
        book
    });
    list.write(run.world)?;
    if run.world.join("level.dat").is_file() {
        crate::world_utils::enable_datapack_in_level_dat(run.world, PACK)?;
    }
    Ok(())
}

/// How far from a place a landing spot is looked for.
const REACH: i32 = 32;
/// A street this much further than the first open ground is still taken.
const STREET_SLACK: i32 = 8;

/// The floor under the feet of a player standing on a column whose highest block is `block`:
/// only open sky over the land counts, so never indoors, on a roof, in a tree or in water.
pub(crate) fn standable(feet: f64, block: &str, ground: i32) -> Option<i32> {
    let block = block.strip_prefix("minecraft:").unwrap_or(block);
    let bad = [
        "water",
        "lava",
        "_leaves",
        "_fence",
        "_wall",
        "_pane",
        "iron_bars",
        "cactus",
        "campfire",
        "magma_block",
        "powder_snow",
        "fire",
    ];
    let y = feet.floor() as i32 - 1;
    (!bad.iter().any(|b| block.ends_with(b)) && (-3..=2).contains(&(y - ground))).then_some(y)
}

/// The nearest street to a column, or failing that the nearest open ground, with its floor.
fn land(
    (cx, cz): (i32, i32),
    mut open: impl FnMut(i32, i32) -> Option<i32>,
    street: impl Fn(i32, i32) -> bool,
) -> Option<((i32, i32), i32)> {
    let mut first: Option<((i32, i32), i32, i32)> = None;
    for r in 0..=REACH {
        if first.is_some_and(|f| r > f.2 + STREET_SLACK) {
            break;
        }
        for d in -r..=r {
            for (x, z) in [
                (cx + d, cz - r),
                (cx + d, cz + r),
                (cx - r, cz + d),
                (cx + r, cz + d),
            ] {
                if let Some(y) = open(x, z) {
                    if street(x, z) {
                        return Some(((x, z), y));
                    }
                    first.get_or_insert(((x, z), y, r));
                }
            }
        }
    }
    first.map(|f| (f.0, f.1))
}

/// The nearest block of each district of the invented city, and its nearest open squares.
fn infinite_places(
    seed: u64,
    built: &XZBBox,
    spawn: (i32, i32),
) -> Vec<(String, &'static str, i32, i32)> {
    use crate::infinite_city_plan::{block, Kind, AVENUE};
    // ponytail: looks no further than 2 km from the start, enough for every district.
    let reach = |v: i32, lo: i32, hi: i32| {
        (
            v.saturating_sub(2000).max(lo),
            v.saturating_add(2000).min(hi),
        )
    };
    let (x0, x1) = reach(spawn.0, built.min_x(), built.max_x());
    let (z0, z1) = reach(spawn.1, built.min_z(), built.max_z());
    let mut found = Vec::new();
    for i in i64::from(x0).div_euclid(AVENUE) - 1..=i64::from(x1).div_euclid(AVENUE) + 1 {
        // Cross streets are further apart than 40 blocks.
        for j in i64::from(z0).div_euclid(40) - 2..=i64::from(z1).div_euclid(40) + 2 {
            if let Some(b) = block(seed, i, j) {
                // The street beside the block's west side.
                let (x, z) = ((b.x0 - 3) as i32, ((b.z0 + b.z1) / 2) as i32);
                if built.contains(&XZPoint::new(x, z)) {
                    let d = i64::from(x - spawn.0).pow(2) + i64::from(z - spawn.1).pow(2);
                    found.push((d, b.district, b.kind, x, z));
                }
            }
        }
    }
    found.sort_by_key(|f| (f.0, f.3, f.4));
    let mut out = Vec::new();
    let mut districts = Vec::new();
    let mut squares = 0;
    let mut rooms = false;
    for (_, district, kind, x, z) in found {
        if !districts.contains(&district) {
            districts.push(district);
            out.push((district_name(district).to_string(), "Districts", x, z));
        }
        if kind == Kind::Square && squares < 3 {
            squares += 1;
            out.push((format!("Square {squares}"), "Squares", x, z));
        }
        if kind == Kind::Rooms && !rooms {
            rooms = true;
            out.push(("The rooms".to_string(), "Rooms", x, z));
        }
    }
    out
}

fn district_name(d: crate::infinite_city_plan::District) -> &'static str {
    use crate::infinite_city_plan::District::*;
    match d {
        Perimeter => "Courtyard blocks",
        OldTown => "Old town",
        Slabs => "Slab blocks",
        Towers => "Tower district",
        Warehouses => "Warehouses",
        Terraces => "Terraces",
    }
}

/// The list and book of a new Live world, whose regions are built in staging folders: the
/// start only. Places of regions built later are not listed yet.
pub fn live_world(world: &Path, args: &Args, spawn: (i32, i32)) -> Result<(), String> {
    let mut list = List::load(world);
    list.add(
        vec![Place {
            name: "Spawn".into(),
            group: "Spawn".into(),
            x: spawn.0,
            z: spawn.1,
            ..Place::default()
        }],
        None,
    );
    list.book = args.start_book.then(|| {
        let mut book = book_of(args, world, "Live world".into());
        if !args.infinite_city {
            book.about = vec![
                "This world grows while you play.".into(),
                "Land you walk towards is built when you get near it.".into(),
            ];
        }
        book
    });
    list.write(world)?;
    crate::world_utils::enable_datapack_in_level_dat(world, PACK)
}

fn book_of(args: &Args, world: &Path, title: String) -> Book {
    let (title, kind, about, idea): (String, String, Vec<String>, Option<&str>) =
        if args.infinite_city {
            (
                "Arnis Infinite".into(),
                "An endless city".into(),
                vec![
                    "Nobody lives here. The streets go on, the houses come back, and after a \
                      while you find the same door again."
                        .into(),
                ],
                Some(
                    "It comes from Level 11 of the Backrooms, a city with no end and no people. \
                     Arnis builds real places in Minecraft. Here it makes up the streets, houses \
                     and rooms.",
                ),
            )
        } else if let Some(size) = args.mini_world_args.mini_world {
            let times = if size >= 1000 {
                format!("{},{:03}", size / 1000, size % 1000)
            } else {
                size.to_string()
            };
            let mut about = vec![format!("This is the whole Earth, {times} times smaller.")];
            if size == 1000 {
                about.push("You can cross Europe on foot in about 15 minutes.".into());
            }
            (title, format!("Mini Earth 1:{size}"), about, None)
        } else {
            let kind = if args.one_world {
                "Built from real map data, can grow"
            } else {
                "Built from real map data"
            };
            let about = vec!["Streets, houses and rivers are where they are in real life.".into()];
            (title, kind.into(), about, None)
        };
    // Replaced for a world that gets a book at generation, with what is true there.
    let how = vec![
        "Lost the book? Type /trigger arnis.go. The list there is sorted by first letter."
            .to_string(),
    ];
    let mut credits = if args.infinite_city {
        vec![
            "Generated with Arnis by Louis Erbkamm and contributors.".to_string(),
            "Not an official Minecraft product. Not approved by or associated with Mojang or Microsoft."
                .to_string(),
        ]
    } else {
        let mut c = crate::datapack::Credits::from_args(args);
        c.heights = crate::open_heights::credit(world).is_some();
        c.lines()
    };
    credits.retain(|c| !c.is_empty());
    Book {
        title,
        kind,
        about,
        idea: idea.map(String::from),
        how,
        credits,
    }
}

#[cfg(test)]
#[path = "go_tests.rs"]
mod tests;
