//! Equipment, hulls and factions.
use crate::math::{cos, sin, PI};
use serde::{Deserialize, Serialize};
use std::sync::OnceLock;
use Item::*;

/// The names are the ones of saved blueprints. W is a weapon, A an ability and S a ship system.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[repr(u8)]
pub enum Item {
    W14, W6, W3, W13, W2, W10, W1, W12, W11, W4, W9, W7, W8, W15,
    A16, A11, A7, A3, A8, A1,
    S1, S2, S3, S4, S5, S6, S7,
}
pub const ITEMS: usize = 27;
pub const ALL: [Item; ITEMS] =
    [W14, W6, W3, W13, W2, W10, W1, W12, W11, W4, W9, W7, W8, W15, A16, A11, A7, A3, A8, A1, S1, S2, S3, S4, S5, S6, S7];

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Kind {
    Weapon,
    Ability,
    System,
}
pub const TABS: [&str; 3] = ["WEAPONS", "ABILITIES", "SYSTEMS"];
pub const MAX_LEVEL: u8 = 4;

pub struct Info {
    pub id: &'static str,
    pub name: &'static str,
    pub desc: &'static str,
    pub levels: [&'static str; 4],
}
const fn info(id: &'static str, name: &'static str, desc: &'static str, levels: [&'static str; 4]) -> Info {
    Info { id, name, desc, levels }
}
static INFO: [Info; ITEMS] = [
    info("w14", "TWIN GUNS", "Twin streams of rapid fire.", ["Twin rounds / 2.75 damage each", "Faster rounds", "5 energy per pair", "Rapid cycling"]),
    info("w6", "ROTATING AUTOCANNON", "Hold to track and fire live rounds.", ["Automatic tracking", "Faster tracking", "465 range", "Faster cycling"]),
    info("w3", "TARGETING LASER", "Hold to track in any direction.", ["Automatic lock", "210 range", "252 range", "33 damage per second"]),
    info("w13", "BEAM LASER", "Hold a narrow beam on target.", ["Forward beam", "540 range", "54 damage per second", "Up to +60% on sustained contact"]),
    info("w2", "FUSION CANNON", "A heavy bolt. Lead your target.", ["Heavy bolt", "Velocity +30%", "440 range", "Damage +25% and size +20%"]),
    info("w10", "CHARGE CANNON", "Hold to charge. Release to fire.", ["Release to fire", "Full charge in 1.4 seconds", "Faster shot / 63 max damage", "80 max damage / tougher bolt"]),
    info("w1", "MISSILE LAUNCHER", "Launch a forward missile.", ["Direct fire", "600 range", "Light guidance / 800 range", "Fast seeker / 1040 range"]),
    info("w12", "REAR TORPEDO", "Fires aft at a pursuing ship.", ["Light guidance", "430 range", "510 range / tighter tracking", "14 damage / faster reload"]),
    info("w11", "HOMING PLASMA", "Half damage in final 5 seconds.", ["Slow seeker", "Better steering", "8 s lifetime / more speed", "38 damage / tougher seeker"]),
    info("w4", "FRAG CANNON", "Tap to fire. Tap again to burst.", ["Eight radial shards", "220 shard range", "12 faster shards / 280 range", "Four shards split again"]),
    info("w9", "PROXIMITY MINES", "Drop mines behind your ship.", ["Seven mines", "Wider blast / 32 damage", "Ten mines", "Pursuit / 250 unit leash"]),
    info("w7", "SCATTER BATTERY", "A short cone of ballistic fire.", ["Six pellets", "420 range", "Nine pellets", "Twelve pellets / faster reload"]),
    info("w8", "FLAMETHROWER", "Hold to burn a short arc ahead.", ["Continuous flame", "154 range", "Wider cone / 73 damage per sec", "Burn for two extra seconds"]),
    info("w15", "BATTERING RAM", "Close fast for a harder impact.", ["Extend and recoil", "108 reach", "34 damage / 75% guard for 0.5 s", "Pierce sectors / harder impacts"]),
    info("a16", "POINT DEFENSE", "Zap shells, rocks and ships.", ["Manual pulse", "162 radius", "12 energy", "Double zap on heavy threats"]),
    info("a11", "ENERGY SHIELD", "Hold to block. Half planet damage.", ["Up to 2 s on stock battery", "Up to 2.5 s on stock battery", "Up to 3.5 s on stock battery", "Reflect light rounds"]),
    info("a7", "ENERGY RING", "A wave clears shots and hits hulls.", ["One pulse", "255 radius", "23 damage", "Second wave"]),
    info("a3", "TRACTOR BEAM", "Hold to pull. Mass resists you.", ["1500 reach", "315 pull", "1750 reach", "410 pull / reduced drain"]),
    info("a8", "CONTROL DISRUPTOR", "Shoot to spin the enemy ship.", ["Forced turn for four seconds", "Faster projectile", "850 range", "12 energy / faster shot"]),
    info("a1", "CLOAKING", "Toggle. Firing breaks cover.", ["Partial cloak for 5 s", "Partial cloak for 9 s", "Partial while powered", "Complete while powered"]),
    info("s1", "MAXIMUM SPEED", "Raise your powered speed limit.", ["Speed +10%", "Speed +20%", "Speed +30%", "Speed +40%"]),
    info("s2", "ACCELERATION", "Reach cruising speed sooner.", ["Acceleration +15%", "Acceleration +30%", "Acceleration +45%", "Acceleration +60%"]),
    info("s3", "TURNING", "Raise your sustained turn rate.", ["Turning +10%", "Turning +20%", "Turning +30%", "Turning +40%"]),
    info("s4", "HULL ARMOR", "Adds 5% mass per level.", ["+20 HP", "+40 HP", "+60 HP", "+80 HP"]),
    info("s5", "BATTERY", "More energy for longer bursts.", ["+20 energy", "+40 energy", "+60 energy", "+80 energy"]),
    info("s6", "GENERATOR", "Restore energy faster.", ["13 per second", "16 per second", "18 per second", "20 per second"]),
    info("s7", "SECTOR SHIELDS", "Halve weapon hits. Block rocks.", ["3 hits per sector", "4 hits per sector", "5 hits per sector", "6 hits per sector"]),
];

