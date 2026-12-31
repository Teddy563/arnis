//! Places of worship, shops, places to eat and classrooms by country, with
//! `--regional-style on`.
//!
//! The tags say the faith; where they stay silent on the branch, the country of the place
//! does. No figure stands where the faith keeps none.

use super::canvas::{facing_block, hanging_lantern};
use super::homes::{bottom_slab, candle};
use super::uses::{Eatery, Faith, Goods};
use super::*;
use crate::element_processing::buildings::regional;
use std::collections::HashMap;

/// How a community lays out its hall.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Creed {
    Mosque,
    Orthodox,
    Reformed,
    Gurdwara,
    Hindu,
    Theravada,
    EastBuddhist,
    Shinto,
    /// A faith the map does not name.
    Plain,
}

/// The country the building stands in, in small letters.
pub(super) fn country<'a>(ctx: &FloorCtx<'a>) -> &'a str {
    ctx.look.map_or("", |_| country_of(ctx.tags))
}

pub(super) fn country_of(tags: &HashMap<String, String>) -> &str {
    let tag = tags.get(regional::TAG);
    tag.and_then(|t| t.split(' ').nth(4)).unwrap_or("")
}

/// The layout for a faith, `None` where the usual hall does.
pub(super) fn creed(faith: Faith, tags: &HashMap<String, String>, country: &str) -> Option<Creed> {
    let tag = |k: &str| tags.get(k).map_or("", String::as_str);
    let branch = tag("denomination");
    let any = |of: &[&str]| of.iter().any(|w| branch.contains(w));
    match faith {
        Faith::Muslim => Some(Creed::Mosque),
        Faith::Jewish => None,
        Faith::Christian => {
            let orthodox = [
                "ro", "md", "bg", "gr", "cy", "rs", "me", "mk", "ua", "by", "ru", "ge",
            ];
            if any(&["ethiopian", "tewahedo"]) {
                None
            } else if any(&["orthodox"]) || (branch.is_empty() && orthodox.contains(&country)) {
                Some(Creed::Orthodox)
            } else if any(&[
                "reformed",
                "presbyterian",
                "baptist",
                "pentecostal",
                "methodist",
                "evangelical",
                "adventist",
            ]) {
                Some(Creed::Reformed)
            } else {
                None
            }
        }
        Faith::Other => Some(match tag("religion") {
            "sikh" => Creed::Gurdwara,
            "hindu" => Creed::Hindu,
            "shinto" => Creed::Shinto,
            "buddhist" | "taoist" | "confucian" | "chinese_folk" => {
                if ["th", "la", "kh", "mm", "lk"].contains(&country) {
                    Creed::Theravada
                } else {
                    Creed::EastBuddhist
                }
            }
            "" => match country {
                "th" | "la" | "kh" | "mm" | "lk" => Creed::Theravada,
                "cn" | "tw" | "vn" | "kr" | "jp" | "hk" | "mo" => Creed::EastBuddhist,
                "in" | "np" => Creed::Hindu,
                _ => Creed::Plain,
            },
            _ => Creed::Plain,
        }),
    }
}

/// The side of the compass a country prays to, as the nearest of the four.
fn to_mecca(country: &str) -> (i32, i32) {
    match country {
        "tr" | "sy" | "jo" | "lb" | "il" | "ps" | "iq" | "az" | "am" | "ge" | "ru" | "ua"
        | "by" | "ro" | "bg" | "gr" | "cy" | "mk" | "al" | "xk" | "rs" | "me" | "ba" | "eg"
        | "fi" | "ee" | "lv" | "lt" | "ir" => (0, 1),
        "ye" | "so" | "dj" | "et" | "er" | "ke" | "tz" | "ug" | "mz" | "mg" | "km" | "zm"
        | "zw" | "mw" | "rw" | "bi" | "za" | "bw" | "sz" | "ls" => (0, -1),
        "sa" | "ae" | "om" | "qa" | "bh" | "kw" | "af" | "pk" | "in" | "bd" | "np" | "lk"
        | "mv" | "id" | "my" | "sg" | "bn" | "th" | "mm" | "kh" | "vn" | "la" | "ph" | "cn"
        | "tw" | "hk" | "mo" | "kr" | "kp" | "jp" | "mn" | "kz" | "uz" | "tm" | "kg" | "tj"
        | "au" | "nz" => (-1, 0),
        _ => (1, 0),
    }
}

