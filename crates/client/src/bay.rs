//! The design bay, where a pilot buys and refits the ships of a fleet.
use crate::app::{character, Mode, Screen, Ui, ACTIONS};
use crate::canvas::{rgb, rgba, Ink, MISSILE, WEAPONS};
use crate::draw::*;
use crate::platform;
use crate::training::tactic;
use serde::{Deserialize, Serialize};
use shared::catalog::{hull, list, spec, Item, Item::*, Kind, ALL, FACTIONS, HULL_ORDER, MAX_LEVEL, TABS};
use shared::combat::Pilot;
use shared::edits::NAME_LENGTH;
use shared::fleet::{extra_mass, Fleet, Ship, Stats, HULL_PRICE};
use shared::math::PI;
use shared::sight::items;
use std::collections::BTreeMap;

const PLENTY: i32 = 9_999_999;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Modal {
    Hull,
    Sell,
    Ready,
    Name,
    Intel,
    Demo,
    Plans,
    Review,
}

/// A saved design, in the form that the JavaScript version stores too.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Plan {
    id: u8,
    /// Missing in plans from older versions.
    fac: Option<i32>,
    name: String,
    levels: BTreeMap<String, u8>,
    w: Vec<String>,
    a: Vec<String>,
}
impl Plan {
    fn of(b: &Ship) -> Plan {
        let names = |items: &[Item]| items.iter().map(|i| i.id().to_string()).collect();
        Plan {
            id: b.id, fac: Some(b.fac.map_or(-1, i32::from)), name: b.name.clone(),
            levels: b.levels.iter().map(|(i, l)| (i.id().to_string(), l)).collect(), w: names(&b.w), a: names(&b.a),
        }
    }
    fn title(&self) -> String {
        if self.name.is_empty() { hull(self.id.min(2)).name.into() } else { self.name.clone() }
    }
}
/// What loading a plan into the current slot would do.
#[derive(Clone, Default)]
struct Preview {
    fleet: Option<Fleet>,
    error: String,
    notes: Vec<String>,
}

pub struct Bay {
    /// The side whose fleet is open, and its selected slot.
    pub dock: usize,
    pub ship: usize,
    tab: usize,
    pick: Item,
    pub undo: Vec<(Fleet, usize)>,
    pub base: Fleet,
    /// The first of two items that trade keys.
    swap: Option<Item>,
    pub modal: Option<Modal>,
    notice: String,
    until: f64,
    plans: Vec<Option<Plan>>,
    page: usize,
    candidate: Preview,
    name: String,
}
impl Bay {
    pub fn new() -> Bay {
        let saved = |key| platform::load(key).and_then(|t| serde_json::from_str::<Vec<Option<Plan>>>(&t).ok());
        let mut plans = saved("ss11-plans111").or_else(|| saved("ss11-plans")).unwrap_or_default();
        plans.resize(10, None);
        Bay {
            dock: 0, ship: 0, tab: 0, pick: W14, undo: Vec::new(), base: Fleet::default(), swap: None, modal: None, notice: String::new(),
            until: 0.0, plans, page: 0, candidate: Preview::default(), name: String::new(),
        }
    }
    fn save_plans(&self) -> bool {
        platform::store("ss11-plans111", &serde_json::to_string(&self.plans).unwrap_or_default())
    }
}

fn preview(fleet: &Fleet, slot: usize, plan: &Plan) -> Preview {
    let fail = |error: &str| Preview { error: error.into(), ..Preview::default() };
    if plan.id > 2 {
        return fail("INVALID HULL");
    }
    let mut f = fleet.clone();
    let (mut levels, mut notes) = (shared::fleet::Levels::default(), Vec::new());
    let (mut weapons, mut abilities) = (Vec::new(), Vec::new());
    if plan.fac.is_none() {
        notes.push("LEGACY PLAN / HULL AND LEVELS MIGRATED".to_string());
    }
    let theirs = shared::fleet::gift(plan.fac.and_then(|f| u8::try_from(f).ok()));
    for id in plan.w.iter().chain(&plan.a).map(String::as_str).chain(list(2).iter().map(|i| i.id())) {
        let mut l = plan.levels.get(id).copied().unwrap_or(0);
        let item = if id == "w16" { Some(A16) } else { Item::parse(id) };
        if item.is_some() && item == theirs && shared::fleet::gift(f.fac) != item && l == 1 {
            l = 0;
        }
        if l == 0 {
            continue;
        }
        let Some(item) = item else { return fail("INVALID UPGRADE") };
        if id == "w16" {
            notes.push("POINT DEFENSE MOVES TO ABILITIES".into());
        }
        if l > MAX_LEVEL {
            notes.push(format!("{} V TO IV", item.info().name));
        }
        if levels[item] == 0 {
            match item.kind() {
                Kind::Weapon => weapons.push(item),
                Kind::Ability => abilities.push(item),
                Kind::System => {}
            }
        }
        levels[item] = l.min(MAX_LEVEL);
    }
    if weapons.is_empty() {
        notes.push("ADD A WEAPON BEFORE DEPLOYMENT".into());
    }
    if f.ship(slot).is_some_and(|b| b.id != plan.id) {
        f.sell(slot);
    }
    // Without limits first. What it costs and whether it fits is checked afterwards.
    let (cash, cap, free) = (f.cash, f.cap, f.free);
    f.cash = PLENTY;
    if f.ship(slot).is_none() {
        f.purchase(slot, plan.id);
    }
    if let Some(gift) = shared::fleet::gift(f.fac) {
        levels[gift] = levels[gift].max(1);
    }
    (f.cap, f.free) = (PLENTY, true);
    for up in [false, true] {
        for item in ALL {
            while f.ship(slot).is_some_and(|b| if up { b.levels[item] < levels[item] } else { b.levels[item] > levels[item] }) {
                if !f.change_level(slot, item, up) {
                    return fail(if up { "INVALID LEVEL" } else { "CANNOT REMOVE SYSTEM" });
                }
            }
        }
    }
    (f.cap, f.free, f.cash) = (cap, free, cash - (PLENTY - f.cash));
    let money = f.cash;
    let Some(b) = f.ships[slot].as_mut() else { return fail("INVALID HULL") };
    (b.w, b.a, b.name) = (weapons, abilities, cut(&plan.name, NAME_LENGTH).to_string());
    let over = b.investment() - cap;
    let error = if !free && b.w.len() > hull(b.id).weapons {
        "TOO MANY WEAPONS".into()
    } else if !free && b.a.len() > hull(b.id).abilities {
        "TOO MANY ABILITIES".into()
    } else if over > 0 {
        format!("OVER CAP BY {over} CR")
    } else if money < 0 {
        format!("NEED {} MORE CR", -money)
    } else {
        String::new()
    };
    Preview { fleet: Some(f), error, notes }
}