impl Item {
    pub fn info(self) -> &'static Info {
        &INFO[self as usize]
    }
    pub fn id(self) -> &'static str {
        self.info().id
    }
    pub fn kind(self) -> Kind {
        match self as u8 {
            0..=13 => Kind::Weapon,
            14..=19 => Kind::Ability,
            _ => Kind::System,
        }
    }
    pub fn is_weapon(self) -> bool {
        self.kind() == Kind::Weapon
    }
    pub fn bit(self) -> u32 {
        1 << self as u32
    }
    pub fn parse(id: &str) -> Option<Item> {
        ALL.into_iter().find(|i| i.id() == id)
    }
    pub fn from_index(i: u8) -> Option<Item> {
        ALL.get(i as usize).copied()
    }
}
/// The items of a tab, in display order.
pub fn list(tab: usize) -> &'static [Item] {
    match tab {
        0 => &ALL[..14],
        1 => &ALL[14..20],
        _ => &ALL[20..],
    }
}

pub struct Faction {
    pub name: &'static str,
    pub color: &'static str,
    pub free: Item,
    pub cost: &'static str,
}
pub static FACTIONS: [Faction; 4] = [
    Faction { name: "ASTRIFER", color: "#a6dcff", free: S7, cost: "-5% WEAPON DAMAGE" },
    Faction { name: "ORTUS", color: "#ff9461", free: S4, cost: "+10% ABILITY COST" },
    Faction { name: "YAHIIRI", color: "#b5ed62", free: S2, cost: "-5% HULL HP" },
    Faction { name: "SHURZIX", color: "#dcacff", free: S5, cost: "-5% MAX SPEED" },
];

/// What one item does at one level.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Spec {
    pub id: Item,
    pub l: u8,
    /// Energy per use, and per second while held.
    pub e: f64,
    pub drain: f64,
    pub d: f64,
    pub r: f64,
    pub v: f64,
    /// Seconds between uses.
    pub c: f64,
    pub h: f64,
    pub g: f64,
    pub n: usize,
    pub z: f64,
    pub life: f64,
    pub duration: f64,
    pub force: f64,
    /// How much of the ship's own speed a shot keeps.
    pub inherit: f64,
    /// Which of the pilot's keys uses it.
    pub key: u8,
}