/// Furnishes a hall for its community; false leaves it to the usual one.
pub(super) fn worship(c: &mut Canvas, zone: u16, faith: Faith, ctx: &FloorCtx) -> bool {
    let land = country(ctx);
    let Some(creed) = ctx.look.and_then(|_| creed(faith, ctx.tags, land)) else {
        return false;
    };
    let (Some(mut f), Some(b)) = (c.long_frame(zone), c.bounds(zone)) else {
        return false;
    };
    if f.width < 5 || f.depth < 6 {
        return false;
    }
    let hall = &mut Hall { c, zone, ctx };
    match creed {
        Creed::Mosque => {
            let d = to_mecca(land);
            // The door is never beside the niche.
            let door = hall.c.entry(zone).map(|e| e.inward);
            if door != Some((-d.0, -d.1)) {
                f = Frame::new(b, d);
            }
            hall.mosque(&f, land);
        }
        Creed::Orthodox => hall.orthodox(&f, land),
        Creed::Reformed => hall.reformed(&f),
        Creed::Gurdwara => hall.gurdwara(&f),
        Creed::Hindu => hall.hindu(&f),
        Creed::Theravada => hall.theravada(&f),
        Creed::EastBuddhist => hall.east(&f, land),
        Creed::Shinto => hall.shinto(&f),
        Creed::Plain => hall.plain(&f),
    }
    true
}

struct Hall<'c, 'e, 'w, 'x> {
    c: &'c mut Canvas<'e, 'w>,
    zone: u16,
    ctx: &'x FloorCtx<'x>,
}

impl Hall<'_, '_, '_, '_> {
    fn put(&mut self, f: &Frame, (u, v): (i32, i32), dy: i32, block: Block) -> bool {
        let (x, z) = f.world(u, v);
        self.c.put(x, dy, z, block)
    }
    fn put_with(&mut self, f: &Frame, (u, v): (i32, i32), dy: i32, b: BlockWithProperties) -> bool {
        let (x, z) = f.world(u, v);
        self.c.put_with(x, dy, z, b)
    }
    fn carpet(&mut self, f: &Frame, of: impl Fn(i32, i32) -> Option<Block>) {
        for (x, z) in self.c.cells(self.zone) {
            let (u, v) = f.local(x, z);
            if let Some(block) = of(u, v) {
                self.c.cover(x, z, block);
            }
        }
    }
    /// Columns from floor to ceiling in a hall wide enough, clear of its middle.
    fn columns(&mut self, f: &Frame, every: i32, stay: std::ops::Range<i32>, block: Block) {
        if f.width < 11 {
            return;
        }
        let mid = f.width / 2;
        for v in stay.step_by(every as usize) {
            for k in 1..=mid / every {
                for u in [mid - k * every, mid + k * every] {
                    let (x, z) = f.world(u, v);
                    let clear = DIRS.iter().all(|d| {
                        self.c.floor_cell(x + d.0, z + d.1) && self.c.is_free(x + d.0, z + d.1)
                    });
                    if !clear || !self.c.is_free(x, z) {
                        continue;
                    }
                    for dy in 1..=self.c.headroom() {
                        self.c.put(x, dy, z, block);
                    }
                }
            }
        }
    }
    /// Benches along the two long walls.
    fn wall_benches(&mut self, f: &Frame, rows: std::ops::Range<i32>) {
        for v in rows {
            for (u, side) in [(0, 1), (f.width - 1, -1)] {
                let b = seat(self.ctx.wood.stairs, f.dir(side, 0));
                self.put_with(f, (u, v), 1, b);
            }
        }
    }

