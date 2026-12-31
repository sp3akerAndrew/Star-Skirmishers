//! Buying and refitting ships, their stats, match income, and how the computer designs its fleet.
use crate::catalog::{hull, Item, Item::*, Kind, ALL, FACTIONS, ITEMS, MAX_LEVEL, SHUTTLE};
use serde::{Deserialize, Serialize};

pub const HULL_PRICE: i32 = 250;
pub const ROUNDS: usize = 5;

/// The level of each item, 0 if it is not installed.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Levels(pub [u8; ITEMS]);
impl std::ops::Index<Item> for Levels {
    type Output = u8;
    fn index(&self, i: Item) -> &u8 {
        &self.0[i as usize]
    }
}
impl std::ops::IndexMut<Item> for Levels {
    fn index_mut(&mut self, i: Item) -> &mut u8 {
        &mut self.0[i as usize]
    }
}
impl Levels {
    pub fn iter(&self) -> impl Iterator<Item = (Item, u8)> + '_ {
        ALL.into_iter().map(|i| (i, self[i])).filter(|(_, l)| *l > 0)
    }
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Ship {
    pub id: u8,
    /// Index of the faction. Training ships have none.
    pub fac: Option<u8>,
    pub kills: u32,
    pub name: String,
    pub levels: Levels,
    /// Levels from earlier skirmishes, which sell at half price.
    pub paid: Levels,
    pub old: bool,
    /// Weapons and abilities in the order of their keys.
    pub w: Vec<Item>,
    pub a: Vec<Item>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Fleet {
    pub cash: i32,
    /// The most that one ship may cost.
    pub cap: i32,
    /// No limit on slots.
    pub free: bool,
    pub fac: Option<u8>,
    pub ships: Vec<Option<Ship>>,
}

pub fn gift(fac: Option<u8>) -> Option<Item> {
    fac.and_then(|f| FACTIONS.get(f as usize)).map(|f| f.free)
}

impl Ship {
    pub fn title(&self) -> &str {
        if self.name.is_empty() { hull(self.id).name } else { &self.name }
    }
    pub fn gift(&self) -> Option<Item> {
        gift(self.fac)
    }
    pub fn price(&self, item: Item, level: u8) -> i32 {
        if level == 1 && self.gift() == Some(item) {
            return 0;
        }
        i32::from(level) * 100
    }
    fn total(&self, levels: &Levels) -> i32 {
        levels.iter().map(|(item, l)| (1..=l).map(|j| self.price(item, j)).sum::<i32>()).sum()
    }
    pub fn investment(&self) -> i32 {
        HULL_PRICE + self.total(&self.levels)
    }
    pub fn refund(&self) -> i32 {
        self.investment() - if self.old { HULL_PRICE / 2 } else { 0 } - self.total(&self.paid) / 2
    }
    pub fn slots(&mut self, kind: Kind) -> Option<&mut Vec<Item>> {
        match kind {
            Kind::Weapon => Some(&mut self.w),
            Kind::Ability => Some(&mut self.a),
            Kind::System => None,
        }
    }
    pub fn stats(&self) -> Stats {
        Stats::of(self)
    }
}

pub fn result_goal(n: usize) -> usize {
    n.div_ceil(2)
}

impl Fleet {
    pub fn new(cap: i32, slots: usize, free: bool, fac: Option<u8>) -> Fleet {
        Fleet { cash: 0, cap, free, fac, ships: vec![None; slots] }
    }
    pub fn standard(fac: u8) -> Fleet {
        Fleet::new(2000, 6, false, Some(fac))
    }
    pub fn ship(&self, i: usize) -> Option<&Ship> {
        self.ships.get(i)?.as_ref()
    }
    pub fn first(&self) -> Option<usize> {
        self.ships.iter().position(Option::is_some)
    }
    pub fn count(&self) -> usize {
        self.ships.iter().flatten().count()
    }
    pub fn purchase(&mut self, i: usize, id: u8) -> bool {
        if i >= self.ships.len() || self.ships[i].is_some() || self.cash < HULL_PRICE || id > SHUTTLE {
            return false;
        }
        let mut b = Ship { id, fac: self.fac, ..Ship::default() };
        if let Some(item) = b.gift() {
            b.levels[item] = 1;
        }
        self.ships[i] = Some(b);
        self.cash -= HULL_PRICE;
        true
    }
    /// Makes purchases permanent when a skirmish begins.
    pub fn commit(&mut self) {
        for b in self.ships.iter_mut().flatten() {
            b.paid = b.levels;
            b.old = true;
        }
    }
    pub fn sell(&mut self, i: usize) -> bool {
        let Some(b) = self.ships.get_mut(i).and_then(Option::take) else { return false };
        self.cash += b.refund();
        true
    }
    /// Why this fleet cannot fight, if it cannot.
    pub fn problem(&self) -> Option<String> {
        if self.count() == 0 {
            return Some("ADD A HULL FIRST".into());
        }
        let i = self.ships.iter().position(|b| b.as_ref().is_some_and(|b| b.w.is_empty()))?;
        Some(format!("ARM SHIP {} FIRST", i + 1))
    }
    /// Why a level cannot be bought or sold, if it cannot.
    pub fn reason(&self, i: usize, item: Item, up: bool) -> Option<String> {
        let Some(b) = self.ship(i) else { return Some("SELECT A HULL".into()) };
        let l = b.levels[item];
        if !up {
            return match l {
                0 => Some("NOT INSTALLED".into()),
                1 if b.gift() == Some(item) => Some("FREE FACTION SYSTEM".into()),
                _ => None,
            };
        }
        if l >= MAX_LEVEL {
            return Some("MAXIMUM LEVEL".into());
        }
        let cost = b.price(item, l + 1);
        let over = b.investment() + cost - self.cap;
        if over > 0 {
            return Some(format!("SHIP LIMIT / {over} CR OVER"));
        }
        if l == 0 && !self.free {
            match item.kind() {
                Kind::Weapon if b.w.len() >= hull(b.id).weapons => return Some("WEAPON SLOTS FULL".into()),
                Kind::Ability if b.a.len() >= hull(b.id).abilities => return Some("ABILITY SLOTS FULL".into()),
                _ => {}
            }
        }
        (self.cash < cost).then(|| format!("NEED {} MORE CR", cost - self.cash))
    }
    pub fn change_level(&mut self, i: usize, item: Item, up: bool) -> bool {
        if self.reason(i, item, up).is_some() {
            return false;
        }
        let Some(b) = self.ships[i].as_mut() else { return false };
        let l = b.levels[item];
        if up {
            self.cash -= b.price(item, l + 1);
            b.levels[item] = l + 1;
            if l == 0 {
                if let Some(slots) = b.slots(item.kind()) {
                    slots.push(item);
                }
            }
        } else {
            let price = b.price(item, l);
            if b.paid[item] == l {
                b.paid[item] -= 1;
                self.cash += price / 2;
            } else {
                self.cash += price;
            }
            b.levels[item] = l - 1;
            if l == 1 {
                if let Some(slots) = b.slots(item.kind()) {
                    slots.retain(|k| *k != item);
                }
            }
        }
        true
    }
}

/// Percent of extra mass.
pub fn extra_mass(item: Item, l: u8) -> i32 {
    let l = i32::from(l);
    if l == 0 {
        return 0;
    }
    let first = match item {
        S4 => return 5 * l,
        S5 | S6 | S7 => return l + 1,
        S1 | S2 | S3 | W3 | W14 | W8 | W12 => return 0,
        W2 | W10 | W11 | W15 => 9,
        A16 | A8 => 8,
        A1 | A7 => 10,
        A11 => 12,
        A13 => 8,
        A3 | A14 => 30,
        W17 => 50,
        _ => 5,
    };
    first + l - 1
}

/// A ship's abilities with everything that is installed.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Stats {
    pub load: f64,
    pub base: f64,
    pub v: f64,
    pub a: f64,
    pub r: f64,
    pub m: f64,
    pub w: f64,
    pub h: f64,
    pub sectors: usize,
    pub hp: f64,
    pub bat: f64,
    pub regen: f64,
    pub shield: f64,
    pub damage: f64,
}
impl Stats {
    fn of(b: &Ship) -> Stats {
        let h = hull(b.id);
        let level = |item| f64::from(b.levels[item]);
        let load = f64::from(b.levels.iter().map(|(item, l)| extra_mass(item, l)).sum::<i32>());
        let is = |fac, yes: f64| if b.fac == Some(fac) { yes } else { 1.0 };
        Stats {
            load,
            base: h.battery,
            v: h.v * (1.0 + 0.1 * level(S1)) * (1.0 - 0.003 * load) * is(3, 0.95),
            a: h.a * (1.0 + 0.15 * level(S2)) * 0.1f64.max(1.0 - 0.005 * load),
            r: h.r * (1.0 + 0.1 * level(S3)) * (1.0 - 0.002 * load) * is(1, 0.95),
            m: h.m * (1.0 + load / 100.0),
            w: h.w,
            h: h.h,
            sectors: h.sectors,
            hp: (h.hp + 20.0 * level(S4)) * is(2, 0.95),
            bat: h.battery + 20.0 * level(S5),
            regen: [10.0, 13.0, 16.0, 18.0, 20.0][b.levels[S6].min(4) as usize],
            shield: if b.levels[S7] > 0 { 2.0 + level(S7) } else { 0.0 },
            damage: is(0, 0.95),
        }
    }
}

