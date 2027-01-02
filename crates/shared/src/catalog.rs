//! Equipment, hulls and factions.
use crate::math::{cos, sin, PI};
use serde::{Deserialize, Serialize};
use std::sync::OnceLock;
use Item::*;

/// The names are the ones of saved blueprints. W is a weapon, A an ability and S a ship system.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[repr(u8)]
pub enum Item {
    W14, W6, W3, W13, W2, W10, W17, W1, W12, W11, W4, W9, W7, W8, W15,
    A16, A11, A7, A3, A8, A1, A12, A13, A14,
    S1, S2, S3, S4, S5, S6, S7,
}
pub const ITEMS: usize = 31;
pub const ALL: [Item; ITEMS] = [
    W14, W6, W3, W13, W2, W10, W17, W1, W12, W11, W4, W9, W7, W8, W15,
    A16, A11, A7, A3, A8, A1, A12, A13, A14,
    S1, S2, S3, S4, S5, S6, S7,
];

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
    info("w14", "TWIN GUNS", "Twin streams of rapid fire.", ["Two rounds / 2.75 each", "Speed rises to 700", "600 range / 5 energy per pair", "0.078 s between pairs"]),
    info("w6", "ROTATING AUTOCANNON", "Hold to track and fire live rounds.", ["Tracking / 330 range", "Turn speed 3.7 rad/s", "465 range", "0.19 s between shots"]),
    info("w3", "TARGETING LASER", "Tracks beyond range. Uses energy.", ["Automatic lock", "210 range", "252 range", "33 damage per second"]),
    info("w13", "BEAM LASER", "Hold a narrow beam on target.", ["Forward beam", "378 range", "54 damage per second", "Up to +60% on sustained contact"]),
    info("w2", "FUSION BLASTER", "Pierces light fire. Lead the target.", ["33 damage / 620 range", "Range rises to 760", "Velocity rises to 800", "42 damage / 20% wider"]),
    info("w10", "CHARGE CANNON", "Hold to charge. Release to fire.", ["7 s / 60 full / size 24", "6 s / 650 range / 495 speed / size 30", "5 s / 95 full damage", "115 full / tougher / size 36"]),
    info("w17", "HEAVY HOWITZER", "Long-range shell. Kicks you back.", ["32 damage / 5 second reload", "1150 range", "42 damage / 1150 speed / 44 energy", "52 damage / 1400 range / 1350 speed"]),
    info("w1", "MISSILE LAUNCHER", "Launch a forward missile.", ["Direct fire", "600 range", "Light guidance / 800 range", "Fast seeker / 1040 range"]),
    info("w12", "REAR TORPEDO", "Fires aft at a pursuing ship.", ["Light guidance", "430 range", "510 range / tighter tracking", "14 damage / 0.32 s reload"]),
    info("w11", "HOMING PLASMA", "Half damage in final 5 seconds.", ["Slow seeker", "Better steering", "8 s lifetime / more speed", "38 damage / tougher seeker"]),
    info("w4", "FRAG CANNON", "Tap to fire. Tap again to burst.", ["Eight radial shards", "220 shard range", "12 faster shards / 280 range", "Four shards split again"]),
    info("w9", "PROXIMITY MINES", "At cap, new mines pop the oldest.", ["Seven mines", "Wider blast / 32 damage", "Ten mines", "Pursuit / 250 unit leash"]),
    info("w7", "SCATTER BATTERY", "Fires a cone of heavy pellets.", ["Six pellets", "420 range", "Nine pellets", "Twelve pellets / faster reload"]),
    info("w8", "FLAMETHROWER", "Hold to burn a short arc ahead.", ["Continuous flame", "154 range", "Wider cone / 73 damage per sec", "Burn for two extra seconds"]),
    info("w15", "BATTERING RAM", "Drive into the target for damage.", ["2 damage at rest / recoil", "108 reach", "3 at rest / 75% guard for 0.5 s", "Pierce sectors / harder impacts"]),
    info("a16", "POINT DEFENSE", "Tap once per defensive pulse.", ["4 targets per pulse", "6 targets / 162 radius", "8 targets / 12 energy", "10 targets / double vs heavy shots"]),
    info("a11", "ENERGY SHIELD", "Hold to block. Half planet damage.", ["Block weapons while powered", "Cheaper start and lower drain", "Reduced sustained drain", "Reflect light rounds"]),
    info("a7", "REPULSOR DISCHARGE", "Breaks rocks and fading plasma.", ["8 damage / stops Disruptor", "255 radius", "12 damage per wave", "Second wave after 0.32 s"]),
    info("a3", "TRACTOR BEAM", "Hold to pull. Mass resists you.", ["1500 reach", "315 pull", "1750 reach", "410 pull / reduced drain"]),
    info("a8", "CONTROL DISRUPTOR", "Pierces shields. Repulsor stops it.", ["6 s spin / abilities disabled", "Faster projectile", "850 range", "12 energy / faster shot"]),
    info("a1", "CLOAKING", "Toggle. Needs power. Firing reveals.", ["Faint flicker / 5 s limit", "Faint flicker / 9 s limit", "No time limit / still flickers", "No flicker / no time limit"]),
    info("a12", "SELF-DESTRUCT", "Three taps sacrifice this ship.", ["75 damage / 175 radius", "200 radius", "225 radius", "255 radius"]),
    info("a13", "OMNI THRUSTERS", "Hold to strafe. Drift is preserved.", ["Move in four directions / 5 per s", "Drain falls to 3 per second", "35% more thrust", "Twice the original thrust"]),
    info("a14", "BATTERY SUPERCHARGE", "Full battery required. Drains all.", ["7 s lock / +25% regen for 60 s", "6 s lock / +25% regen for 60 s", "6 s lock / +35% regen for 75 s", "5 s lock / +40% regen for 90 s"]),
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
            0..=14 => Kind::Weapon,
            15..=23 => Kind::Ability,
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
        0 => &ALL[..15],
        1 => &ALL[15..24],
        _ => &ALL[24..],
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
    Faction { name: "ORTUS", color: "#ff9461", free: S4, cost: "-5% TURN RATE" },
    Faction { name: "YAHIIRI", color: "#b5ed62", free: S2, cost: "-5% HULL HP" },
    Faction { name: "SHURZIX", color: "#cb6cff", free: S5, cost: "-5% MAX SPEED" },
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
    /// Seconds without energy, and percent of faster recharge afterwards.
    pub lock: f64,
    pub bonus: f64,
    /// How much of the ship's own speed a shot keeps.
    pub inherit: f64,
    /// Which of the pilot's keys uses it.
    pub key: u8,
}

