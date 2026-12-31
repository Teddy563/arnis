use super::*;

fn place(name: &str, group: &str, x: i32) -> Place {
    Place {
        name: name.into(),
        group: group.into(),
        x,
        z: 5,
        y: Some(70),
        ..Place::default()
    }
}

fn book() -> Book {
    Book {
        title: "Paris".into(),
        kind: "Real world".into(),
        about: vec!["It's here.".into()],
        idea: None,
        how: vec!["Click a name.".into()],
        credits: vec!["Made with Arnis.".into()],
    }
}

fn file<'a>(files: &'a [(String, String)], path: &str) -> &'a str {
    &files.iter().find(|(p, _)| p == path).expect(path).1
}

#[test]
fn ids_stay_when_places_are_saved_again() {
    let mut list = List::default();
    list.add(
        vec![place("Spawn", "Spawn", 0), place("Home", MY_POINTS, 100)],
        None,
    );
    list.add(vec![place("Work", MY_POINTS, 200)], Some(MY_POINTS));
    let names: Vec<_> = list
        .places
        .iter()
        .map(|p| (p.name.as_str(), p.gone))
        .collect();
    assert_eq!(names, [("Spawn", false), ("Home", true), ("Work", false)]);
    list.add(vec![place("Home", MY_POINTS, 100)], Some(MY_POINTS));
    assert_eq!(list.places.len(), 3);
    assert!(!list.places[1].gone && list.places[2].gone);
    let files = files(&list, 4189);
    assert!(file(&files, "data/arnis_go/function/to/2.mcfunction").contains("no longer"));
    assert!(file(&files, "data/arnis/function/go/home.mcfunction").contains("arnis_go:to/1"));
}

#[test]
fn five_hundred_places_are_all_reachable() {
    let mut list = List::default();
    list.add(
        (0..500)
            .map(|i| {
                place(
                    &format!("{} street {i}", char::from(b'A' + (i % 26) as u8)),
                    "Places",
                    i * 100,
                )
            })
            .collect(),
        None,
    );
    list.book = Some(book());
    let menus = menus(&list);
    let mut seen = std::collections::HashSet::new();
    let mut frontier = vec![1];
    while let Some(v) = frontier.pop() {
        if !seen.insert(v) || v >= GO {
            continue;
        }
        let m = menus.iter().find(|m| m.value == v).expect("a page");
        assert!(m.entries.len() <= 30, "{}", m.entries.len());
        frontier.extend(m.entries.iter().map(|e| e.1));
    }
    assert_eq!(seen.iter().filter(|&&v| v >= GO).count(), 500);
    // The book shows letters, not 500 names.
    let pages = book_pages(&list, &book());
    assert!(pages.len() < 10, "{}", pages.len());
}

#[test]
fn the_book_is_given_once_in_each_version_spelling() {
    let mut list = List::default();
    list.add(vec![place("Louvre", "Culture", 10)], None);
    list.book = Some(book());
    let files = files(&list, 4189);
    assert!(file(&files, "data/arnis_go/function/tick.mcfunction")
        .contains("unless score @s arnis.book matches 1"));
    let old = file(&files, "data/arnis_go/function/welcome.mcfunction");
    let new = file(&files, "ov71/data/arnis_go/function/welcome.mcfunction");
    assert!(
        old.contains("pages:['[") && old.contains("It\\'s here."),
        "{old}"
    );
    assert!(
        new.contains("pages:[[") && new.contains("trigger arnis.go set 10000"),
        "{new}"
    );
    let dialog = file(&files, "ov80/data/arnis_go/function/menu/1.mcfunction");
    assert!(dialog.contains("\ndialog show @s {"), "{dialog}");
    assert!(file(&files, "ov71/data/arnis_go/function/book.mcfunction").contains("pages:[["));
    let open = file(&files, "data/arnis_go/function/menu/1.mcfunction");
    assert!(
        open.contains("run function arnis_go:book") && !open.contains("arnis_map"),
        "{open}"
    );
    list.carried_map = true;
    let files = super::files(&list, 4189);
    let open = file(&files, "ov80/data/arnis_go/function/menu/1.mcfunction");
    assert!(
        open.contains("function arnis_map:again\ndialog show"),
        "{open}"
    );
    list.book = None;
    let files = super::files(&list, 4189);
    assert!(!files.iter().any(|(p, _)| p.ends_with("welcome.mcfunction")));
    let oldest = super::files(&list, 3465);
    assert!(oldest
        .iter()
        .any(|(p, _)| p == "data/arnis_go/functions/run.mcfunction"));
}

#[test]
fn a_teleport_goes_to_the_checked_spot() {
    let t = teleport(&place("A \"b\"", "x", 3));
    assert!(t.contains("run tp @s 3.5 71 5.5"), "{t}");
    assert!(
        t.contains("title @s actionbar {\"color\":\"yellow\",\"text\":\"A \\\"b\\\"\"}"),
        "{t}"
    );
}

#[test]
fn a_landing_is_open_ground_near_the_street_never_a_roof_or_water() {
    assert_eq!(standable(71.0, "minecraft:stone", 70), Some(70));
    assert_eq!(standable(96.0, "minecraft:bricks", 70), None);
    assert_eq!(standable(71.0, "minecraft:water", 70), None);
    // Open from 3 blocks east on, a street 6 blocks east.
    let at = land((0, 0), |x, _| (x >= 3).then_some(70), |x, _| x == 6);
    assert_eq!(at.map(|a| (a.0 .0, a.1)), Some((6, 70)));
    assert_eq!(land((0, 0), |_, _| None, |_, _| true), None);
}

#[test]
fn live_tiles_add_their_places_and_ids_stay() {
    let dir = tempfile::tempdir().unwrap();
    let spawn = vec![place("Spawn", "Spawn", 0)];
    let mut list = List::default();
    list.add(spawn, None);
    list.write(dir.path()).unwrap();
    let mut museum = place("Museum", "Sights", 600);
    museum.command = "spawn".into();
    assert!(merge(dir.path(), vec![museum], false).unwrap());
    // The same place found again by a tile built twice.
    assert!(!merge(dir.path(), vec![place("Museum", "Sights", 601)], false).unwrap());
    // A city without end: one district of a name is enough.
    assert!(!merge(dir.path(), vec![place("Museum", "Sights", 5000)], true).unwrap());
    let list = List::load(dir.path());
    let got: Vec<_> = list
        .places
        .iter()
        .map(|p| (p.name.as_str(), p.command.as_str()))
        .collect();
    assert_eq!(got, [("Spawn", "spawn"), ("Museum", "museum")]);
}

#[test]
fn a_long_name_takes_more_lines_in_the_book() {
    assert_eq!(wrapped("Spawn"), 1);
    assert_eq!(wrapped("Square Nicole de Hauteclocque"), 2);
    assert_eq!(wrapped("La Motte-Picquet - Grenelle"), 2);
    assert_eq!(wrapped("Donaudampfschifffahrtsgesellschaft"), 2);
}