    fn mosque(&mut self, f: &Frame, land: &str) {
        let (mid, back) = (f.width / 2, f.depth - 1);
        for dy in 1..=self.c.headroom().min(3) {
            let (x, z) = f.world(mid, back);
            self.c.mount(x, dy, z, f.front(), CHISELED_QUARTZ_BLOCK);
        }
        // The pulpit right of the niche, its steps coming down into the hall.
        for (i, v) in (back - 2..=back).enumerate() {
            if i == 2 {
                self.put(f, (mid + 2, v), 1, QUARTZ_BLOCK);
            } else {
                self.put_with(f, (mid + 2, v), 1, seat(QUARTZ_STAIRS, f.front()));
            }
        }
        let close = ["ml", "ne", "bf", "sn", "gm", "gn", "mr", "td"].contains(&land);
        let many = [
            "ma", "dz", "tn", "ly", "eg", "sd", "sa", "ye", "iq", "sy", "jo", "ps", "om",
        ];
        if close {
            self.columns(f, 3, 3..back - 2, MUD_BRICKS);
        } else if many.contains(&land) {
            self.columns(f, 4, 3..back - 2, SMOOTH_SANDSTONE);
        }
        // Shoes stay by the door.
        for u in [0, 1, f.width - 2, f.width - 1] {
            self.put_with(f, (u, 0), 1, facing_block(BARREL, f.back()));
        }
        let rug = match land {
            "tr" | "bg" | "gr" | "mk" | "al" | "xk" | "ba" | "az" | "ir" | "ma" | "dz" | "tn" => {
                RED_CARPET
            }
            "uz" | "tm" | "tj" => CYAN_CARPET,
            _ => GREEN_CARPET,
        };
        self.carpet(f, |_, v| (v >= 1).then_some(rug));
    }

    fn orthodox(&mut self, f: &Frame, land: &str) {
        let (w, mid, back) = (f.width, f.width / 2, f.depth - 1);
        let screen = back - 3;
        let (board, tiers) = match land {
            "gr" | "cy" => (QUARTZ_BLOCK, 3),
            "ru" | "ua" | "by" => (DARK_OAK_PLANKS, 6),
            _ => (DARK_OAK_PLANKS, 4),
        };
        // One free table behind the screen.
        self.put(f, (mid, back - 1), 1, QUARTZ_BLOCK);
        self.put_with(f, (mid, back - 1), 2, candle());
        let high = self.c.headroom().min(tiers);
        for u in 0..w {
            let off = (u - mid).abs();
            let door = off == 0 || (w >= 11 && off == 4);
            for dy in 1..=high {
                if door && dy <= if off == 0 { 3 } else { 2 } {
                    continue;
                }
                // Icons in the second row and every second row over it.
                let icon = dy % 2 == 0 && u % 2 == mid % 2 && !door;
                self.put(f, (u, screen), dy, if icon { GOLD_BLOCK } else { board });
            }
            if door {
                for v in [screen - 1, screen, screen + 1] {
                    let (x, z) = f.world(u, v);
                    self.c.keep(x, z);
                }
            }
        }
        if self.c.headroom() > high {
            self.put(f, (mid, screen), high + 1, GOLD_BLOCK);
        }
        for u in [mid - 2, mid + 2] {
            if self.put(f, (u, screen - 2), 1, self.ctx.wood.fence) {
                self.put_with(f, (u, screen - 2), 2, candle());
            }
        }
        // No pews: people stand, the old sit in stalls along the walls.
        self.wall_benches(f, 2..screen - 1);
        if ["gr", "cy"].contains(&land) && mix(f.width, f.depth, self.ctx.seed).is_multiple_of(2) {
            self.pews(f, 4..screen - 3, 2);
        }
        let v = screen / 2;
        self.put_with(f, (mid, v), 1, facing_block(LECTERN, f.front()));
        for (du, dv) in [(0, 0), (1, 0), (-1, 0), (0, 1), (0, -1)] {
            let (x, z) = f.world(mid + du, v + dv);
            self.c.hang(x, z, hanging_lantern());
        }
        self.carpet(f, |u, v| (u == mid && v < screen).then_some(RED_CARPET));
    }