/// The numbers of an item, for the comparison of two levels.
fn properties(id: Item, st: &Stats, l: u8) -> Vec<(&'static str, String)> {
    let one = |name, v| vec![(name, number(v, 2))];
    let q = spec(id, l.max(1), st.base);
    let mut rows = match id {
        S1 => return one("SPEED", st.v),
        S2 => return one("ACCELERATION", st.a),
        S3 => return one("TURN", st.r),
        S4 => return vec![("HULL HP", number(st.hp, 2)), ("MASS", number(st.m, 2)), ("ACCELERATION", number(st.a, 2))],
        S5 => return one("BATTERY", st.bat),
        S6 => return one("ENERGY / S", st.regen),
        S7 => return vec![("SECTORS", st.sectors.to_string()), ("HITS / SECTOR", number(st.shield, 2))],
        _ => Vec::new(),
    };
    let damage = if id.is_weapon() { st.damage } else { 1.0 };
    if q.d > 0.0 {
        let name = match id {
            W4 => "DIRECT HIT",
            _ if q.drain > 0.0 => "DAMAGE / S",
            W10 => "MAX DAMAGE",
            W15 => "BASE DAMAGE",
            W14 | W7 | W6 => "DAMAGE EACH",
            _ => "DAMAGE",
        };
        rows.push((name, number(q.d * damage, 3)));
    }
    if q.r > 0.0 {
        rows.push((if id == W9 { "SENSOR" } else { "RANGE" }, number(q.r, 2)));
    }
    let mut energy = if q.e > 0.0 { number(q.e, 1) } else { String::new() };
    if q.drain > 0.0 {
        energy += &format!("{}{}/S", if q.e > 0.0 { " + " } else { "" }, number(q.drain, 1));
    }
    rows.push(("ENERGY", energy));
    if id == W1 {
        rows.push(("TRACKING", ["NONE", "NONE", "NONE", "LIGHT", "HIGH"][q.l.min(4) as usize].into()));
    } else if q.n > 1 {
        rows.push(if id == W4 { ("SHARDS X DMG", format!("{} X {}", q.n, number(7.0 * st.damage, 2))) } else { ("COUNT", q.n.to_string()) });
    } else if q.duration > 0.0 {
        let text = if q.duration.is_infinite() { "POWERED".into() } else { format!("{} S", q.duration) };
        rows.push((if id == W10 { "CHARGE" } else { "DURATION" }, text));
    } else if q.force > 0.0 {
        rows.push((if id == W6 { "TURN RAD/S" } else { "PULL" }, number(q.force, 2)));
    } else if q.v > 0.0 {
        rows.push(("VELOCITY", number(q.v, 2)));
    } else if q.c > 0.0 {
        rows.push(("RELOAD", format!("{} S", q.c)));
    }
    if l == 0 {
        rows.iter_mut().for_each(|r| r.1 = "-".into());
    }
    rows
}

impl Ui {
    fn bay_fleet(&mut self) -> &mut Fleet {
        &mut self.fleets[self.bay.dock]
    }
    fn say(&mut self, text: &str) {
        self.bay.notice = text.into();
        self.bay.until = self.clock + 2.0;
    }
    pub fn select_ship(&mut self, i: usize) {
        self.bay.ship = i;
        self.bay.swap = None;
        self.bay.modal = None;
        self.bay.until = 0.0;
    }
    pub fn start_bay(&mut self, i: usize) {
        self.bay.dock = i;
        self.bay.undo.clear();
        self.bay.base = self.fleets[i].clone();
        self.bay.tab = 0;
        self.bay.pick = W14;
        let first = self.fleets[i].first();
        self.select_ship(first.unwrap_or(0));
        if first.is_none() {
            self.bay.modal = Some(Modal::Hull);
        }
        self.go(Screen::Bay);
    }
    fn snapshot(&mut self) {
        let now = (self.bay_fleet().clone(), self.bay.ship);
        self.bay.undo.push(now);
    }
    fn undo_draft(&mut self) {
        if let Some((f, i)) = self.bay.undo.pop() {
            *self.bay_fleet() = f;
            self.select_ship(i);
        }
    }
    fn reset_draft(&mut self) {
        self.snapshot();
        let base = self.bay.base.clone();
        let first = base.first().unwrap_or(0);
        *self.bay_fleet() = base;
        self.select_ship(first);
    }
    fn edit_item(&mut self, item: Item, up: bool) {
        self.bay.pick = item;
        self.bay.swap = None;
        let slot = self.bay.ship;
        if let Some(why) = self.bay_fleet().reason(slot, item, up) {
            return self.say(&why);
        }
        self.snapshot();
        self.bay_fleet().change_level(slot, item, up);
        self.bay.until = 0.0;
    }
    /// The first click chooses an item, and a second one trades keys with another of its kind.
    fn slot_select(&mut self, item: Item) {
        let slot = self.bay.ship;
        let Some(mut b) = self.bay_fleet().ship(slot).cloned() else { return };
        let Some(items) = b.slots(item.kind()) else { return };
        let place = |k: Item| items.iter().position(|i| *i == k);
        let other = self.bay.swap.filter(|k| k.kind() == item.kind());
        if let Some(k) = other {
            if let (Some(i), Some(j)) = (place(item), place(k)) {
                if i != j {
                    items.swap(i, j);
                    self.snapshot();
                    self.bay_fleet().ships[slot] = Some(b);
                }
            }
            self.bay.swap = None;
        } else {
            self.bay.swap = (items.len() > 1).then_some(item);
        }
        self.bay.tab = item.kind() as usize;
        self.bay.pick = item;
    }
    fn save_name(&mut self) {
        self.snapshot();
        let (slot, name) = (self.bay.ship, self.bay.name.trim().to_string());
        if let Some(b) = self.bay_fleet().ships[slot].as_mut() {
            b.name = name;
        }
        self.bay.modal = None;
    }
    fn open_plans(&mut self) {
        self.bay.modal = Some(Modal::Plans);
        self.bay.page = 0;
        self.bay.until = 0.0;
    }
    fn apply_plan(&mut self) {
        if let Some(f) = self.bay.candidate.fleet.take() {
            self.snapshot();
            *self.bay_fleet() = f;
            self.bay.modal = None;
            self.bay.swap = None;
            self.say("BLUEPRINT APPLIED / UNDO TO REVERT");
        }
    }