/// In a history of winners, a skirmish that nobody won.
pub const TIE: u8 = 2;

/// Credits for the next skirmish. `history` holds the winner of each one so far. A tie breaks a streak.
pub fn income(history: &[u8], i: u8) -> i32 {
    match history {
        [] => 1000,
        [.., last] if *last != i => 1000,
        [_] | [.., TIE, _] => 1100,
        [.., before, _] => if *before == i { 1050 } else { 1200 },
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Standing {
    pub score: [u32; 2],
    pub winner: Option<u8>,
    pub complete: bool,
    /// Skirmishes that somebody won. Ties don't use up the match.
    pub played: usize,
    /// The match was decided just now, but there are skirmishes left.
    pub offer: bool,
}
pub fn standing(history: &[u8], n: usize) -> Standing {
    let (mut score, mut winner, mut won_at) = ([0; 2], None, 0);
    let mut played = 0;
    for &i in history.iter().filter(|&&i| i != TIE) {
        played += 1;
        score[i as usize] += 1;
        if winner.is_none() && score[i as usize] as usize == result_goal(n) {
            winner = Some(i);
            won_at = played;
        }
    }
    Standing { score, winner, played, complete: played >= n, offer: won_at > 0 && won_at == played && won_at < n }
}

/// Hull and preferred purchases, with each plan subject to the normal rules.
type Plan = (u8, &'static str);
pub const STYLES: usize = 16;
const STRATEGIES: [Plan; STYLES] = [
    (0, "w1 w1 w1 w14 s1 s6 s7 w1 s1 s2 s5 s6 w1"),
    (2, "w2 w15 s7 s4 s2 w2 s6 w15 w15 w15 a11 s5 w7 s1"),
    (1, "w2 w9 a16 s7 s4 s6 w3 s5 a3 w2 w3 s7 s6 a11"),
    (0, "w7 a1 a1 s2 w7 w7 s1 a1 w14 s7 s5 s6 w7"),
    (2, "w14 s7 w1 w1 s1 w1 s6 w13 s5 s4 s3 a7"),
    (2, "w14 w2 s7 s2 s6 s1 s4 a7 w1 w1 w1 s5 s6 s7"),
    (1, "w11 w6 w11 w11 s6 s7 s4 a16 s5 w6 w6 a11"),
    (1, "w13 w3 a3 s7 s6 w13 w13 s5 s4 a16 s3 a3"),
    (0, "w12 w12 s1 w6 s6 s7 w12 s1 s2 a7 s5 s4"),
    (2, "w4 w4 w4 w6 s7 a8 s4 w4 s2 s6 w6 w6"),
    (1, "w10 w10 w10 a16 w6 s7 s6 s5 s3 w10 w10 a7"),
    (0, "w8 w8 a1 s1 s2 w8 s7 s4 w8 w8 w6 s6"),
    (2, "w17 s5 s6 w17 s2 w14 w17 s5 s7 s6 w17"),
    (2, "w2 a13 s6 w2 a13 s2 w2 w14 a13 s6 a13"),
    (0, "w7 w7 a12 s1 s2 w7 s6 a12 s4 a12 w14"),
    (1, "w2 w9 a14 s5 s6 w2 a14 s4 a14 s2 a14"),
];

/// What the computer knows about its opponent from earlier skirmishes.
#[derive(Clone, Copy, Debug, Default)]
pub struct Seen {
    pub items: u32,
    pub outranged: bool,
}
impl Seen {
    fn has(self, item: Item) -> bool {
        self.items & item.bit() != 0
    }
}

pub fn parse_items(seq: &str) -> impl Iterator<Item = Item> + '_ {
    seq.split_whitespace().filter_map(Item::parse)
}

fn fill(f: &mut Fleet, i: usize, seq: &str) {
    for item in parse_items(seq) {
        f.change_level(i, item, true);
    }
}

fn new_ship(f: &mut Fleet, (id, seq): Plan, seen: Seen, skill: u8) -> bool {
    let Some(i) = f.ships.iter().position(Option::is_none) else { return false };
    if f.cash < 350 || f.cap < 350 || !f.purchase(i, id) {
        return false;
    }
    let (first, rest) = seq.split_once(' ').unwrap_or((seq, ""));
    if !Item::parse(first).is_some_and(|item| f.change_level(i, item, true)) {
        f.sell(i);
        return false;
    }
    if skill > 0 {
        if seen.has(W11) || seen.has(W1) {
            f.change_level(i, A16, true);
        }
        if seen.has(A1) {
            f.change_level(i, W9, true);
        }
        if seen.has(A8) {
            f.change_level(i, A7, true);
        }
        if seen.has(W2) {
            f.change_level(i, A11, true);
        }
    }
    fill(f, i, rest);
    true
}

pub fn build_cpu(f: &mut Fleet, style: usize, round: usize, seen: Seen, skill: u8) {
    let counter = skill > 0 && seen.outranged;
    let counter_plan: Plan = [(0, "w1 w1 w1 s1 s2"), (2, "w11 w4 s6 s7 a3"), (0, "w4 w1 s1 s1 s7")][style % 3];
    if f.count() == 0 {
        new_ship(f, if style == 4 { (2, "w14 s7 s6") } else { STRATEGIES[style] }, seen, skill);
    }
    if counter && f.cash >= 350 && f.count() < f.ships.len() {
        new_ship(f, counter_plan, seen, skill);
    } else if (round > 1 || style == 4) && f.count() < round.max(2) {
        let plan = STRATEGIES[(style + f.count() * 5) % STYLES];
        new_ship(f, plan, seen, skill);
    }
    for _ in 0..4 {
        for i in 0..f.ships.len() {
            if f.ships[i].is_none() {
                continue;
            }
            if counter {
                fill(f, i, "w1 w11 w4 s1");
            }
            if skill > 0 && seen.has(W9) {
                fill(f, i, "a16 s7");
            }
            for item in f.ships[i].as_ref().map(|b| b.w.clone()).unwrap_or_default() {
                f.change_level(i, item, true);
            }
            fill(f, i, "s7 s6 s4 s5 s1 s2 s3 a11 a7 a3 w14 w2 w3");
        }
    }
    while f.cash >= 350 && f.count() < f.ships.len() {
        let plan = STRATEGIES[(style + 5 * f.count()) % STYLES];
        if !new_ship(f, plan, seen, skill) {
            break;
        }
    }
    f.commit();
}