    fn pews(&mut self, f: &Frame, rows: std::ops::Range<i32>, wall: i32) {
        let mid = f.width / 2;
        for v in rows.step_by(2) {
            for u in wall..f.width - wall {
                if (u - mid).abs() >= if f.width >= 9 { 2 } else { 1 } {
                    self.put_with(f, (u, v), 1, seat(self.ctx.wood.stairs, f.back()));
                }
            }
        }
    }

    fn reformed(&mut self, f: &Frame) {
        let (mid, back) = (f.width / 2, f.depth - 1);
        let wood = self.ctx.wood;
        // The pulpit takes the middle of the wall, a table stands before it.
        for u in [mid, mid + 1] {
            self.put(f, (u, back), 1, wood.planks);
            self.put(f, (u, back), 2, wood.fence);
        }
        self.put_with(f, (mid - 1, back), 1, seat(wood.stairs, f.dir(-1, 0)));
        for u in mid - 1..=mid + 1 {
            self.put_with(f, (u, back - 3), 1, top_slab(wood.slab));
        }
        self.pews(f, 2..back - 4, 1);
    }

    fn gurdwara(&mut self, f: &Frame) {
        let (mid, back) = (f.width / 2, f.depth - 1);
        // A cloth-covered seat under its canopy; nobody sits higher.
        let v = back - 2;
        let roof = self.c.headroom().min(4);
        for du in -1..=1 {
            for dv in -1..=1 {
                let at = (mid + du, v + dv);
                if du != 0 && dv != 0 {
                    for dy in 1..roof {
                        self.put(f, at, dy, self.ctx.wood.fence);
                    }
                } else if du == 0 && dv == 0 {
                    self.put(f, at, 1, WHITE_WOOL);
                } else {
                    self.put_with(f, at, 1, bottom_slab(SMOOTH_QUARTZ_SLAB));
                }
                if roof >= 3 {
                    self.put(f, at, roof, GOLD_BLOCK);
                }
            }
        }
        self.carpet(f, |u, v| {
            (v >= 1).then_some(if u == mid { RED_CARPET } else { WHITE_CARPET })
        });
    }

    fn hindu(&mut self, f: &Frame) {
        let (w, mid, back) = (f.width, f.width / 2, f.depth - 1);
        // The cell keeps a way round it.
        let half = if w >= 9 { 2 } else { 1 };
        let (front, rear) = (back - 1 - 2 * half, back - 1);
        for v in front..=rear {
            for u in mid - half..=mid + half {
                let edge = v == front || v == rear || (u - mid).abs() == half;
                let gate = v == front && u == mid;
                for dy in 1..=self.c.headroom().min(5) {
                    if edge && !(gate && dy <= 2) {
                        self.put(f, (u, v), dy, SMOOTH_SANDSTONE);
                    }
                }
            }
        }
        let image = (mid, rear - 1);
        self.put(f, image, 1, CHISELED_STONE_BRICKS);
        self.put(f, image, 2, GOLD_BLOCK);
        let (x, z) = f.world(mid, front - 1);
        self.c.keep(x, z);
        self.columns(f, 3, 2..front - 1, SMOOTH_SANDSTONE);
    }

    /// Steps of an altar against the far wall, a figure on top.
    fn altar(&mut self, f: &Frame, u: i32, halves: &[i32], blocks: [Block; 2]) {
        let back = f.depth - 1;
        for (dy, &half) in (1..).zip(halves) {
            for du in -half..=half {
                self.put(f, (u + du, back), dy, blocks[dy as usize % 2]);
            }
        }
        let top = halves.len() as i32 + 1;
        self.put(f, (u, back), top, GOLD_BLOCK);
    }