    /// Typing the name of a ship. Tells whether it used the key.
    pub fn bay_name_key(&mut self, code: &str) -> bool {
        if self.bay.modal != Some(Modal::Name) || matches!(code, "Tab" | "Escape") {
            return false;
        }
        match code {
            "Enter" => self.save_name(),
            "Backspace" => {
                self.bay.name.pop();
            }
            _ if self.bay.name.len() < NAME_LENGTH => self.bay.name.extend(name_letter(code)),
            _ => {}
        }
        true
    }
    pub fn bay_key(&mut self, code: &str) {
        if self.bay.modal.is_some() {
            return;
        }
        let items = list(self.bay.tab);
        let at = items.iter().position(|i| *i == self.bay.pick).unwrap_or(0);
        match code {
            "ArrowLeft" | "ArrowRight" => self.open_tab((self.bay.tab + if code == "ArrowLeft" { 2 } else { 1 }) % 3),
            "ArrowUp" => self.bay.pick = items[(at + items.len() - 1) % items.len()],
            "ArrowDown" => self.bay.pick = items[(at + 1) % items.len()],
            "Enter" => self.edit_item(self.bay.pick, true),
            "Minus" | "NumpadSubtract" => self.edit_item(self.bay.pick, false),
            _ => {}
        }
    }
    fn open_tab(&mut self, tab: usize) {
        self.bay.tab = tab;
        self.bay.pick = list(tab)[0];
        self.bay.swap = None;
        self.bay.until = 0.0;
    }

    fn badge(&mut self, id: Item, x: f64, y: f64, k: f64) {
        const ROWS: [(Item, [f64; 2]); 14] = [
            (W2, [222.0, 214.0]), (W3, [264.0, 255.0]), (W4, [307.0, 296.0]), (W7, [396.0, 378.0]), (W8, [440.0, 419.0]), (W9, [484.0, 461.0]),
            (W10, [527.0, 501.0]), (W11, [570.0, 541.0]), (W12, [611.0, 581.0]), (W13, [650.0, 621.0]), (W14, [688.0, 661.0]),
            (W15, [728.0, 703.0]), (A16, [767.0, 744.0]), (W1, [0.0, 0.0]),
        ];
        let sheet = usize::from(self.faction[self.bay.dock] == 1);
        let c = faction_ink(self.faction[self.bay.dock]);
        self.c.save();
        self.c.translate(x, y);
        self.c.scale(k);
        if id == W1 {
            self.c.picture(MISSILE + sheet, None, if sheet > 0 { [-32.0, -9.0, 64.0, 18.0] } else { [-32.0, -11.0, 64.0, 22.0] });
        } else if let Some((_, row)) = ROWS.iter().find(|r| r.0 == id) {
            let wide = self.c.size(WEAPONS + sheet).0;
            self.c.picture(WEAPONS + sheet, Some([0.0, row[sheet] - 166.0, wide, 32.0]), [-33.0, -11.0, 66.0, 22.0]);
        } else {
            self.symbol(id, c);
        }
        self.c.restore();
    }
    fn symbol(&mut self, id: Item, c: Ink) {
        match id {
            W6 => {
                let parts = [
                    (-21, 6, 33, 4, 0x697994), (-17, -6, 19, 13, 0x536a89), (-13, -9, 13, 3, 0xa6e4ff), (-11, -5, 17, 9, 0xb0c6da),
                    (-10, -3, 8, 5, 0x415677), (4, -4, 22, 7, 0x637495), (5, -3, 21, 2, 0xfff6dd), (23, -5, 7, 9, 0xa0afc2),
                    (8, -1, 2, 4, 0x060b14), (12, -1, 2, 4, 0x060b14), (16, -1, 2, 4, 0x060b14), (20, -1, 2, 4, 0x060b14), (-18, -3, 4, 5, 0xffc54c),
                ];
                for (x, y, w, h, ink) in parts {
                    self.rect(x.into(), y.into(), w.into(), h.into(), rgb(ink));
                }
            }
            A1 => (0..6).map(f64::from).for_each(|j| self.rect(-j * 2.0, j * 4.0 - 10.0, 4.0 * j + 2.0, 2.0, c)),
            A3 => {
                for j in [-1.0, 0.0, 1.0] {
                    (0..19).map(|n| f64::from(n) * 2.0 - 18.0).for_each(|n| self.rect(n, j * (n + 18.0) * 0.27, 2.0, 2.0, c));
                }
            }
            A7 => [4.0, 8.0, 11.0].into_iter().for_each(|r| self.c.circle(0.0, 0.0, r, c)),
            A8 => (0..36).map(f64::from).for_each(|j| self.rect(j - 18.0, (j * 0.4).sin() * 9.0, 2.0, 2.0, rgb(0x6ffaff))),
            A11 => {
                self.c.circle(0.0, 0.0, 11.0, c);
                self.star(0.0, 0.0, 6.0, WHITE);
            }
            S1 | S2 => {
                for i in 0..if id == S1 { 3 } else { 2 } {
                    for j in -4..=4 {
                        self.rect(f64::from(i * 11 - 6 - 2 * i32::abs(j)), f64::from(j * 2), 5.0, 3.0, c);
                    }
                }
            }
            S3 => {
                self.c.circle(0.0, 0.0, 9.0, c);
                self.rect(8.0, -5.0, 5.0, 8.0, WHITE);
                self.rect(4.0, -5.0, 5.0, 3.0, WHITE);
            }
            S4 => {
                for x in [-15.0, -5.0, 5.0] {
                    self.panel(x, -8.0, 10.0, 16.0, c, rgb(0x59677a));
                    self.rect(x + 1.0, -6.0, 7.0, 3.0, WHITE);
                }
            }
            S5 => {
                self.panel(-17.0, -9.0, 32.0, 18.0, c, DARK);
                [-13.0, -6.0, 1.0, 8.0].into_iter().for_each(|i| self.rect(i, -5.0, 5.0, 10.0, JADE));
                self.rect(15.0, -3.0, 3.0, 6.0, c);
            }
            S6 => {
                self.rect(-16.0, -7.0, 32.0, 14.0, rgb(0x68778d));
                for i in (-13..16).step_by(5).map(f64::from) {
                    self.rect(i, -9.0, 3.0, 18.0, rgb(0xd97e39));
                    self.rect(i, -7.0, 3.0, 4.0, GOLD);
                }
                self.rect(-19.0, -2.0, 38.0, 4.0, c);
            }
            S7 => {
                for _ in 0..4 {
                    self.c.rotate(PI / 2.0);
                    (0..14).map(|i| 0.14 + f64::from(i) * 0.1).for_each(|i| self.rect(10.0 * i.cos(), 10.0 * i.sin(), 2.0, 2.0, c));
                }
            }
            _ => {}
        }
    }