pub fn spec(id: Item, l: u8, base: f64) -> Spec {
    let at = |a: [f64; 4]| a[l.clamp(1, 4) as usize - 1];
    let mut q = Spec {
        id, l, e: 0.0, drain: 0.0, d: 0.0, r: 0.0, v: 0.0, c: 0.0, h: 1.0, g: 0.0, n: 1, z: 3.0, life: 0.0, duration: 0.0, force: 0.0, key: 0,
        inherit: match id {
            W1 => 0.1,
            W2 => 0.4,
            W6 | W7 | W14 => 0.75,
            W9 | W11 | W12 => 0.0,
            _ => 0.45,
        },
    };
    macro_rules! set { ($($k:ident = $v:expr),*) => {{ $(q.$k = $v;)* }} }
    match id {
        W1 => set!(e = 25.0, d = 18.0, r = at([400.0, 600.0, 800.0, 1040.0]), v = if l == 4 { 430.0 } else { 335.0 }, c = 0.45, h = 2.0, g = at([0.0, 0.0, 0.85, 2.6]), z = 5.0),
        W2 => set!(e = 32.0, d = if l == 4 { 37.5 } else { 30.0 }, r = if l >= 3 { 440.0 } else { 360.0 }, v = if l >= 2 { 533.0 } else { 410.0 }, c = 0.53, h = 3.0, z = if l == 4 { 7.2 } else { 6.0 }),
        W3 => set!(drain = 30.0, d = if l == 4 { 33.0 } else { 22.0 }, r = at([180.0, 210.0, 252.0, 252.0])),
        W4 => set!(e = 20.0, d = 12.0, r = 555.0, v = 340.0, c = 0.52, h = 2.0, z = 5.0, n = if l >= 3 { 12 } else { 8 }),
        W6 => set!(e = 8.0, d = 7.0, r = if l >= 3 { 465.0 } else { 330.0 }, v = 500.0, c = if l == 4 { 0.19 } else { 0.26 }, force = if l >= 2 { 3.7 } else { 2.35 }),
        W7 => set!(e = 17.0, d = 4.0, r = if l >= 2 { 420.0 } else { 286.0 }, v = 535.0, c = if l == 4 { 0.4 } else { 0.5 }, n = at([6.0, 6.0, 9.0, 12.0]) as usize, z = 2.0),
        W8 => set!(drain = 40.0, d = if l >= 3 { 73.0 } else { 54.0 }, r = if l >= 2 { 154.0 } else { 110.0 }),
        W9 => set!(e = 20.0, d = if l >= 2 { 32.0 } else { 24.0 }, r = if l >= 2 { 88.0 } else { 55.0 }, c = 0.75, z = 7.0, h = if l >= 3 { 3.0 } else { 2.0 }, n = if l >= 3 { 10 } else { 7 }),
        W10 => set!(e = 30.0, d = at([48.0, 48.0, 63.0, 80.0]), r = 520.0, v = if l >= 3 { 495.0 } else { 385.0 }, c = 0.42, h = if l == 4 { 5.0 } else { 4.0 }, duration = if l >= 2 { 1.4 } else { 2.0 }),
        W11 => {
            set!(e = 36.0, d = if l == 4 { 38.0 } else { 27.0 }, life = if l >= 3 { 8.0 } else { 6.0 }, v = if l >= 3 { 190.0 } else { 150.0 }, c = 1.0, h = if l == 4 { 6.0 } else { 5.0 }, g = at([1.4, 1.7, 1.7, 2.3]), z = 9.0);
            q.r = q.life * q.v;
        }
        W12 => set!(e = 12.0, d = if l == 4 { 14.0 } else { 9.0 }, r = at([350.0, 430.0, 510.0, 510.0]), v = 370.0, c = if l == 4 { 0.32 } else { 0.42 }, h = 2.0, g = if l >= 3 { 1.95 } else { 1.0 }, z = 4.0),
        W13 => set!(drain = 40.0, d = if l >= 3 { 54.0 } else { 38.0 }, r = if l >= 2 { 540.0 } else { 400.0 }),
        W14 => set!(e = if l >= 3 { 5.0 } else { 6.0 }, d = 2.75, v = if l >= 2 { 700.0 } else { 570.0 }, r = 540.0, c = if l == 4 { 0.078 } else { 0.108 }, z = 2.0, n = 2),
        W15 => set!(e = 20.0, d = if l >= 3 { 34.0 } else { 24.0 }, r = if l >= 2 { 108.0 } else { 72.0 }, c = 1.32),
        A16 => set!(e = if l >= 3 { 12.0 } else { 14.0 }, d = 4.0, r = if l >= 2 { 162.0 } else { 120.0 }, c = 0.17),
        A1 => set!(e = 12.0, drain = 6.0, c = 0.45, duration = at([5.0, 9.0, f64::INFINITY, f64::INFINITY])),
        A3 => set!(r = if l >= 3 { 1750.0 } else { 1500.0 }, force = at([210.0, 315.0, 315.0, 410.0]), drain = if l == 4 { 16.0 } else { 20.0 }),
        A7 => set!(e = 33.0, d = if l >= 3 { 23.0 } else { 16.0 }, v = 200.0, c = 1.8, r = if l >= 2 { 255.0 } else { 175.0 }, n = if l == 4 { 2 } else { 1 }),
        A8 => set!(e = if l == 4 { 12.0 } else { 15.0 }, r = if l >= 3 { 850.0 } else { 650.0 }, v = at([370.0, 510.0, 510.0, 600.0]), duration = 4.0, c = 2.2, z = 5.0),
        A11 => set!(e = base * if l == 1 { 0.2 } else { 0.1 }, drain = base * at([0.4, 0.36, 0.9 / 3.5, 0.9 / 3.5]), c = 0.75),
        _ => {}
    }
    q
}