    fn theravada(&mut self, f: &Frame) {
        let (w, mid, back) = (f.width, f.width / 2, f.depth - 1);
        self.altar(
            f,
            mid,
            if w >= 7 { &[2, 1] } else { &[1] },
            [GOLD_BLOCK, RED_CONCRETE],
        );
        self.columns(f, 4, 3..back - 2, RED_CONCRETE);
        // The monks sit along the right wall.
        for v in back / 2..back - 1 {
            let b = bottom_slab(self.ctx.wood.slab);
            self.put_with(f, (w - 1, v), 1, b);
        }
        self.carpet(f, |u, v| {
            (v >= 1 && v < back - 1).then_some(if (u - mid).abs() <= 1 {
                GREEN_CARPET
            } else {
                RED_CARPET
            })
        });
    }

    fn east(&mut self, f: &Frame, land: &str) {
        let (w, mid, back) = (f.width, f.width / 2, f.depth - 1);
        let base = if land == "jp" {
            DARK_OAK_PLANKS
        } else {
            RED_CONCRETE
        };
        let reach = (w / 3).max(1);
        for u in mid - reach..=mid + reach {
            self.put(f, (u, back), 1, base);
        }
        for u in if w >= 9 {
            vec![mid - 2, mid, mid + 2]
        } else {
            vec![mid]
        } {
            self.put(f, (u, back), 2, GOLD_BLOCK);
            if u == mid {
                self.put(f, (u, back), 3, GOLD_BLOCK);
            }
        }
        for u in mid - 1..=mid + 1 {
            self.put_with(f, (u, back - 2), 1, top_slab(self.ctx.wood.slab));
        }
        self.put_with(f, (mid - 1, back - 2), 2, candle());
        self.put(f, (mid + 1, back - 2), 2, POTTED_RED_TULIP);
        self.columns(f, 4, 3..back - 3, base);
        if land == "jp" {
            for (x, z) in self.c.cells(self.zone) {
                self.c.floor(x, z, END_STONE_BRICKS);
            }
        }
        // Kneeling cushions, one cell each.
        self.carpet(f, |u, v| {
            let row = v == back - 4 || v == back - 6;
            (row && (u - mid) % 2 == 0 && (u - mid).abs() < mid).then_some(RED_CARPET)
        });
    }

    fn shinto(&mut self, f: &Frame) {
        let (mid, back) = (f.width / 2, f.depth - 1);
        for (x, z) in self.c.cells(self.zone) {
            self.c.floor(x, z, SPRUCE_PLANKS);
        }
        for u in mid - 1..=mid + 1 {
            self.put_with(f, (u, back - 1), 1, top_slab(self.ctx.wood.slab));
        }
        for u in [mid - 1, mid + 1] {
            self.put_with(f, (u, back - 1), 2, candle());
        }
        self.carpet(f, |u, v| (u == mid && v < back - 2).then_some(WHITE_CARPET));
    }

    fn plain(&mut self, f: &Frame) {
        let (mid, back) = (f.width / 2, f.depth - 1);
        self.wall_benches(f, 2..back - 1);
        for u in mid - 1..=mid + 1 {
            self.put_with(f, (u, back - 2), 1, top_slab(self.ctx.wood.slab));
        }
        self.put_with(f, (mid, back - 2), 2, candle());
    }
}