    fn inspect(&mut self, f: &Fleet, b: &Ship, id: Item, accent: Ink) {
        let (info, level) = (id.info(), b.levels[id]);
        let limit = level >= MAX_LEVEL;
        let system = id.kind() == Kind::System;
        let mut better = b.clone();
        better.levels[id] = (level + 1).min(MAX_LEVEL);
        let (now, next) = (b.stats(), better.stats());
        self.txt(info.name, 839.0, 90.0, WHITE, 3.0);
        let state = if level > 0 { format!("LV {level} / {MAX_LEVEL}") } else if system { "STOCK".into() } else { "NOT INSTALLED".into() };
        self.txt(&state, 840.0, 132.0, accent, 2.0);
        if system {
            self.badge(id, 1130.0, 146.0, 2.5);
        } else {
            self.show_demo(id, [1014.0, 116.0, 238.0, 61.0]);
            if self.hot(1014.0, 116.0, 238.0, 61.0, |ui| ui.bay.modal = Some(Modal::Demo)) {
                self.rect(1014.0, 116.0, 238.0, 61.0, rgba(0xffffff28));
            }
            self.txt("L1 / ENLARGE", 842.0, 161.0, DIM, 2.0);
        }
        self.txt(info.desc, 840.0, 184.0, PAPER, if info.desc.len() > 34 { 1.0 } else { 2.0 });
        self.rect(838.0, 210.0, 418.0, 27.0, rgba(0xffffff20));
        self.txt("STAT", 845.0, 217.0, WHITE, 2.0);
        self.txt_right("NOW", 1102.0, 217.0, WHITE, 2.0);
        self.txt_right(if limit { "MAX" } else { "NEXT" }, 1244.0, 217.0, WHITE, 2.0);
        let left = properties(id, &now, level);
        for (i, (name, value)) in properties(id, &next, better.levels[id]).into_iter().enumerate() {
            let y = 246.0 + i as f64 * 25.0;
            let old = left.iter().find(|r| r.0 == name).map_or("-", |r| &r.1);
            self.txt(name, 845.0, y, DIM, 2.0);
            self.txt_right(old, 1102.0, y, WHITE, 2.0);
            self.txt_right(&value, 1244.0, y, if old == value { WHITE } else { JADE }, 2.0);
            self.rect(840.0, y + 19.0, 414.0, 1.0, rgba(0x73829370));
        }
        let mass = format!("MASS +{}% > +{}%", extra_mass(id, level), extra_mass(id, better.levels[id]));
        self.txt(&mass, 840.0, 351.0, accent, 2.0);
        if !system {
            let (q, p) = (spec(id, level.max(1), now.base), spec(id, better.levels[id], now.base));
            let cycle = if q.c <= 0.0 {
                "CONTINUOUS".into()
            } else if level > 0 && q.c != p.c {
                format!("RELOAD {}>{}S", q.c, p.c)
            } else {
                format!("RELOAD {}S", p.c)
            };
            let text = if id == A1 { "CLOAK -20% SPEED/ACCEL" } else { &cycle };
            self.txt_right(text, 1250.0, 353.0, DIM, if text.len() > 15 { 1.0 } else { 2.0 });
        }
        for (j, t) in info.levels.iter().enumerate() {
            let (y, active, done) = (380.0 + j as f64 * 30.0, j == level as usize, j < level as usize);
            if active {
                self.panel(838.0, y, 418.0, 28.0, accent, rgb(if self.faction[self.bay.dock] > 0 { 0x432511 } else { 0x14334b }));
            }
            self.txt(&(j + 1).to_string(), 846.0, y + 7.0, if done { JADE } else if active { accent } else { DIM }, 2.0);
            self.txt(t, 878.0, y + 7.0, if done { JADE } else if active { WHITE } else { DIM }, if t.len() > 31 { 1.0 } else { 2.0 });
        }
        let why = f.reason(self.bay.ship, id, true);
        let what = why.as_deref().unwrap_or(if level > 0 { "UPGRADE" } else { "INSTALL" });
        let text = format!("{what}   {} CR", b.price(id, level + 1));
        let size = if why.is_some() { 2.0 } else { 3.0 };
        self.button_if(why.is_none(), &text, [840.0, 541.0, 414.0, 50.0], PAPER, size, move |ui| ui.edit_item(id, true));
    }