#[derive(Debug)]
pub struct Hull {
    pub name: &'static str,
    pub v: f64,
    pub a: f64,
    pub r: f64,
    pub m: f64,
    pub w: f64,
    pub h: f64,
    pub sectors: usize,
    /// HP and battery without equipment.
    pub hp: f64,
    pub battery: f64,
    pub weapons: usize,
    pub abilities: usize,
    pub poly: Vec<(f64, f64)>,
}
pub const INTERCEPTOR: u8 = 0;
pub const STATION: u8 = 1;
pub const SHUTTLE: u8 = 2;
/// Hull numbers are kept from older versions, so the order on screen is a separate list.
pub const HULL_ORDER: [u8; 3] = [INTERCEPTOR, SHUTTLE, STATION];

pub fn hull(id: u8) -> &'static Hull {
    static HULLS: OnceLock<[Hull; 3]> = OnceLock::new();
    &HULLS.get_or_init(|| {
        [
            Hull {
                name: "INTERCEPTOR", v: 90.0, a: 100.0, r: 40.0, m: 1.0, w: 22.0, h: 58.0, sectors: 2, hp: 80.0, battery: 80.0, weapons: 2, abilities: 2,
                poly: vec![(0., -29.), (9., -10.), (9., 15.), (11., 25.), (5., 29.), (-5., 29.), (-11., 25.), (-9., 15.), (-9., -10.)],
            },
            Hull {
                name: "STATION", v: 25.0, a: 30.0, r: 100.0, m: 2.2, w: 50.0, h: 50.0, sectors: 4, hp: 160.0, battery: 120.0, weapons: 4, abilities: 3,
                poly: (0..16).map(|i| (25.0 * cos(i as f64 * PI / 8.0), 25.0 * sin(i as f64 * PI / 8.0))).collect(),
            },
            Hull {
                name: "SHUTTLE", v: 70.0, a: 75.0, r: 70.0, m: 1.5, w: 64.0, h: 38.0, sectors: 3, hp: 120.0, battery: 100.0, weapons: 3, abilities: 2,
                poly: vec![(0., -19.), (7., -10.), (32., 10.), (32., 14.), (8., 18.), (-8., 18.), (-32., 14.), (-32., 10.), (-7., -10.)],
            },
        ]
    })[id as usize % 3]
}