/// Out of a hundred small shops, those that serve over a counter.
fn counter_shops(land: &str) -> u64 {
    match land {
        "ph" | "in" | "bd" | "np" | "lk" | "pk" | "af" => 90,
        "ng" | "gh" | "sn" | "ml" | "ci" | "ke" | "tz" | "ug" | "et" | "cd" | "cm" => 80,
        "mx" | "gt" | "co" | "ec" | "pe" | "bo" | "br" | "py" | "cl" | "it" | "es" | "pt" => 70,
        "vn" | "th" | "kh" | "la" | "mm" | "id" | "my" | "fr" | "be" | "ro" | "bg" | "rs"
        | "gr" | "al" | "mk" | "ua" | "ru" | "by" | "ge" | "am" | "az" | "ma" | "dz" | "tn"
        | "eg" => 60,
        "us" | "ca" | "au" | "nz" => 10,
        _ => 40,
    }
}

/// A small shop with its goods behind the keeper, over a counter across the room.
pub(super) fn shop(c: &mut Canvas, zone: u16, goods: Goods, ctx: &FloorCtx) -> bool {
    let Some(f) = c.frame(zone).filter(|_| ctx.look.is_some()) else {
        return false;
    };
    let b = c.bounds(zone).map_or((0, 0), |b| (b.min_x, b.min_z));
    let chance = counter_shops(country(ctx));
    if matches!(goods, Goods::Salon | Goods::Furniture | Goods::Clothes)
        || c.area(zone) > 60
        || f.width < 5
        || f.depth < 5
        || mix(b.0, b.1, 0x5_409) % 100 >= chance
    {
        return false;
    }
    let (stock, wares) = (commerce::stock(goods), commerce::wares(goods));
    let counter = commerce::counter_block(goods, ctx);
    let back = f.depth - 1;
    for (x, z) in c.cells(zone) {
        let (u, v) = f.local(x, z);
        let h = mix(x, z, ctx.seed ^ 0x5_40F);
        if v == back {
            for dy in 1..=c.headroom().min(3) {
                c.put(x, dy, z, pick(stock, h >> (dy * 4)));
            }
        } else if v == back - 2 && u < f.width - 1 {
            // The last cell is the keeper's way in.
            if c.put(x, 1, z, counter) && !wares.is_empty() && h.is_multiple_of(3) {
                c.put(x, 2, z, pick(wares, h >> 8));
            }
        } else if v == 0 && (u == 0 || u == f.width - 1) {
            // Sacks by the door.
            c.put(x, 1, z, pick(&[HAY_BALE, COMPOSTER, BARREL], h));
        }
    }
    true
}

/// Rooms to eat and drink in that look like no other country's.
pub(super) fn eatery(c: &mut Canvas, zone: u16, kind: Eatery, ctx: &FloorCtx) -> bool {
    let Some(f) = c.frame(zone).filter(|_| ctx.look.is_some()) else {
        return false;
    };
    let chain = ctx.tags.contains_key("brand");
    let area = c.area(zone);
    if chain || f.width < 5 || f.depth < 6 || area > 140 {
        return false;
    }
    let b = c.bounds(zone).map_or((0, 0), |b| (b.min_x, b.min_z));
    let draw = mix(b.0, b.1, 0xEA7) % 100;
    let hall = &mut Hall { c, zone, ctx };
    match (country(ctx), kind) {
        ("it" | "sm", Eatery::Cafe | Eatery::Bar) if draw < 60 => hall.standing_bar(&f),
        ("jp", Eatery::Restaurant | Eatery::Bar) if draw < 60 && f.width >= 6 => {
            hall.eat_counter(&f)
        }
        (
            "tr" | "al" | "xk" | "ba" | "mk" | "bg" | "gr" | "rs" | "eg" | "sy" | "jo" | "lb"
            | "iq",
            Eatery::Cafe,
        ) if draw < 60 => hall.tea_house(&f),
        _ => return false,
    }
    true
}