    pub fn bay_view(&mut self) {
        let dock = self.bay.dock;
        let f = self.fleets[dock].clone();
        let (fac, sandbox) = (self.faction[dock], self.mode == Mode::Sandbox);
        let accent = faction_ink(fac);
        let (line, fill) = (accent.fade(0xa8), rgb(0x080e17));
        let b = f.ship(self.bay.ship).cloned();
        self.rect(0.0, 0.0, 1280.0, 720.0, rgb(0x020407));
        self.panel(4.0, 4.0, 1272.0, 58.0, line, fill);
        self.logo(fac, 24.0, 9.0, 0.71);
        for (j, name) in TABS.into_iter().enumerate() {
            let ink = if self.bay.tab == j { accent } else { PAPER };
            self.button(name, [379.0 + 211.0 * j as f64, 11.0, 201.0, 43.0], ink, 3.0, move |ui| ui.open_tab(j));
        }
        self.panel(1032.0, 10.0, 227.0, 45.0, line, DARK);
        let cash = if sandbox { "UNLIMITED".into() } else { format!("{} CR", f.cash) };
        self.txt_right(&cash, 1245.0, 23.0, WHITE, 3.0);
        self.panel(4.0, 70.0, 1272.0, 537.0, line, fill);
        self.rect(517.0, 71.0, 2.0, 534.0, line);
        self.rect(821.0, 71.0, 2.0, 534.0, line);
        self.item_list(&f, b.as_ref(), accent, line);
        if let Some(b) = &b {
            self.ship_sheet(&f, b, accent);
            self.inspect(&f, b, self.bay.pick, accent);
        } else {
            self.button("ADD HULL", [555.0, 300.0, 230.0, 55.0], accent, 2.0, |ui| ui.bay.modal = Some(Modal::Hull));
            let info = self.bay.pick.info();
            self.txt(info.name, 840.0, 99.0, accent, 3.0);
            self.txt(info.desc, 840.0, 162.0, WHITE, 2.0);
            self.txt("SELECT A SHIP OR BUY A HULL.", 840.0, 229.0, PAPER, 2.0);
        }
        self.dock_row(&f, b.as_ref(), accent, line, fill);
        if let Some(modal) = self.bay.modal {
            self.targets.clear();
            self.rect(0.0, 0.0, 1280.0, 720.0, rgba(0x010208de));
            match modal {
                Modal::Hull => self.hull_picker(&f, accent),
                Modal::Sell | Modal::Ready => self.confirm(&f, b.as_ref(), modal == Modal::Ready, accent, line, fill),
                _ => self.bay_overlay(&f, b.as_ref(), modal, accent),
            }
        }
    }
    fn item_list(&mut self, f: &Fleet, b: Option<&Ship>, accent: Ink, line: Ink) {
        let tab = self.bay.tab;
        self.txt(TABS[tab], 21.0, 87.0, WHITE, 3.0);
        let cost = match b {
            None => "SELECT HULL".into(),
            Some(_) if self.mode == Mode::Sandbox => "FREE".into(),
            Some(b) => format!("{} / {} CR", b.investment(), f.cap),
        };
        self.txt_right(&cost, 497.0, 90.0, PAPER, 2.0);
        self.rect(17.0, 117.0, 485.0, 1.0, line);
        for (j, &id) in list(tab).iter().enumerate() {
            let y = 122.0 + j as f64 * 32.0;
            let (level, paid) = b.map_or((0, 0), |b| (b.levels[id], b.paid[id]));
            let over = self.hot(13.0, y, 411.0, 31.0, move |ui| {
                ui.bay.pick = id;
                ui.bay.swap = None;
                ui.bay.until = 0.0;
            });
            let picked = self.bay.pick == id;
            if picked || over {
                self.panel(12.0, y, 496.0, 31.0, if over { WHITE } else { line }, if picked { accent.fade(0x32) } else { rgb(0x27303b) });
            } else {
                self.rect(19.0, y + 30.0, 480.0, 1.0, rgb(0x39404d));
            }
            self.badge(id, 52.0, y + 15.0, 1.0);
            self.txt(list_name(id), 96.0, y + 9.0, WHITE, 2.0);
            for k in 0..MAX_LEVEL {
                let ink = if k < paid { accent } else if k < level { JADE } else { DIM };
                self.panel(329.0 + f64::from(k) * 18.0, y + 9.0, 14.0, 14.0, ink, if k < level { ink } else { DARK });
            }
            let gift = b.is_some_and(|b| b.gift() == Some(id)) && level == 1;
            self.button_if(level > 0 && !gift, "-", [428.0, y + 3.0, 35.0, 24.0], PAPER, 2.0, move |ui| ui.edit_item(id, false));
            self.button_if(level < MAX_LEVEL, "+", [469.0, y + 3.0, 35.0, 24.0], PAPER, 2.0, move |ui| ui.edit_item(id, true));
        }
        if tab > 0 {
            self.txt("INSTALLED", 24.0, 420.0, accent, 2.0);
            self.txt("NEW THIS ROUND", 24.0, 451.0, JADE, 2.0);
            let help = ["SELECT A ROW TO INSPECT IT.", "USE + OR - TO CHANGE ITS LEVEL.", "BEGIN SKIRMISH LOCKS PURCHASES."];
            for (i, t) in help.into_iter().enumerate() {
                self.txt(t, 24.0, 509.0 + 29.0 * i as f64, DIM, 2.0);
            }
        }
    }
    fn ship_sheet(&mut self, f: &Fleet, b: &Ship, accent: Ink) {
        let (dock, sandbox) = (self.bay.dock, self.mode == Mode::Sandbox);
        let fac = self.faction[dock];
        let mut trial = b.clone();
        trial.levels[self.bay.pick] = (trial.levels[self.bay.pick] + 1).min(MAX_LEVEL);
        let (st, after) = (b.stats(), trial.stats());
        self.label(&format!("{}  {}", ["I", "III", "II"][b.id as usize], hull(b.id).name), 670.0, 87.0, WHITE, 3.0);
        self.hull_art(b.id, fac, 662.0, 159.0, 78.0);
        let name = b.name.clone();
        self.button("NAME", [717.0, 124.0, 92.0, 30.0], accent, 2.0, move |ui| {
            ui.bay.name = name;
            ui.bay.modal = Some(Modal::Name);
        });
        self.button("PLANS", [717.0, 163.0, 92.0, 30.0], PAPER, 2.0, Ui::open_plans);
        if !sandbox {
            self.button("INTEL", [530.0, 124.0, 83.0, 30.0], PAPER, 2.0, |ui| ui.bay.modal = Some(Modal::Intel));
            self.txt(&format!("{} K", b.kills), 539.0, 166.0, GOLD, 2.0);
            self.honors(b.kills, fac, 543.0, 193.0);
        }
        let title = if b.name.is_empty() { format!("SHIP {}", self.bay.ship + 1) } else { b.name.clone() };
        self.label(&title, 670.0, 205.0, PAPER, 2.0);
        let rows = [
            ("HP", st.hp, after.hp), ("SPEED", st.v, after.v), ("ACCEL", st.a, after.a), ("TURN", st.r, after.r), ("MASS", st.m, after.m),
            ("BATTERY", st.bat, after.bat), ("REGEN", st.regen, after.regen), ("SECTOR", st.shield, after.shield),
        ];
        for (j, (k, now, then)) in rows.into_iter().enumerate() {
            let (y, mass) = (226.0 + 19.0 * j as f64, k == "MASS");
            let show = |v| number(v, if mass { 2 } else { 1 });
            self.txt(k, 532.0, y, DIM, 2.0);
            if now == then {
                self.txt_right(&show(now), 805.0, y, WHITE, 2.0);
            } else {
                self.txt_right(&format!("{} > {}", show(now), show(then)), 805.0, y, if then < now || mass { ORANGE } else { JADE }, 2.0);
            }
        }
        if f.free {
            self.txt("EXTRA SLOTS / TAB FOR KEYS", 541.0, 390.0, ICE, 1.0);
            let pilot = Pilot::new(b, 0, 0);
            for (j, q) in pilot.gear().iter().enumerate() {
                let (x, y, id) = (531.0 + 139.0 * (j / 10) as f64, 407.0 + (j % 10) as f64 * 15.0, q.id);
                if self.hot(x, y - 2.0, 136.0, 14.0, move |ui| ui.slot_select(id)) || self.bay.swap == Some(id) {
                    self.rect(x, y - 2.0, 135.0, 14.0, accent.fade(0x32));
                }
                let text = format!("{} {} L{}", self.binding(0, q.key as usize), short_name(id), b.levels[id]);
                self.txt(&text, x, y, GOLD, 1.0);
            }
        } else {
            let mut y = 384.0;
            let kinds = [("WEAPONS", &b.w, hull(b.id).weapons, [3, 4, 5, 6]), ("ABILITIES", &b.a, hull(b.id).abilities, [7, 8, 10, ACTIONS])];
            for (title, items, most, keys) in kinds {
                self.txt(title, 534.0, y, accent, 2.0);
                self.txt_right(&format!("{}/{most}", items.len()), 804.0, y, accent, 2.0);
                y += 19.0;
                for (i, &id) in items.iter().enumerate() {
                    if self.hot(529.0, y - 3.0, 280.0, 20.0, move |ui| ui.slot_select(id)) || self.bay.swap == Some(id) {
                        self.rect(529.0, y - 3.0, 280.0, 20.0, accent.fade(0x32));
                    }
                    self.txt(cut(&self.binding(dock, keys[i.min(3)]), 5), 534.0, y, GOLD, 2.0);
                    self.txt(short_name(id), 607.0, y, WHITE, 2.0);
                    self.txt_right(&format!("L{}", b.levels[id]), 804.0, y, JADE, 2.0);
                    y += 18.0;
                }
                y += 3.0;
            }
        }
        self.button(&format!("SELL  +{} CR", b.refund()), [535.0, 566.0, 269.0, 28.0], PAPER, 2.0, |ui| ui.bay.modal = Some(Modal::Sell));
    }
    /// The slots of the fleet, and the buttons below them.
    fn dock_row(&mut self, f: &Fleet, b: Option<&Ship>, accent: Ink, line: Ink, fill: Ink) {
        let (dock, mode) = (self.bay.dock, self.mode);
        let slots = f.ships.len();
        self.panel(4.0, 617.0, 1272.0, 99.0, line, fill);
        let pitch = (772.0 / slots as f64).floor().min(150.0);
        let (w, narrow) = (pitch - 5.0, pitch < 105.0);
        for i in 0..slots {
            let (x, ship) = (15.0 + i as f64 * pitch, f.ship(i));
            let empty = ship.is_none();
            let over = self.hot(x, 627.0, w, 63.0, move |ui| {
                ui.select_ship(i);
                if empty {
                    ui.bay.modal = Some(Modal::Hull);
                }
            });
            let chosen = i == self.bay.ship;
            let edge = if over { WHITE } else if chosen { accent } else { line };
            self.panel(x, 627.0, w, 63.0, edge, rgb(if chosen { 0x23364b } else { 0x111a29 }));
            self.txt(&(i + 1).to_string(), x + 5.0, 635.0, PAPER, if narrow { 1.0 } else { 2.0 });
            if let Some(ship) = ship {
                let armed = !ship.w.is_empty();
                self.hull_art(ship.id, self.faction[dock], x + if narrow { 16.0 } else { 36.0 }, 665.0, if narrow { 27.0 } else { 41.0 });
                self.txt_right(&ship.investment().to_string(), x + w - 4.0, 637.0, WHITE, 2.0);
                let (text, ink) = if armed { ("CR", DIM) } else { ("ARM!", RED) };
                self.txt_right(text, x + w - 5.0, 663.0, ink, if narrow && !armed { 1.0 } else { 2.0 });
            } else {
                self.label("+", x + w / 2.0, 646.0, DIM, 3.0);
            }
        }
        if slots < 5 {
            let text = if mode == Mode::Sandbox { "ESC IN FLIGHT TO REFIT".into() } else { format!("{slots} FLEET SLOTS") };
            self.txt(&text, 185.0 + 154.0 * (slots as f64 - 1.0), 648.0, DIM, 2.0);
        }
        let changed = !self.bay.undo.is_empty();
        self.button_if(changed, "UNDO", [799.0, 631.0, 105.0, 53.0], PAPER, 2.0, Ui::undo_draft);
        self.button_if(changed, "RESET", [915.0, 631.0, 110.0, 53.0], PAPER, 2.0, Ui::reset_draft);
        let done = match mode {
            Mode::Sandbox => "FLY",
            Mode::Academy => "CHECK",
            _ => "READY",
        };
        self.button(done, [1042.0, 628.0, 217.0, 59.0], accent, 3.0, |ui| {
            let slot = ui.bay.ship;
            if ui.mode == Mode::Sandbox && ui.bay_fleet().ship(slot).is_some() {
                return ui.start_range();
            }
            match ui.bay_fleet().problem() {
                Some(problem) => ui.say(&problem),
                None if ui.mode == Mode::Academy => ui.pass_lesson(),
                None => ui.bay.modal = Some(Modal::Ready),
            }
        });
        let problem = f.problem();
        let who = match mode {
            Mode::Sandbox => "SANDBOX".into(),
            Mode::Academy => "TRAINING".into(),
            _ => format!("P{} / {} CR LEFT", dock + 1, f.cap - b.map_or(0, Ship::investment)),
        };
        self.txt(&who, 18.0, 695.0, accent, 2.0);
        let news = self.clock < self.bay.until;
        let text = if news { self.bay.notice.clone() } else { self.bay_hint(f, b, problem.as_deref()) };
        self.txt(&text, 267.0, 695.0, if news || problem.is_some() { GOLD } else { DIM }, 2.0);
        if self.hot(954.0, 686.0, 122.0, 32.0, Ui::pause) {
            self.rect(954.0, 686.0, 122.0, 30.0, EDGE);
        }
        self.txt("ESC MENU", 963.0, 695.0, ICE, 2.0);
    }
    fn bay_hint(&self, f: &Fleet, b: Option<&Ship>, problem: Option<&str>) -> String {
        let (slot, (mx, my)) = (self.bay.ship, self.mouse);
        if self.mode == Mode::Academy {
            return "BUY A HULL AND A WEAPON THEN PRESS CHECK".into();
        }
        if let Some(b) = b {
            let row = ((my - 122.0) / 32.0).floor();
            let id = if row >= 0.0 { list(self.bay.tab).get(row as usize).copied() } else { None };
            if let Some(id) = id.filter(|_| (428.0..=504.0).contains(&mx) && self.over_target()) {
                let (name, level) = (id.info().name, b.levels[id]);
                if mx < 464.0 && level > 0 {
                    let back = b.price(id, level) / if level == b.paid[id] { 2 } else { 1 };
                    return format!("REMOVE {name} LEVEL {level}   +{back} CR");
                } else if mx > 468.0 {
                    let buy = || format!("BUY {name} LEVEL {}   -{} CR", level + 1, b.price(id, level + 1));
                    return f.reason(slot, id, true).unwrap_or_else(buy);
                }
            }
            if problem.is_none() && f.cap - b.investment() < 100 {
                return "NO UPGRADE FITS. UNSPENT CREDITS STAY WITH THE FLEET.".into();
            }
        }
        if let Some(k) = self.bay.swap {
            return format!("CLICK ANOTHER {} TO SWAP KEYS", if k.is_weapon() { "WEAPON" } else { "ABILITY" });
        }
        if let Some(problem) = problem {
            return problem.into();
        }
        if b.is_some() && f.reason(slot, self.bay.pick, true).is_some_and(|r| r.starts_with("SHIP LIMIT")) {
            return "SELL LEVELS OR ADD A NEW HULL".into();
        }
        "ARROWS BROWSE / ENTER BUY / MINUS SELL".into()
    }

