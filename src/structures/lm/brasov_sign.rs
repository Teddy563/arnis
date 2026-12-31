//! The BRASOV letters on Tâmpa, the hill over the old town of Brașov, at one block per metre: six white
//! sheet-metal letters on steel frames, each standing on its own patch of the slope, lit at night.
//!
//! Put up about 2004 and lit by 24 floodlights (Digi24 Brașov, 2015: "11 years ago"). Place: OpenStreetMap
//! node 11151033893 "Brașov sign" (ODbL). No source gives their size; it is measured (est.) on photographs
//! against the mapped cable car station, 376 m east of them, and against the railing of the walkway behind
//! them: about 48 m long, 11 m high. The line follows the crest, 22 degrees off east-west (est.), and faces
//! the Council Square to the north, so the word runs from east to west.

use super::kit::*;

pub const LAT: f64 = 45.634_629;
pub const LON: f64 = 25.593_462;
pub const OSM_IDS: &[(&str, u64)] = &[];
pub const ANCHOR_X: f64 = 24.0;
pub const ANCHOR_Z: f64 = 13.0;
pub const GROUND_Y: i32 = LEGS;
pub const GROUND_OFFSET: i32 = 0;
pub const INTERIOR_MARKER: &[Block] = &[];
pub const GROUND_OVERLAP: i32 = 0;
pub const SUPPRESS_HALF_X: f64 = 26.0;
pub const SUPPRESS_HALF_Z: f64 = 12.0;
pub const REACH_M: i32 = 30;
pub const HEIGHT: i32 = ROWS as i32 + LIFT;

/// How far the legs reach under the ground line, and the letters' lower edge over it.
const LEGS: i32 = 8;
const LIFT: i32 = 2;
const ROWS: usize = 11;
/// Metres each letter stands south of the one before it, along the crest.
const STEP: i32 = 3;
const GAP: i32 = 2;
const PANEL: Block = WHITE_CONCRETE;
const PANEL_STAIRS: Block = QUARTZ_STAIRS;
/// Rows of the frame's girts; the walkway of the lamp keepers runs along the upper one.
const GIRTS: [i32; 4] = [0, 3, 6, 9];

// Letterforms off the photographs, top row first, as read from the town: `#` a full panel, `/` `\` a
// panel cut away above (full on the reader's right, left), `7` `r` cut away below (right, left).
const B: [&str; ROWS] = [
    "#####\\", "######", "##..##", "##..##", "##..#r", "#####\\", "##..##", "##..##", "##..##",
    "######", "#####r",
];
const R: [&str; ROWS] = [
    "#####\\", "######", "##..##", "##..##", "##..##", "######", "#####r", "##.##.", "##.7#\\",
    "##..##", "##..##",
];
const A: [&str; ROWS] = [
    "../#\\..", "..###..", "..###..", ".##.##.", ".##.##.", ".##.##.", ".##.##.", "/#####\\",
    "#######", "##...##", "##...##",
];
const S: [&str; ROWS] = [
    "/####\\", "######", "##..##", "##....", "###\\..", "7####\\", "..7###", "....##", "##..##",
    "######", "7####r",
];
const O: [&str; ROWS] = [
    "/####\\", "######", "##..##", "##..##", "##..##", "##..##", "##..##", "##..##", "##..##",
    "######", "7####r",
];
const V: [&str; ROWS] = [
    "##...##", "##...##", "##...##", "##...##", "##...##", "7#\\./#r", ".##.##.", ".##.##.",
    ".7###r.", "..###..", "..7#r..",
];
const WORD: [&[&str; ROWS]; 6] = [&B, &R, &A, &S, &O, &V];

pub fn build() -> PalettizedSchematic {
    let mut g = Grid::default();
    let long: i32 = WORD.iter().map(|l| l[0].len() as i32 + GAP).sum::<i32>() - GAP;
    // The reader looks south: the word starts at the east end.
    let mut east = long - 1;
    for (i, rows) in WORD.into_iter().enumerate() {
        letter(&mut g, rows, east, 4 + STEP * i as i32);
        east -= rows[0].len() as i32 + GAP;
    }
    finish(&g)
}

/// One letter, `east` its eastern edge (the reader's left), `front` the row its panels stand in.
fn letter(g: &mut Grid, rows: &[&str; ROWS], east: i32, front: i32) {
    let wide = rows[0].len() as i32;
    let layer = |row: usize| LEGS + LIFT + (ROWS - 1 - row) as i32;
    let filled = |row: usize, dx: i32| rows[row].as_bytes()[dx as usize] != b'.';
    for (row, cells) in rows.iter().enumerate() {
        for (dx, ch) in cells.chars().enumerate() {
            // The reader's right is west.
            let part = match ch {
                '#' => b(PANEL),
                '/' => stair(PANEL_STAIRS, Dir::W),
                '\\' => stair(PANEL_STAIRS, Dir::E),
                '7' => hung(PANEL_STAIRS, Dir::W),
                'r' => hung(PANEL_STAIRS, Dir::E),
                _ => continue,
            };
            g.set(east - dx as i32, layer(row), front, part);
        }
    }
    // The steel frame behind the panels: two posts and the girts between them.
    for row in 0..ROWS {
        let up = (ROWS - 1 - row) as i32;
        for dx in 0..wide {
            let post = dx == 1 || dx == wide - 2;
            if post || GIRTS.contains(&up) {
                g.set(east - dx, layer(row), front + 1, Part::Joined(IRON_BARS));
            }
        }
    }
    // Its legs, under both posts, down into the hillside; short ones carry the panels themselves.
    for dx in [1, wide - 2] {
        for y in 0..LEGS + LIFT {
            g.set(east - dx, y, front + 1, Part::Joined(IRON_BARS));
        }
    }
    for dx in 0..wide {
        if filled(ROWS - 1, dx) {
            for y in LEGS - 3..LEGS + LIFT {
                g.set(east - dx, y, front, Part::Joined(IRON_BARS));
            }
        }
    }
    // The night lighting falls on the panels from the front.
    for (dx, up) in [
        (1, 1),
        (wide - 2, 1),
        (1, 3),
        (wide - 2, 3),
        (1, 5),
        (wide - 2, 5),
        (1, 7),
        (wide - 2, 7),
        (2, 9),
        (wide - 3, 9),
    ] {
        if g.get(east - dx, LEGS + LIFT + up, front) == Some(b(PANEL)) {
            g.set(east - dx, LEGS + LIFT + up, front - 1, b(LIGHT));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn letterforms_are_whole_and_the_word_is_48_metres() {
        for rows in WORD {
            let wide = rows[0].len();
            assert!(rows
                .iter()
                .all(|r| r.len() == wide && r.chars().all(|c| "#./\\7r".contains(c))));
        }
        assert_eq!(build().width, 48);
    }
}