impl Hall<'_, '_, '_, '_> {
    /// Coffee drunk on one's feet: a counter down one side, two or three high tables.
    fn standing_bar(&mut self, f: &Frame) {
        let wood = self.ctx.wood;
        for v in 1..f.depth - 1 {
            self.put(f, (0, v), 1, BARREL);
            self.put(
                f,
                (0, v),
                2,
                if v % 2 == 0 { BREWING_STAND } else { BOOKSHELF },
            );
            if v > 1 && v < f.depth - 2 {
                self.put(f, (2, v), 1, wood.planks);
                if v % 3 == 0 {
                    self.put(f, (2, v), 2, CAKE);
                }
            }
        }
        for v in (2..f.depth - 1).step_by(3) {
            if self.put(f, (f.width - 1, v), 1, wood.fence) {
                self.put(f, (f.width - 1, v), 2, OAK_PRESSURE_PLATE);
            }
        }
    }

    /// A row of stools before the open kitchen.
    fn eat_counter(&mut self, f: &Frame) {
        let back = f.depth - 1;
        let wood = self.ctx.wood;
        for u in 0..f.width {
            let gear = [SMOKER, BARREL, FURNACE, WATER_CAULDRON][u as usize % 4];
            if gear == WATER_CAULDRON || gear == BARREL {
                self.put(f, (u, back), 1, gear);
            } else {
                self.put_with(f, (u, back), 1, facing_block(gear, f.front()));
            }
            // The cook's way in.
            if u < f.width - 1 {
                self.put(f, (u, back - 2), 1, wood.planks);
                self.put_with(f, (u, back - 3), 1, seat(wood.stairs, f.back()));
            }
        }
        // Low tables on the rest of the floor.
        for v in (2..back - 4).step_by(3) {
            for u in (1..f.width - 1).step_by(4) {
                let (x, z) = f.world(u, v);
                if self.c.is_free(x, z) && self.put_with(f, (u, v), 1, bottom_slab(wood.slab)) {
                    for d in DIRS {
                        self.c.cover(x + d.0, z + d.1, RED_CARPET);
                    }
                }
            }
        }
    }

    /// Small tables for four all over the room, the tea corner at the back.
    fn tea_house(&mut self, f: &Frame) {
        let back = f.depth - 1;
        for u in [0, 1] {
            if self.put(f, (u, back), 1, BARREL) {
                self.put(f, (u, back), 2, BREWING_STAND);
            }
        }
        let sides = [(-1, 0), (1, 0), (0, -1), (0, 1)];
        for v in (2..back).step_by(4) {
            for u in (1..f.width - 1).step_by(4) {
                table_set(self.c, f, u, v, self.ctx.wood, &sides);
            }
        }
    }
}

/// Desks and seats of a class where they are not the usual pairs; false leaves them to it.
pub(super) fn pupils(c: &mut Canvas, zone: u16, f: &Frame, ctx: &FloorCtx) -> bool {
    if ctx.look.is_none() {
        return false;
    }
    let desk = top_slab(ctx.wood.slab);
    let chair = |n| seat(ctx.wood.stairs, n);
    let hall = &mut Hall { c, zone, ctx };
    match country(ctx) {
        // Benches for two or three with their desk.
        "ng" | "gh" | "sn" | "ml" | "bf" | "ne" | "ci" | "tg" | "bj" | "cm" | "td" | "cf"
        | "cd" | "cg" | "ga" | "gn" | "gw" | "gm" | "sl" | "lr" | "mr" | "sd" | "ss" | "et"
        | "er" | "so" | "ke" | "ug" | "rw" | "bi" | "tz" | "mz" | "mw" | "zm" | "zw" | "ao"
        | "mg" | "in" | "bd" | "np" | "la" | "kh" | "mm" => {
            for v in (4..f.depth - 2).step_by(3) {
                for u in (1..f.width - 1).filter(|u| u % 4 != 0) {
                    let (seat_x, seat_z) = f.world(u, v + 1);
                    if hall.c.is_free(seat_x, seat_z) && hall.put_with(f, (u, v), 1, desk.clone()) {
                        hall.put_with(f, (u, v + 1), 1, bottom_slab(ctx.wood.slab));
                    }
                }
            }
        }
        // One desk each, the rows apart.
        "jp" | "kr" | "kp" | "cn" | "tw" | "hk" | "mo" => {
            for v in (3..f.depth - 2).step_by(3) {
                for u in (1..f.width - 1).step_by(2) {
                    let (x, z) = f.world(u, v + 1);
                    if hall.c.is_free(x, z) && hall.put_with(f, (u, v), 1, desk.clone()) {
                        hall.put_with(f, (u, v + 1), 1, chair(f.front()));
                    }
                }
            }
        }
        // Tables with chairs round them and a rug to sit on.
        "us" | "ca" | "gb" | "ie" | "au" | "nz" => {
            for v in (4..f.depth - 1).step_by(4) {
                for u in (1..f.width - 2).step_by(5) {
                    for du in 0..2 {
                        if hall.put_with(f, (u + du, v), 1, desk.clone()) {
                            hall.put_with(f, (u + du, v - 1), 1, chair(f.back()));
                            hall.put_with(f, (u + du, v + 1), 1, chair(f.front()));
                        }
                    }
                }
            }
        }
        _ => return false,
    }
    true
}