pub fn spec(id: Item, l: u8, base: f64) -> Spec {
    let at = |a: [f64; 4]| a[l.clamp(1, 4) as usize - 1];
    let mut q = Spec {
        id, l, e: 0.0, drain: 0.0, d: 0.0, r: 0.0, v: 0.0, c: 0.0, h: 1.0, g: 0.0, n: 1, z: 3.0, life: 0.0, duration: 0.0, force: 0.0, lock: 0.0, bonus: 0.0, key: 0,
        inherit: match id {
            W17 => 0.08,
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
        W2 => set!(e = 32.0, d = if l == 4 { 42.0 } else { 33.0 }, r = if l >= 2 { 760.0 } else { 620.0 }, v = if l >= 3 { 800.0 } else { 615.0 }, c = 0.53, h = 3.0, z = if l == 4 { 7.2 } else { 6.0 }),
        W3 => set!(drain = 30.0, d = if l == 4 { 33.0 } else { 22.0 }, r = at([180.0, 210.0, 252.0, 252.0])),
        W4 => set!(e = 20.0, d = 12.0, r = 555.0, v = 340.0, c = 0.52, h = 2.0, z = 5.0, n = if l >= 3 { 12 } else { 8 }),
        W6 => set!(e = 8.0, d = 7.0, r = if l >= 3 { 465.0 } else { 330.0 }, v = 500.0, c = if l == 4 { 0.19 } else { 0.26 }, force = if l >= 2 { 3.7 } else { 2.35 }),
        W7 => set!(e = 17.0, d = 4.5, r = if l >= 2 { 420.0 } else { 286.0 }, v = 535.0, c = if l == 4 { 0.4 } else { 0.5 }, n = at([6.0, 6.0, 9.0, 12.0]) as usize, z = 2.4),
        W8 => set!(drain = 40.0, d = if l >= 3 { 73.0 } else { 54.0 }, r = if l >= 2 { 154.0 } else { 110.0 }),
        W9 => set!(e = 20.0, d = if l >= 2 { 32.0 } else { 24.0 }, r = if l >= 2 { 88.0 } else { 55.0 }, c = 0.75, z = 7.0, h = if l >= 3 { 3.0 } else { 2.0 }, n = if l >= 3 { 10 } else { 7 }),
        W10 => set!(e = 30.0, d = at([60.0, 60.0, 95.0, 115.0]), r = if l >= 2 { 650.0 } else { 520.0 }, v = if l >= 2 { 495.0 } else { 385.0 }, c = 0.42, h = if l == 4 { 5.0 } else { 4.0 }, duration = at([7.0, 6.0, 5.0, 5.0]), z = at([12.0, 15.0, 15.0, 18.0])),
        W17 => set!(e = if l >= 3 { 44.0 } else { 48.0 }, d = at([32.0, 32.0, 42.0, 52.0]), r = at([900.0, 1150.0, 1150.0, 1400.0]), v = at([950.0, 950.0, 1150.0, 1350.0]), c = 5.0, z = 5.0, h = 8.0),
        W11 => {
            set!(e = 36.0, d = if l == 4 { 38.0 } else { 27.0 }, life = if l >= 3 { 8.0 } else { 6.0 }, v = if l >= 3 { 190.0 } else { 150.0 }, c = 1.0, h = if l == 4 { 6.0 } else { 5.0 }, g = at([1.4, 1.7, 1.7, 2.3]), z = 9.0);
            q.r = q.life * q.v;
        }
        W12 => set!(e = 12.0, d = if l == 4 { 14.0 } else { 9.0 }, r = at([350.0, 430.0, 510.0, 510.0]), v = 370.0, c = if l == 4 { 0.32 } else { 0.42 }, h = 2.0, g = if l >= 3 { 1.95 } else { 1.0 }, z = 4.0),
        W13 => set!(drain = 40.0, d = if l >= 3 { 54.0 } else { 38.0 }, r = if l >= 2 { 378.0 } else { 280.0 }),
        W14 => set!(e = if l >= 3 { 5.0 } else { 6.0 }, d = 2.75, v = if l >= 2 { 700.0 } else { 570.0 }, r = if l >= 3 { 600.0 } else { 540.0 }, c = if l == 4 { 0.078 } else { 0.108 }, z = 2.0, n = 2),
        W15 => set!(e = 20.0, d = if l >= 3 { 34.0 } else { 24.0 }, r = if l >= 2 { 108.0 } else { 72.0 }, c = 1.32),
        A16 => set!(n = 2 + usize::from(l) * 2, e = if l >= 3 { 12.0 } else { 14.0 }, d = 4.0, r = if l >= 2 { 162.0 } else { 120.0 }, c = 0.17),
        A1 => set!(e = 12.0, drain = 6.0, c = 0.45, duration = at([5.0, 9.0, f64::INFINITY, f64::INFINITY])),
        A3 => set!(r = if l >= 3 { 1750.0 } else { 1500.0 }, force = at([210.0, 315.0, 315.0, 410.0]), drain = if l == 4 { 16.0 } else { 20.0 }),
        A7 => set!(e = 33.0, d = if l >= 3 { 12.0 } else { 8.0 }, v = 200.0, c = 1.8, r = if l >= 2 { 255.0 } else { 175.0 }, n = if l == 4 { 2 } else { 1 }),
        A8 => set!(e = if l == 4 { 12.0 } else { 15.0 }, r = if l >= 3 { 850.0 } else { 650.0 }, v = at([370.0, 510.0, 510.0, 600.0]), duration = 6.0, c = 2.2, z = 5.0),
        A11 => {
            // A bigger battery makes the shield only half as much dearer.
            let base = 80.0 + (base - 80.0) * 0.5;
            set!(e = base * if l == 1 { 0.2 } else { 0.1 }, drain = base * at([0.4, 0.36, 0.9 / 3.5, 0.9 / 3.5]), c = 0.75)
        }
        A12 => set!(d = 75.0, r = at([175.0, 200.0, 225.0, 255.0])),
        A13 => set!(drain = if l == 1 { 5.0 } else { 3.0 }, force = at([1.0, 1.0, 1.35, 2.0])),
        A14 => set!(lock = at([7.0, 6.0, 6.0, 5.0]), duration = at([60.0, 60.0, 75.0, 90.0]), bonus = at([25.0, 25.0, 35.0, 40.0])),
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
                name: "INTERCEPTOR", v: 90.0, a: 100.0, r: 34.0, m: 1.0, w: 22.0, h: 58.0, sectors: 2, hp: 80.0, battery: 80.0, weapons: 2, abilities: 2,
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