    fn confirm(&mut self, f: &Fleet, b: Option<&Ship>, ready: bool, accent: Ink, line: Ink, fill: Ink) {
        self.panel(211.0, 215.0, 858.0, 290.0, line, fill);
        let (title, text) = match b {
            _ if ready => ("FLEET READY?".into(), format!("{} CR WILL CARRY OVER. CHOOSE YOUR LEAD SHIP NEXT.", f.cash)),
            Some(b) => (format!("SELL {}?", hull(b.id).name), format!("RETURN {} CR FOR HULL AND EQUIPMENT.", b.refund())),
            None => return self.bay.modal = None,
        };
        self.label(&title, 640.0, 257.0, accent, 4.0);
        self.label(&text, 640.0, 327.0, WHITE, 2.0);
        self.label("COMMITTED PURCHASES RETURN 50%. NEW PURCHASES RETURN 100%.", 640.0, 359.0, DIM, 2.0);
        self.button("CANCEL", [310.0, 412.0, 277.0, 52.0], PAPER, 2.0, |ui| ui.bay.modal = None);
        self.button(if ready { "READY" } else { "SELL" }, [693.0, 412.0, 277.0, 52.0], accent, 3.0, move |ui| {
            ui.bay.modal = None;
            if ready {
                return ui.deploy_screen(ui.bay.dock, false);
            }
            ui.snapshot();
            let slot = ui.bay.ship;
            ui.bay_fleet().sell(slot);
            let first = ui.bay_fleet().first().unwrap_or(0);
            ui.select_ship(first);
        });
    }
    fn hull_picker(&mut self, f: &Fleet, c: Ink) {
        let sandbox = self.mode == Mode::Sandbox;
        self.panel(56.0, 92.0, 1168.0, 533.0, c, rgb(0x080d16));
        self.txt("SELECT HULL", 96.0, 122.0, c, 4.0);
        let perk = match f.fac {
            Some(i) => format!("{} I   {}", FACTIONS[i as usize % 4].free.info().name, FACTIONS[i as usize % 4].cost),
            None => "TRAINING".into(),
        };
        self.txt(&format!("{}  /  +{perk}", self.team_name(self.bay.dock)), 96.0, 166.0, c, 2.0);
        let cash = if sandbox { "UNLIMITED".into() } else { format!("{} CR", f.cash) };
        self.txt_right(&cash, 1180.0, 132.0, PAPER, 4.0);
        let poor = f.cash < HULL_PRICE;
        for (index, id) in HULL_ORDER.into_iter().enumerate() {
            let mut sample = Fleet { cash: HULL_PRICE, ..Fleet::new(2000, 1, false, f.fac) };
            sample.purchase(0, id);
            let st = sample.ship(0).map(Ship::stats).unwrap_or_default();
            let x = 92.0 + 371.0 * index as f64;
            self.panel(x, 199.0, 351.0, 325.0, EDGE, rgb(0x0e1723));
            self.label(hull(id).name, x + 175.0, 222.0, WHITE, 3.0);
            self.hull_art(id, self.faction[self.bay.dock], x + 175.0, 321.0, 116.0);
            self.label(&format!("SPEED {} / TURN {}", number(st.v, 1), number(st.r, 1)), x + 175.0, 394.0, PAPER, 2.0);
            self.label(&format!("{} GUNS / {} SECTORS", hull(id).weapons, st.sectors), x + 175.0, 421.0, DIM, 2.0);
            let text = if sandbox { "SELECT" } else { "BUY  250 CR" };
            self.button_if(!poor, text, [x + 30.0, 458.0, 291.0, 46.0], c, 3.0, move |ui| {
                ui.snapshot();
                let slot = ui.bay.ship;
                ui.bay_fleet().purchase(slot, id);
                ui.select_ship(slot);
                ui.open_tab(0);
            });
        }
        let hint = if poor { "NEED 250 CR. REMOVE EQUIPMENT OR UNDO." } else { "ADD A WEAPON TO EACH HULL BEFORE READY." };
        self.txt(hint, 97.0, 568.0, PAPER, 2.0);
        self.button("PLANS", [752.0, 551.0, 182.0, 46.0], PAPER, 2.0, Ui::open_plans);
        self.button("BACK", [962.0, 551.0, 219.0, 46.0], PAPER, 2.0, |ui| ui.bay.modal = None);
    }
    fn bay_overlay(&mut self, f: &Fleet, b: Option<&Ship>, modal: Modal, c: Ink) {
        self.panel(154.0, 67.0, 972.0, 576.0, c, rgb(0x091322));
        match modal {
            Modal::Review => return self.review(c),
            Modal::Name => {
                self.label("NAME THIS SHIP", 640.0, 167.0, c, 4.0);
                self.label("UP TO 14 CHARACTERS / CLEAR TO USE HULL TYPE", 640.0, 238.0, DIM, 2.0);
                let text = self.bay.name.clone();
                self.text_field(&text, 294.0, c);
                self.button("CLEAR", [305.0, 451.0, 250.0, 56.0], PAPER, 2.0, |ui| ui.bay.name.clear());
                self.button("SAVE", [711.0, 451.0, 250.0, 56.0], c, 3.0, Ui::save_name);
            }
            Modal::Intel => {
                self.label("OBSERVED ENEMY EQUIPMENT", 640.0, 110.0, c, 3.0);
                let reports: Vec<_> = self.intel[self.bay.dock].values().cloned().collect();
                if reports.is_empty() {
                    self.label("NO SIGHTINGS THIS MATCH", 640.0, 280.0, DIM, 2.0);
                }
                for (i, v) in reports.into_iter().enumerate() {
                    let y = 147.0 + i as f64 * 40.0;
                    self.hull_art(v.hull, self.faction[1 - self.bay.dock], 223.0, y + 10.0, 35.0);
                    self.txt(&v.name, 263.0, y + 6.0, WHITE, 2.0);
                    let names: Vec<_> = items(v.items).map(short_name).collect();
                    let (first, rest) = names.split_at(names.len().min(9));
                    let text = if names.is_empty() { "NO CONFIRMED EQUIPMENT".into() } else { first.join(" / ") };
                    self.txt(&text, 451.0, y + 3.0, DIM, 1.0);
                    self.txt(&rest.join(" / "), 451.0, y + 16.0, DIM, 1.0);
                }
            }
            Modal::Demo => {
                let pick = self.bay.pick;
                self.label(&format!("{} / LEVEL 1", pick.info().name), 640.0, 125.0, c, 3.0);
                self.show_demo(pick, [209.0, 183.0, 862.0, 267.0]);
                self.label(&tactic(pick).to_uppercase(), 640.0, 486.0, WHITE, 2.0);
            }
            _ => self.plan_list(f, b, c),
        }
        self.button("BACK", [909.0, 563.0, 167.0, 44.0], PAPER, 2.0, |ui| ui.bay.modal = None);
    }
    /// A wide box with text being typed.
    pub fn text_field(&mut self, text: &str, y: f64, line: Ink) {
        self.panel(344.0, y, 592.0, 84.0, line, DARK);
        let mark = if (self.clock * 6.0).sin() > 0.0 { "-" } else { "" };
        self.label(&format!("{text}{mark}"), 640.0, y + 27.0, WHITE, 4.0);
    }
    fn plan_list(&mut self, f: &Fleet, b: Option<&Ship>, c: Ink) {
        self.label(&format!("BLUEPRINTS / {} OF 2", self.bay.page + 1), 640.0, 108.0, c, 3.0);
        self.label("LOAD REFITS THIS SLOT. NORMAL COSTS AND RESALE RULES APPLY.", 640.0, 152.0, DIM, 2.0);
        for j in 0..5 {
            let (i, y) = (j + 5 * self.bay.page, 193.0 + j as f64 * 69.0);
            let plan = self.bay.plans[i].clone();
            self.txt(&(i + 1).to_string(), 188.0, y + 11.0, DIM, 2.0);
            if let Some(p) = &plan {
                self.hull_art(p.id.min(2), self.faction[self.bay.dock], 264.0, y + 17.0, 47.0);
                self.txt(&p.title(), 320.0, y + 10.0, WHITE, 2.0);
                let seen = preview(f, self.bay.ship, p);
                let cost = seen.fleet.as_ref().and_then(|f| f.ship(self.bay.ship)).map_or("-".into(), |b| b.investment().to_string());
                self.txt(&format!("{cost} CR"), 523.0, y + 10.0, c, 2.0);
            } else {
                self.txt("EMPTY", 320.0, y + 10.0, EDGE, 2.0);
            }
            let (full, new) = (plan.is_some(), b.map(Plan::of));
            let text = if full { "OVERWRITE" } else { "SAVE" };
            self.button_if(new.is_some(), text, [690.0, y, 154.0, 39.0], PAPER, 2.0, move |ui| {
                ui.bay.plans[i] = new;
                let saved = ui.bay.save_plans();
                ui.say(if saved { "SAVED ON DEVICE" } else { "SAVED FOR THIS SESSION ONLY" });
            });
            self.button_if(full, "LOAD", [863.0, y, 104.0, 39.0], c, 2.0, move |ui| {
                if let Some(p) = plan {
                    ui.bay.candidate = preview(&ui.fleets[ui.bay.dock], ui.bay.ship, &p);
                    ui.bay.modal = Some(Modal::Review);
                }
            });
            self.button_if(full, "DELETE", [979.0, y, 119.0, 39.0], PAPER, 2.0, move |ui| {
                ui.bay.plans[i] = None;
                ui.bay.save_plans();
            });
        }
        self.button("PAGE", [212.0, 563.0, 137.0, 44.0], PAPER, 2.0, |ui| ui.bay.page = 1 - ui.bay.page);
        if self.clock < self.bay.until {
            let text = self.bay.notice.clone();
            self.label(&text, 629.0, 581.0, GOLD, 2.0);
        }
    }
    fn review(&mut self, c: Ink) {
        let Preview { fleet, error, notes } = self.bay.candidate.clone();
        self.label("REVIEW BLUEPRINT", 640.0, 106.0, c, 3.0);
        if let Some((f, b)) = fleet.as_ref().and_then(|f| Some((f, f.ship(self.bay.ship)?))) {
            let text = format!("{}  /  {} CR  /  {} CR LEFT", b.title(), b.investment(), f.cash);
            self.label(&text, 640.0, 169.0, WHITE, 2.0);
            let h = hull(b.id);
            let slots = format!("WEAPONS {} / {}     ABILITIES {} / {}", b.w.len(), h.weapons, b.a.len(), h.abilities);
            self.label(&slots, 640.0, 213.0, PAPER, 2.0);
            for (i, t) in notes.iter().take(8).enumerate() {
                self.label(t, 640.0, 260.0 + i as f64 * 23.0, GOLD, 2.0);
            }
        }
        let fine = error.is_empty();
        let text = if fine { "READY TO APPLY / ORIGINAL PLAN UNCHANGED" } else { &error };
        self.label(text, 640.0, 473.0, if fine { JADE } else { RED }, 2.0);
        self.button_if(fine, "APPLY", [210.0, 559.0, 222.0, 47.0], c, 2.0, Ui::apply_plan);
        self.button("BACK", [901.0, 559.0, 174.0, 47.0], PAPER, 2.0, |ui| ui.bay.modal = Some(Modal::Plans));
    }
}

/// What a key adds to a name.
pub fn name_letter(code: &str) -> Option<char> {
    match code {
        "Space" => Some(' '),
        "Minus" => Some('-'),
        _ => character(code),
    }
}