#[cfg(test)]
mod tests {
    use super::super::regional_stairs::tests::{tour, turned, Tour, TAG};
    use super::*;

    fn hall(tags: &[(&str, &str)]) -> Tour {
        let mut tags = tags.to_vec();
        tags.push(("building:levels", "1"));
        tags.push(TAG);
        tour(&turned(91, 14, 24, 0.0, &tags))
    }

    #[test]
    fn a_hall_of_every_faith_can_be_walked() {
        for (building, religion, branch, piece) in [
            ("mosque", "muslim", "", "quartz_stairs"),
            ("church", "christian", "romanian_orthodox", "gold_block"),
            ("church", "christian", "reformed", "oak_fence"),
            ("temple", "sikh", "", "white_wool"),
            ("temple", "hindu", "", "chiseled_stone_bricks"),
            ("temple", "buddhist", "", "gold_block"),
            ("shrine", "shinto", "", "white_carpet"),
            ("temple", "bahai", "", "candle"),
        ] {
            let t = hall(&[
                ("building", building),
                ("religion", religion),
                ("denomination", branch),
            ]);
            let (all, there) = t.ground;
            assert!(
                all > 60 && there * 10 >= all * 9,
                "{religion} {branch}: {there} of {all}"
            );
            let has = |n: &str| t.blocks.keys().any(|k| k.contains(n));
            assert!(has(piece), "{religion} {branch}: no {piece}");
        }
    }

    #[test]
    fn a_gurdwara_keeps_no_statue() {
        let t = hall(&[("building", "temple"), ("religion", "sikh")]);
        assert!(!t.blocks.contains_key("chiseled_quartz_block"));
    }

    #[test]
    fn the_country_speaks_where_the_tags_are_silent() {
        let none = HashMap::new();
        assert_eq!(creed(Faith::Christian, &none, "ro"), Some(Creed::Orthodox));
        assert_eq!(creed(Faith::Christian, &none, "it"), None);
        let greek_catholic = HashMap::from([("denomination".into(), "greek_catholic".into())]);
        assert_eq!(creed(Faith::Christian, &greek_catholic, "ro"), None);
        assert_eq!(creed(Faith::Other, &none, "th"), Some(Creed::Theravada));
        assert_eq!(to_mecca("tr"), (0, 1));
        assert_eq!(to_mecca("pk"), (-1, 0));
    }

    #[test]
    fn the_country_comes_from_the_place_not_the_name_of_its_style() {
        let school = |land: &str| {
            let look = format!("0 3 2 4 {land}");
            let t = tour(&turned(
                92,
                30,
                14,
                0.0,
                &[
                    ("building", "school"),
                    ("building:levels", "1"),
                    (regional::TAG, &look),
                ],
            ));
            t.blocks
        };
        assert_ne!(school("gh"), school("us"));
        assert_ne!(school("gh"), school("jp"));
    }
}
