//! The fight itself, in fixed steps of 1/120 second. World coordinates, times in seconds.
use crate::catalog::{hull, spec, Item, Item::*, Spec, ITEMS};
use crate::cpu::Brain;
use crate::fleet::{Fleet, Ship, Stats};
use crate::math::*;
use serde::{Deserialize, Serialize};

pub const ROCKS: u32 = 8;
const ROCK_CLEARANCE: f64 = 230.0;
/// Steps that a fight goes on after a ship is lost.
pub const AFTERMATH: u32 = 360;
pub const PLANET: u8 = 6;
pub const MOON: u8 = 7;
pub const PLANET_GRAVITY: f64 = 1_210_000.0;
pub const MOON_GRAVITY: f64 = 105_000.0;
pub const MOON_RADIUS: f64 = 22.0;
const MOON_ORBIT: f64 = 188.0;

/// Keys as bits.
pub type Keys = u32;
pub const THRUST: u8 = 0;
pub const LEFT: u8 = 1;
pub const RIGHT: u8 = 2;
pub const JUMP: u8 = 9;
pub const REVERSE: u8 = 11;
pub fn down(keys: Keys, k: u8) -> bool {
    keys >> k & 1 != 0
}

/// Only rebuilt from the ship's design, so never saved.
#[derive(Clone, Debug, Default)]
pub struct Fit {
    pub cfg: Stats,
    pub gear: Vec<Spec>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Pilot {
    #[serde(skip)]
    pub fit: Fit,
    pub team: u8,
    pub slot: u8,
    pub build: Ship,
    /// Hits left and glow of each shield sector.
    pub armor: [f64; 4],
    pub lit: [f64; 4],
    pub hp: f64,
    pub energy: f64,
    pub x: f64,
    pub y: f64,
    pub vx: f64,
    pub vy: f64,
    pub angle: f64,
    pub steer_dir: i8,
    pub steer_time: f64,
    /// A flyby: near the planet, already used, seconds left, speed to gain, and the visible trail.
    pub approach: bool,
    pub locked: bool,
    pub assist: f64,
    pub gain: f64,
    pub wake: f64,
    pub thrust: bool,
    /// Seconds until each item can be used again.
    pub cool: [f64; ITEMS],
    /// The keys of the step before.
    pub last: Keys,
    pub hold: f64,
    pub rest: f64,
    pub turret: f64,
    pub jump: f64,
    pub ram: f64,
    pub ram_ready: bool,
    pub guard: f64,
    pub charge: f64,
    pub contact: f64,
    pub cloak: f64,
    pub reveal: f64,
    /// Level of the energy shield while it is up.
    pub shield: u8,
    pub barrier_on: bool,
    pub spin: f64,
    pub silent: f64,
    pub immune: f64,
    pub burn: f64,
    pub igniter: Option<Igniter>,
    pub rock_bump: f64,
    pub bump: f64,
    pub flash: f64,
    pub hiss: f64,
    /// Until when the sound of each held item goes on: W3, W8, W13 and A3.
    pub loops: [f64; 4],
    /// Taps on the self-destruct, and whether it went off.
    pub armed: u8,
    pub scuttled: bool,
    /// The omni thrusters: held, and which way they push now.
    pub omni: bool,
    pub strafe: i8,
    pub drive: i8,
    pub jets_on: bool,
    /// The supercharge: steps without energy, then steps of faster recharge and by how many percent.
    pub lock_ticks: u32,
    pub boost_ticks: u32,
    pub boost: f64,
    /// For the health bar: a blocked hit, a lost sector, a heavy hit, and the HP before the last hits.
    pub block_flash: f64,
    pub break_flash: f64,
    pub major_flash: f64,
    pub trail_hp: f64,
    pub trail_until: f64,
    /// HP when the step began.
    #[serde(skip)]
    pub hp_before: f64,
    /// Bits of the items used so far.
    pub shown: u32,
    pub kill_slot: Option<u8>,
    pub down: bool,
    pub exited: bool,
    // Sandbox and training.
    pub dummy: bool,
    pub moving: bool,
    pub invincible: bool,
    pub respawn_at: f64,
    #[serde(skip)]
    pub brain: Option<Brain>,
}

/// Who set a ship on fire, and from where.
#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize)]
pub struct Igniter {
    pub x: f64,
    pub y: f64,
    pub team: u8,
    pub slot: u8,
    pub power: f64,
}

impl Pilot {
    pub fn new(build: &Ship, team: u8, slot: u8) -> Pilot {
        let fit = Fit::of(build);
        let mut armor = [0.0; 4];
        armor[..fit.cfg.sectors].fill(fit.cfg.shield);
        Pilot {
            hp: fit.cfg.hp, energy: fit.cfg.bat, armor, fit, team, slot, build: build.clone(),
            lit: [0.0; 4], x: 0.0, y: 0.0, vx: 0.0, vy: 0.0, angle: 0.0, steer_dir: 0, steer_time: 0.0,
            approach: false, locked: false, assist: 0.0, gain: 0.0, wake: 0.0, thrust: false, cool: [0.0; ITEMS], last: 0,
            hold: 0.0, rest: 0.0, turret: 0.0, jump: 0.0, ram: 0.0, ram_ready: false, guard: 0.0, charge: 0.0, contact: 0.0,
            cloak: 0.0, reveal: 0.0, shield: 0, barrier_on: false, spin: 0.0, silent: 0.0, immune: 0.0, burn: 0.0, igniter: None,
            rock_bump: 0.0, bump: 0.0, flash: 0.0, hiss: 0.0, loops: [0.0; 4], shown: 0, kill_slot: None, down: false, exited: false,
            dummy: false, moving: false, invincible: false, respawn_at: 0.0, brain: None,
            armed: 0, scuttled: false, omni: false, strafe: 0, drive: 0, jets_on: false, lock_ticks: 0, boost_ticks: 0, boost: 0.0,
            block_flash: 0.0, break_flash: 0.0, major_flash: 0.0, trail_hp: 0.0, trail_until: 0.0, hp_before: 0.0,
        }
    }
    pub fn cfg(&self) -> &Stats {
        &self.fit.cfg
    }
    pub fn gear(&self) -> &[Spec] {
        &self.fit.gear
    }
    pub fn item(&self, id: Item) -> Option<&Spec> {
        self.fit.gear.iter().find(|q| q.id == id)
    }
    pub fn at(&self) -> Point {
        at(self.x, self.y)
    }
    pub fn hull(&self) -> u8 {
        self.build.id
    }
    pub fn sectors(&self) -> usize {
        self.fit.cfg.sectors
    }
    /// Cloaked, and not given away by a hit just now.
    pub fn hidden(&self) -> bool {
        self.cloak > 0.0 && self.reveal <= 0.0
    }
    pub fn in_play(&self) -> bool {
        self.hp > 0.0 && !self.exited
    }
    pub fn speed(&self) -> f64 {
        3.25 * self.cfg().v * if self.cloak != 0.0 { 0.8 } else { 1.0 }
    }
    fn assist_limit(&self) -> f64 {
        405f64.min(self.speed() + 185.0)
    }
    /// The shield sector that faces a direction.
    pub fn zone(&self, angle: f64) -> usize {
        let d = wrap(angle - self.angle, TAU);
        match self.hull() {
            0 => usize::from(d >= PI),
            1 => (d / (PI / 2.0)).floor() as usize % 4,
            _ if d < 1.95 => 0,
            _ if d < TAU - 1.95 => 1,
            _ => 2,
        }
    }
    /// Whether a circle overlaps the hull. Its center is given relative to the ship.
    pub fn touches(&self, x: f64, y: f64, r: f64) -> bool {
        let (co, si) = (cos(self.angle), sin(self.angle));
        let (px, py) = (y * co - x * si, -x * co - y * si);
        let poly = &hull(self.hull()).poly;
        let mut inside = false;
        for (i, &(a, b)) in poly.iter().enumerate() {
            let (e, f) = poly[(i + 1) % poly.len()];
            let (u, v, dx, dy) = (e - a, f - b, px - a, py - b);
            if (b > py) != (f > py) && dx < u * dy / v {
                inside = !inside;
            }
            let t = clamp((dx * u + dy * v) / (u * u + v * v), 0.0, 1.0);
            let (nx, ny) = (dx - t * u, dy - t * v);
            if nx * nx + ny * ny <= r * r {
                return true;
            }
        }
        inside
    }
    /// Short taps aim precisely. Only a sustained press reaches full angular speed.
    fn steer(&mut self, direction: i8) {
        if direction != self.steer_dir {
            self.steer_dir = direction;
            self.steer_time = 0.0;
        }
        if direction == 0 {
            return;
        }
        let t = 1f64.min((self.steer_time + DT / 2.0) / 0.28);
        let ease = t * t * (3.0 - 2.0 * t);
        let initial = [34.0, 42.0, 41.0][self.hull() as usize] / hull(self.hull()).r;
        let turn = self.cfg().r * 0.06;
        self.angle = wrap(self.angle + f64::from(direction) * turn * DT * (initial + (1.0 - initial) * ease), TAU);
        self.steer_time += DT;
    }
    fn drift(&mut self, step: f64) {
        self.x = wrap(self.x + self.vx * step, W);
        self.y = wrap(self.y + self.vy * step, H);
    }
    /// The stationary planet would take back all the speed gained on approach. This turns a clean, sideways pass into a
    /// short, bounded push along the flight path. Returns true when the push begins.
    fn planetary_flight(&mut self, f: Frame, gravity: f64) -> bool {
        let (nx, ny, v) = (f.x / f.d, f.y / f.d, dist(self.vx, self.vy));
        let closing = self.vx * nx + self.vy * ny;
        let across = (self.vx * ny - self.vy * nx).abs();
        let depth = clamp((FLYBY_OUTER - f.d) / (FLYBY_OUTER - FLYBY_INNER), 0.0, 1.0);
        if f.d > FLYBY_RESET {
            self.locked = false;
            self.approach = false;
        }
        if !self.locked && f.d < FLYBY_OUTER && closing > 12.0 {
            self.approach = true;
        }
        // A shallow approach turns into a stronger arc. Near-radial dives remain dangerous.
        let curve = depth * depth * (3.0 - 2.0 * depth);
        let pull = gravity * (1.0 + 0.8 * curve * clamp((v - 150.0) / 140.0, 0.0, 1.0));
        self.vx += nx * pull;
        self.vy += ny * pull;
        if self.approach && !self.locked && depth > 0.02 && v < self.assist_limit() && across > 48.0 && across > 0.9 * v && closing <= 0.0 {
            // Charge only once, close to the tangent, then let the ship coast.
            self.locked = true;
            self.assist = FLYBY_DURATION;
            self.gain = depth.sqrt() * if self.thrust { 116.0 } else { 78.0 };
            self.wake = 1.1;
            return true;
        }
        false
    }
    fn carry(&mut self, step: f64) {
        self.wake = 0f64.max(self.wake - step);
        if self.assist <= 0.0 {
            return;
        }
        let elapsed = 1.0 - self.assist / FLYBY_DURATION;
        let h = step.min(self.assist);
        let dv = self.gain * h / FLYBY_DURATION * (1.0 - cos(TAU * (elapsed + h / (2.0 * FLYBY_DURATION))));
        let v = dist(self.vx, self.vy);
        let cap = self.assist_limit();
        if v > 0.0 && v < cap {
            let scale = (v + dv).min(cap) / v;
            self.vx *= scale;
            self.vy *= scale;
        }
        self.assist -= h;
    }
    fn well_limit(&self, bodies: &[Body]) -> f64 {
        let Some(p) = bodies.first().filter(|p| p.kind == PLANET) else { return self.speed() };
        let t = clamp((355.0 - gap(self.at(), p.at())) / 205.0, 0.0, 1.0);
        self.speed() + (self.assist_limit() - self.speed()) * t
    }
    fn pay(&mut self, n: f64) -> bool {
        if self.energy + 1e-7 < n {
            return false;
        }
        self.energy = 0f64.max(self.energy - n);
        true
    }
}
impl Fit {
    fn of(b: &Ship) -> Fit {
        let cfg = b.stats();
        // Slots beyond the standard ones exist only in the sandbox and use spare keys.
        let weapons = b.w.iter().enumerate().map(|(i, k)| (k, if i < 4 { i + 3 } else { i + 8 }));
        let abilities = b.a.iter().enumerate().map(|(i, k)| (k, if i < 2 { i + 7 } else if i == 2 { 10 } else { i + 20 }));
        let gear = weapons.chain(abilities).map(|(k, key)| Spec { key: key as u8, ..spec(*k, b.levels[*k], cfg.base) }).collect();
        Fit { cfg, gear }
    }
}

const FLYBY_OUTER: f64 = 300.0;
const FLYBY_RESET: f64 = 355.0;
const FLYBY_INNER: f64 = 135.0;
const FLYBY_DURATION: f64 = 0.68;

/// The planet, its moon, or a rock. Rocks have no gravity.
#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub struct Body {
    /// 6 is the planet and 7 the moon. Rocks are 7 to 9 by size.
    pub kind: u8,
    pub x: f64,
    pub y: f64,
    pub vx: f64,
    pub vy: f64,
    pub r: f64,
    pub hp: f64,
    pub g: f64,
}
impl Body {
    pub fn at(&self) -> Point {
        at(self.x, self.y)
    }
    pub fn heavy(&self) -> bool {
        self.g != 0.0
    }
    pub fn planet() -> Body {
        Body { kind: PLANET, x: W / 2.0, y: H / 2.0, vx: 0.0, vy: 0.0, r: 74.0, hp: f64::INFINITY, g: PLANET_GRAVITY }
    }
    pub fn moon(x: f64, y: f64) -> Body {
        Body { kind: MOON, x, y, vx: 0.0, vy: 0.0, r: MOON_RADIUS, hp: f64::INFINITY, g: MOON_GRAVITY }
    }
    fn pull(&self, d: f64, step: f64, classic: bool) -> f64 {
        let outer = if self.kind == PLANET { 650.0 } else { 350.0 };
        let t = if classic { 1.0 } else { clamp((outer - d) / (outer * 0.45), 0.0, 1.0) };
        t * t * (3.0 - 2.0 * t) * self.g * step / (d * d + self.r * self.r * 1.5)
    }
}

/// What a shot is. Fragments of a frag shell are not equipment.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum ShotKind {
    Shard,
    Item(Item),
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub struct Shot {
    pub id: ShotKind,
    pub l: u8,
    pub owner: u8,
    pub slot: Option<u8>,
    pub x: f64,
    pub y: f64,
    pub vx: f64,
    pub vy: f64,
    pub r: f64,
    pub age: f64,
    pub life: f64,
    pub remaining: f64,
    pub hp: f64,
    pub max: f64,
    pub dmg: f64,
    pub power: f64,
    pub guide: f64,
    pub dead: bool,
    /// How far a bolt was charged, up to 1.
    pub charge: Option<f64>,
    /// Set when a shell or fragment bursts on a ship.
    pub contact: bool,
    /// Tells shots apart.
    pub serial: u32,
    /// Plasma that has lost half its strength.
    pub faded: bool,
    /// A fragment that bursts once more.
    pub split: bool,
    pub mine: Option<Mine>,
}
#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub struct Mine {
    pub detect: f64,
    pub anchor: (f64, f64),
    pub parked: bool,
    pub chase: bool,
}
impl Shot {
    pub fn at(&self) -> Point {
        at(self.x, self.y)
    }
    /// Fusion bolts burn through these.
    fn light(&self) -> bool {
        matches!(self.id, ShotKind::Shard | ShotKind::Item(W14 | W7 | W6))
    }
    pub fn is(&self, id: Item) -> bool {
        self.id == ShotKind::Item(id)
    }
    fn stop(&mut self) {
        self.vx = 0.0;
        self.vy = 0.0;
        self.guide = 0.0;
    }
    /// A plain shot, for the caller to change.
    pub fn new(id: ShotKind, owner: u8, x: f64, y: f64, vx: f64, vy: f64) -> Shot {
        Shot {
            id, owner, x, y, vx, vy, l: 1, slot: None, r: 3.0, age: 0.0, life: 5.0, remaining: 0.0, hp: 1.0, max: 1.0, dmg: 0.0, power: 1.0,
            guide: 0.0, dead: false, charge: None, contact: false, serial: 0, faded: false, split: false, mine: None,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Paint {
    /// Targeting laser, beam laser, point defense against shots and against ships, tractor vortex.
    Red,
    Cyan,
    Zap,
    Shock,
    Violet,
}
#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub struct Line {
    pub owner: u8,
    pub x: f64,
    pub y: f64,
    pub a: f64,
    pub d: f64,
    pub left: f64,
    pub width: f64,
    pub paint: Paint,
    /// Half the angle of a flame. Other lines have none.
    pub spread: Option<f64>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Wave {
    pub owner: u8,
    pub slot: Option<u8>,
    pub x: f64,
    pub y: f64,
    pub r: f64,
    pub max: f64,
    pub v: f64,
    pub dmg: f64,
    /// Only a picture.
    pub visual: bool,
    /// Ships it has already hit, as indices of `Game::pilots`.
    pub struck: Vec<usize>,
    /// Shots it has already met.
    pub met: Vec<u32>,
    /// The repulsor or the self-destruct. The blast of a mine has none.
    pub item: Option<Item>,
    /// A second repulsor wave that has not started yet.
    pub waiting: bool,
}
impl Wave {
    /// A wave that only shows how far a blast reached.
    fn picture(p: Point, owner: u8, max: f64, v: f64, item: Option<Item>) -> Wave {
        Wave { owner, slot: None, x: p.x, y: p.y, r: 0.0, max, v, dmg: 0.0, visual: true, struck: Vec::new(), met: Vec::new(), item, waiting: false }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Cue {
    /// An item starts. `Event::item` tells which.
    Fire, Windup, Full, Charged, Release, Disrupt, Uncloak, Scuttle,
    Warp, Assist, Shield, Barrier, Crack, Hit, Shatter, Spark, Detonate, Blast, Kill, Aftermath,
    /// Only for the pilot: the howitzer is loaded again, and a key that does nothing now.
    Reload, Denied,
}
/// Something to see or hear.
#[derive(Clone, Copy, Debug)]
pub struct Event {
    pub cue: Cue,
    pub x: f64,
    pub y: f64,
    pub team: u8,
    /// The ship that caused it, as an index of `Game::pilots`. Shots and rocks have none.
    pub ship: Option<usize>,
    /// The item it is about, or the shot.
    pub item: Option<ShotKind>,
    pub charge: Option<f64>,
}

#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize)]
pub struct Intel {
    pub taken: f64,
    pub dealt: f64,
    pub far: f64,
    pub closing: f64,
    pub top: f64,
    pub hull: Option<u8>,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Loss {
    pub team: u8,
    pub hull: u8,
    pub at: f64,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub enum Behavior {
    Passive,
    Evasive,
    Aggressive,
    Normal,
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub struct Options {
    pub planet: bool,
    /// Nothing leaves it to chance.
    pub moon: Option<bool>,
    pub rocks: u32,
    pub classic: bool,
    /// The sandbox: any number of enemies, all against the player.
    pub practice: bool,
    pub invincible: bool,
    pub infinite: bool,
    pub respawn: bool,
    pub behavior: Behavior,
    /// A copy that runs ahead of the server, which alone decides about a self-destruct.
    pub predict: bool,
}
impl Default for Options {
    fn default() -> Self {
        Options { planet: true, moon: None, rocks: ROCKS, classic: false, practice: false, invincible: false, infinite: false, respawn: false, behavior: Behavior::Normal, predict: false }
    }
}

/// Who or what does damage.
#[derive(Clone, Copy)]
struct Source {
    x: f64,
    y: f64,
    team: u8,
    slot: Option<u8>,
    ship: Option<usize>,
    item: Option<ShotKind>,
    charge: Option<f64>,
}
impl Source {
    fn shot(p: &Shot) -> Source {
        Source { x: p.x, y: p.y, team: p.owner, slot: p.slot, ship: None, item: Some(p.id), charge: p.charge }
    }
}

/// The whole state of a fight. Saving it saves everything that matters, because nothing is kept outside of it.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Game {
    pub opts: Options,
    seed: u32,
    /// Every ship of every fleet. The lists below hold indices of it.
    pub pilots: Vec<Pilot>,
    pub teams: Vec<Vec<Option<usize>>>,
    pub active: Vec<usize>,
    pub bodies: Vec<Body>,
    pub shots: Vec<Shot>,
    pub lines: Vec<Line>,
    pub waves: Vec<Wave>,
    orbital: bool,
    moon_angle: f64,
    pub moon_spin: f64,
    pub theme: u8,
    pub sky: u8,
    pub time: f64,
    /// Steps left after a ship was lost.
    pub after: Option<u32>,
    pub done: bool,
    /// Nobody wins if both fleets are gone.
    pub winner: Option<u8>,
    /// Sides that have to send a reserve before the fight goes on.
    pub need: Vec<u8>,
    pub losses: Vec<Loss>,
    pub intel: Vec<Intel>,
    /// Bits of the items each side has used.
    pub seen: Vec<u32>,
    pub destroyed: u32,
    /// Shots so far.
    serial: u32,
    #[serde(skip)]
    pub events: Vec<Event>,
    /// Serials of the shots that point defense stopped in this step.
    #[serde(skip)]
    pub zapped: Vec<u32>,
}

fn random(seed: &mut u32) -> f64 {
    *seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
    f64::from(*seed) / 4_294_967_296.0
}
fn hostile(i: u8, j: u8) -> bool {
    (i == 0) != (j == 0)
}

impl Game {
    pub fn new(fleets: &[&Fleet], open: &[usize], seed: u32, opts: Options) -> Game {
        let mut pilots = Vec::new();
        let teams: Vec<Vec<Option<usize>>> = fleets
            .iter()
            .enumerate()
            .map(|(i, f)| {
                let one = |(j, b): (usize, &Option<Ship>)| {
                    b.as_ref().map(|b| {
                        pilots.push(Pilot::new(b, i as u8, j as u8));
                        pilots.len() - 1
                    })
                };
                f.ships.iter().enumerate().map(one).collect()
            })
            .collect();
        let active: Vec<usize> = open.iter().enumerate().map(|(i, &j)| teams[i][j].expect("the lead ship exists")).collect();
        let sides = active.len();
        let mut g = Game {
            opts, seed, pilots, teams, active, bodies: Vec::new(), shots: Vec::new(), lines: Vec::new(), waves: Vec::new(), orbital: false,
            moon_angle: 0.0, moon_spin: 0.0, theme: 0, sky: 0, time: 0.0, after: None, done: false, winner: None, need: Vec::new(), losses: Vec::new(),
            intel: vec![Intel::default(); sides], seen: vec![0; sides], destroyed: 0, serial: 0, events: Vec::new(), zapped: Vec::new(),
        };
        g.build_world();
        g
    }

    fn rnd(&mut self) -> f64 {
        random(&mut self.seed)
    }
    fn spot(&mut self) -> Point {
        let x = self.rnd() * W;
        at(x, self.rnd() * H)
    }
    /// Limits how much closer one side may start to the planet.
    fn clear(&self, p: Point) -> bool {
        !self.opts.planet || (500.0..1320.0).contains(&gap(CENTER, p))
    }

    fn build_world(&mut self) {
        let opts = self.opts;
        self.orbital = opts.planet && opts.moon.unwrap_or_else(|| random(&mut self.seed) < 0.25);
        self.moon_spin = if self.rnd() > 0.5 { 0.27 } else { -0.27 };
        for i in 0..self.active.len() {
            let a = self.rnd() * TAU;
            let mut n = 0;
            let p = loop {
                let p = self.spot();
                n += 1;
                let first = self.ship(0).at();
                let bad = !self.clear(p)
                    || i == 1 && {
                        let d = gap(first, p);
                        !(1000.0..=1400.0).contains(&d) || (gap(CENTER, p) - gap(CENTER, first)).abs() > 210.0 && n < 600
                    }
                    || i > 1 && (gap(first, p) < 450.0 || (1..i).any(|t| gap(self.ship(t).at(), p) < if n < 500 { 160.0 } else { 80.0 }));
                // A small arena may have no perfect place.
                if !bad || n >= 1800 {
                    break p;
                }
            };
            let angle = self.rnd() * TAU;
            let s = self.ship_mut(i);
            (s.x, s.y, s.angle, s.vx, s.vy) = (p.x, p.y, angle, 32.0 * cos(a), 32.0 * sin(a));
        }
        self.moon_angle = self.rnd() * TAU;
        if opts.planet {
            self.bodies.push(Body::planet());
        }
        if self.orbital {
            self.bodies.push(Body::moon(0.0, 0.0));
            self.orbit(0.0);
        }
        let (mut i, mut tries) = (0, 0);
        while i < opts.rocks && tries < 5000 {
            tries += 1;
            let p = self.spot();
            let r = 7.0 + self.rnd() * 10.0;
            let size = if r < 10.0 { 0 } else if r < 14.0 { 1 } else { 2 };
            let vx = self.rnd() * 36.0 - 18.0;
            let vy = self.rnd() * 36.0 - 18.0;
            let rock = Body { kind: 7 + size, x: p.x, y: p.y, vx, vy, r, hp: [12.0, 24.0, 48.0][size as usize], g: 0.0 };
            if self.active.iter().any(|&s| gap(self.pilots[s].at(), p) < ROCK_CLEARANCE) || self.bodies.iter().any(|b| gap(b.at(), p) < b.r + r + 60.0) {
                continue;
            }
            self.bodies.push(rock);
            i += 1;
        }
        self.theme = (self.rnd() * 5.0).floor() as u8;
        self.sky = if self.rnd() < 0.28 { 1 + (self.rnd() * 4.0).floor() as u8 } else { 0 };
    }

    fn orbit(&mut self, time: f64) {
        let (a, spin) = (self.moon_angle + time * self.moon_spin, self.moon_spin);
        if let Some(m) = self.bodies.iter_mut().find(|b| b.kind == MOON && b.heavy()) {
            m.x = CENTER.x + cos(a) * MOON_ORBIT;
            m.y = CENTER.y + sin(a) * MOON_ORBIT;
            m.vx = -sin(a) * MOON_ORBIT * spin;
            m.vy = cos(a) * MOON_ORBIT * spin;
        }
    }

    pub fn ship(&self, i: usize) -> &Pilot {
        &self.pilots[self.active[i]]
    }
    pub fn ship_mut(&mut self, i: usize) -> &mut Pilot {
        &mut self.pilots[self.active[i]]
    }
    pub fn ships(&self) -> impl Iterator<Item = &Pilot> + '_ {
        self.active.iter().map(|&i| &self.pilots[i])
    }
    pub fn pilot(&self, team: usize, slot: usize) -> Option<&Pilot> {
        Some(&self.pilots[(*self.teams.get(team)?.get(slot)?)?])
    }
    /// Ships that can still replace the current one.
    pub fn reserves(&self, i: usize) -> impl Iterator<Item = &Pilot> + '_ {
        let current = self.active[i];
        self.teams[i].iter().flatten().filter(move |&&s| s != current).map(|&s| &self.pilots[s]).filter(|s| s.hp > 0.0)
    }

    fn effect(&mut self, cue: Cue, at: Point, team: u8, ship: Option<usize>) {
        self.events.push(Event { cue, x: at.x, y: at.y, team, ship, item: None, charge: None });
    }
    fn ship_effect(&mut self, cue: Cue, s: usize) {
        self.effect(cue, self.pilots[s].at(), 0, Some(s));
    }
    fn shot_effect(&mut self, cue: Cue, p: &Shot) {
        self.events.push(Event { cue, x: p.x, y: p.y, team: 0, ship: None, item: Some(p.id), charge: p.charge });
    }
    /// A sound of one of a ship's items.
    fn cue(&mut self, s: usize, item: Item, cue: Cue) {
        let p = &self.pilots[s];
        self.events.push(Event { cue, x: p.x, y: p.y, team: p.team, ship: Some(s), item: Some(ShotKind::Item(item)), charge: None });
    }
    fn add_shot(&mut self, p: Shot) {
        self.serial += 1;
        self.shots.push(Shot { serial: self.serial, ..p });
    }

    /// The enemy of `owner` that is nearest to a place, or with an angle, the one best in line. Cloaked ships come last.
    fn nearest(&self, p: Point, owner: u8, facing: Option<f64>) -> Option<usize> {
        if !self.opts.practice {
            let t = self.active[1 - owner as usize];
            return self.pilots[t].in_play().then_some(t);
        }
        let (mut best, mut target) = (f64::INFINITY, None);
        for &i in &self.active {
            let o = &self.pilots[i];
            if o.hp > 0.0 && hostile(owner, o.team) {
                let r = frame(p, o.at());
                let off = facing.map_or(0.0, |angle| diff(angle - r.a, TAU).abs() * 360.0);
                let score = r.d + off + if o.hidden() { 3000.0 } else { 0.0 };
                if score < best {
                    (best, target) = (score, Some(i));
                }
            }
        }
        target
    }

    /// Sends a reserve ship into the fight.
    pub fn replace(&mut self, side: u8, slot: usize) -> bool {
        let i = side as usize;
        if !self.need.contains(&side) || !self.reserves(i).any(|s| s.slot as usize == slot) {
            return false;
        }
        let Some(s) = self.teams[i][slot] else { return false };
        let (t, t_hidden) = (self.ship(1 - i).at(), self.ship(1 - i).hidden());
        let (mut best, mut start) = (f64::NEG_INFINITY, None);
        for _ in 0..96 {
            let a = self.rnd() * TAU;
            let d = 775.0 + self.rnd() * 260.0;
            let p = if t_hidden { self.spot() } else { at(wrap(t.x + cos(a) * d, W), wrap(t.y + sin(a) * d, H)) };
            if gap(t, p) < 500.0 {
                continue;
            }
            let clear = self.bodies.iter().map(|o| gap(p, o.at()) - if o.heavy() { 300.0 } else { 70.0 });
            let clear = clear.chain(self.shots.iter().map(|o| gap(p, o.at()) - 155.0)).fold(f64::INFINITY, f64::min);
            if clear > best {
                (best, start) = (clear, Some(p));
            }
        }
        let start = start.unwrap_or(self.pilots[s].at());
        let angle = if t_hidden { self.rnd() * TAU } else { frame(start, t).a };
        self.ship_mut(1 - i).brain = None;
        let p = &mut self.pilots[s];
        (p.x, p.y, p.vx, p.vy, p.angle) = (start.x, start.y, 0.0, 0.0, angle);
        (p.steer_time, p.jump, p.cloak, p.charge, p.assist, p.wake, p.ram, p.guard, p.hold) = Default::default();
        (p.thrust, p.approach, p.locked, p.barrier_on, p.exited, p.shield, p.last) = Default::default();
        p.brain = None;
        self.active[i] = s;
        self.need.retain(|k| *k != side);
        true
    }

    fn hit(&mut self, t: usize, p: Source, mut amount: f64, continuous: bool, pierce: bool) {
        let s = &mut self.pilots[t];
        if !hostile(p.team, s.team) || !s.in_play() {
            return;
        }
        let k = s.zone(frame(s.at(), at(p.x, p.y)).a);
        s.reveal = 0.36;
        if s.shield > 0 {
            s.block_flash = 0.18;
            if !continuous || s.hiss == 0.0 {
                s.hiss = 0.15;
                let (x, y, team) = (s.x, s.y, s.team);
                self.events.push(Event { cue: Cue::Barrier, x, y, team, ship: Some(t), item: p.item, charge: None });
            }
            return;
        }
        if s.guard > 0.0 {
            amount *= 0.25;
        }
        let shielded = !pierce && s.armor[k] > 0.0;
        if shielded {
            let absorbed = if continuous { amount.min(s.armor[k] * 10.0) } else { amount };
            s.armor[k] = 0f64.max(s.armor[k] - if continuous { absorbed / 10.0 } else { 1.0 });
            if s.armor[k] < 1e-7 {
                s.armor[k] = 0.0;
            }
            amount -= absorbed * 0.5;
            s.lit[k] = 0.25;
            s.block_flash = 0.19;
            if s.armor[k] == 0.0 {
                s.break_flash = 0.32;
            }
        } else {
            s.flash = 0.085;
        }
        let (here, team, broken) = (s.at(), s.team, s.armor[k] <= 0.0);
        let sounds = !continuous || s.hiss <= 0.0;
        if sounds {
            s.hiss = 0.15;
        }
        if !s.invincible {
            s.hp -= amount;
            s.kill_slot = p.slot;
            let from = self.ship(p.team as usize);
            let far = !from.hidden() && gap(here, from.at()) > 500.0;
            self.intel[team as usize].taken += amount;
            self.intel[p.team as usize].dealt += amount;
            if far {
                self.intel[team as usize].far += amount;
            }
        }
        if sounds {
            let cue = if !shielded { Cue::Hit } else if broken { Cue::Crack } else { Cue::Shield };
            let (place, ship) = if continuous { (here, Some(t)) } else { (at(p.x, p.y), p.ship) };
            let charge = if continuous { None } else { p.charge };
            self.events.push(Event { cue, x: place.x, y: place.y, team, ship, item: p.item, charge });
        }
    }
    fn source(&self, s: usize, item: Item) -> Source {
        let p = &self.pilots[s];
        Source { x: p.x, y: p.y, team: p.team, slot: Some(p.slot), ship: Some(s), item: Some(ShotKind::Item(item)), charge: None }
    }
    /// Damages a rock. Returns true if it is gone.
    fn rock_hit(&mut self, o: usize, dmg: f64) -> bool {
        if self.bodies[o].heavy() {
            return false;
        }
        self.bodies[o].hp -= dmg;
        if self.bodies[o].hp > 0.0 {
            return false;
        }
        let rock = self.bodies.remove(o);
        self.effect(Cue::Shatter, rock.at(), 0, None);
        true
    }
    fn trace(&mut self, s: usize, a: f64, d: f64, paint: Paint, width: f64) {
        let p = &self.pilots[s];
        self.lines.push(Line { x: p.x, y: p.y, a, d, paint, width, left: 0.075, owner: p.team, spread: None });
    }
    fn shoot(&self, s: usize, q: &Spec, a: f64, offset: f64) -> Shot {
        let s = &self.pilots[s];
        let (co, si) = (cos(a), sin(a));
        let m = if a == s.angle { s.cfg().h / 2.0 } else { 23.0 } + 3.0;
        let power = if q.id.is_weapon() { s.cfg().damage } else { 1.0 };
        Shot {
            l: q.l, slot: Some(s.slot), r: q.z, remaining: q.r, hp: q.h, max: q.h, dmg: q.d * power, power, guide: q.g,
            life: if q.life > 0.0 { q.life } else { 5.0 },
            ..Shot::new(
                ShotKind::Item(q.id), s.team, s.x + co * m - si * offset, s.y + si * m + co * offset,
                q.v * co + s.vx * q.inherit, q.v * si + s.vy * q.inherit,
            )
        }
    }
    fn spawn(&mut self, s: usize, q: &Spec, a: f64, offset: f64) {
        let shot = self.shoot(s, q, a, offset);
        self.add_shot(shot);
    }
    fn burst(&mut self, i: usize) {
        let p = self.shots[i];
        if p.dead {
            return;
        }
        self.shots[i].dead = true;
        self.shot_effect(if p.contact { Cue::Blast } else { Cue::Detonate }, &p);
        let n = if p.split { 3 } else if p.l >= 3 { 12 } else { 8 };
        for i in 0..n {
            let f = f64::from(i);
            let a = if p.split { atan2(p.vy, p.vx) + (f - 1.0) * 0.38 } else { TAU * f / f64::from(n) };
            let v = if p.split { 420.0 } else if p.l >= 3 { 385.0 } else { 290.0 };
            let remaining = if p.split { 140.0 } else { [180.0, 220.0, 280.0][p.l.clamp(1, 3) as usize - 1] };
            self.add_shot(Shot {
                id: ShotKind::Shard, vx: v * cos(a), vy: v * sin(a), life: 2.0, age: 0.0, r: 2.0, remaining,
                dmg: if p.split { 5.0 } else { 7.0 } * p.power, hp: 1.0, max: 1.0, dead: false, split: !p.split && p.l >= 4 && i % 3 == 0, ..p
            });
        }
    }
    fn explode(&mut self, i: usize) {
        let p = self.shots[i];
        if p.dead {
            return;
        }
        self.shots[i].dead = true;
        let reach = if p.l >= 2 { 110.0 } else { 80.0 };
        self.waves.push(Wave::picture(p.at(), p.owner, reach, 520.0, None));
        let mut connected = false;
        for k in 0..self.active.len() {
            let t = self.active[k];
            let s = &self.pilots[t];
            if hostile(p.owner, s.team) && s.in_play() && gap(p.at(), s.at()) < reach {
                connected = true;
                self.hit(t, Source::shot(&p), p.dmg, false, false);
            }
        }
        self.shot_effect(if connected { Cue::Blast } else { Cue::Detonate }, &p);
    }
    /// Ends a shot. `contact` means that it met a ship, whose hit already makes a sound.
    fn destroy(&mut self, i: usize, contact: bool) {
        let p = self.shots[i];
        if p.dead {
            return;
        }
        if p.is(W9) {
            return self.explode(i);
        }
        if p.is(W4) || p.split {
            self.shots[i].contact = contact;
            return self.burst(i);
        }
        self.shots[i].dead = true;
        if matches!(p.id, ShotKind::Item(W1 | W12 | W2 | W10 | W11 | W17)) {
            self.shot_effect(if contact { Cue::Blast } else { Cue::Detonate }, &p);
        } else if !contact {
            self.shot_effect(Cue::Spark, &p);
        }
    }

    fn self_destruct(&mut self, i: usize) {
        let Some(&q) = self.pilots[i].item(A12) else { return };
        let s = &mut self.pilots[i];
        (s.hp, s.scuttled, s.armed) = (0.0, true, 3);
        (s.cloak, s.shield, s.guard, s.charge, s.ram) = Default::default();
        let (here, team) = (s.at(), s.team);
        self.cue(i, A12, Cue::Scuttle);
        // The blast hits before anybody moves. The spreading fire is only a picture, so nobody is hit twice.
        self.waves.push(Wave::picture(here, team, q.r, q.r / 0.56, Some(A12)));
        for k in 0..self.active.len() {
            let t = self.active[k];
            let o = &self.pilots[t];
            if o.in_play() && hostile(team, o.team) && gap(here, o.at()) <= q.r {
                self.hit(t, self.source(i, A12), q.d, false, false);
            }
        }
    }

    fn tick_pilot(&mut self, i: usize, keys: Keys) {
        let can_jump = down(keys, JUMP) && self.pilots[i].jump == 0.0 && self.reserves(self.pilots[i].team as usize).next().is_some();
        let s = &mut self.pilots[i];
        (s.shield, s.drive, s.strafe, s.omni) = Default::default();
        let mut charged = false;
        if s.lock_ticks > 0 {
            s.energy = 0.0;
            s.lock_ticks -= 1;
            if let (0, Some(&q)) = (s.lock_ticks, s.item(A14)) {
                s.boost_ticks = (120.0 * q.duration) as u32;
                s.boost = q.bonus;
                charged = true;
            }
        } else if s.boost_ticks > 0 {
            s.boost_ticks -= 1;
            if s.boost_ticks == 0 {
                s.boost = 0.0;
            }
        }
        let spun = s.spin > 0.0;
        for v in [
            &mut s.block_flash, &mut s.break_flash, &mut s.major_flash, &mut s.rock_bump, &mut s.flash, &mut s.bump, &mut s.guard, &mut s.ram,
            &mut s.spin, &mut s.silent, &mut s.immune, &mut s.burn, &mut s.reveal, &mut s.hiss,
        ] {
            *v = 0f64.max(*v - DT);
        }
        let mut recovered = false;
        if s.spin < 1e-8 {
            s.spin = 0.0;
            recovered = spun;
        }
        if s.immune < 1e-8 {
            s.immune = 0.0;
        }
        let loading = s.cool[W17 as usize] > 1e-8;
        for v in s.cool.iter_mut().chain(&mut s.lit) {
            *v = 0f64.max(*v - DT);
        }
        let loaded = loading && s.cool[W17 as usize] <= 1e-8;
        let fresh = keys & !s.last;
        let jammed = s.spin > 0.0 && s.gear().iter().any(|q| !q.id.is_weapon() && down(fresh, q.key));
        s.hold = if can_jump { s.hold + DT } else { 0.0 };
        let warps = s.hold >= 0.4 - 1e-8;
        if warps {
            s.jump = 4.6 + DT;
            (s.armed, s.cloak, s.charge, s.guard, s.ram, s.contact) = Default::default();
        }
        if charged {
            self.ship_effect(Cue::Charged, i);
        }
        if recovered {
            self.cue(i, A8, Cue::Release);
        }
        if loaded {
            self.cue(i, W17, Cue::Reload);
        }
        if jammed {
            let (here, team) = (self.pilots[i].at(), self.pilots[i].team);
            self.effect(Cue::Denied, here, team, Some(i));
        }
        if warps {
            self.ship_effect(Cue::Warp, i);
        }
        let s = &mut self.pilots[i];
        if s.jump != 0.0 {
            s.barrier_on = false;
            s.jump = 1e-8f64.max(s.jump - DT);
            return;
        }
        // Few enough to keep on the stack: supercharge, shield, cloak, thrusters and self-destruct.
        let mut cues = [None; 5];
        let free = s.spin == 0.0;
        let pressed = |last: Keys, key: u8| down(keys, key) && !down(last, key);
        if let Some(&q) = s.item(A14) {
            let asked = free && pressed(s.last, q.key);
            if asked && s.energy < s.cfg().bat - 1e-7 {
                cues[0] = Some((A14, Cue::Denied));
            } else if asked && s.boost_ticks == 0 && s.lock_ticks == 0 {
                s.energy = 0.0;
                s.lock_ticks = (120.0 * q.lock) as u32;
                s.charge = 0.0;
                s.shown |= A14.bit();
                cues[0] = Some((A14, Cue::Fire));
            }
        }
        if let Some(&q) = s.item(A11) {
            if free && down(keys, q.key) && s.cool[A11 as usize] == 0.0 && s.pay(if s.barrier_on { 0.0 } else { q.e } + q.drain * DT) {
                s.shield = q.l;
                s.shown |= A11.bit();
            }
        }
        if !s.barrier_on && s.shield > 0 {
            cues[1] = Some((A11, Cue::Fire));
        }
        if s.barrier_on && s.shield == 0 {
            s.cool[A11 as usize] = 0.75;
            cues[1] = Some((A11, Cue::Release));
        }
        s.barrier_on = s.shield > 0;
        let cloaked = s.cloak != 0.0;
        if let Some(&q) = s.item(A1) {
            if free && pressed(s.last, q.key) && s.cool[A1 as usize] == 0.0 {
                s.cloak = if s.cloak == 0.0 && s.pay(q.e) { q.duration } else { 0.0 };
                s.cool[A1 as usize] = 0.45;
                if s.cloak > 0.0 {
                    s.shown |= A1.bit();
                }
            }
        }
        if s.cloak > 0.0 {
            s.cloak = if s.pay(6.0 * DT) { 0f64.max(s.cloak - DT) } else { 0.0 };
        }
        if cloaked != (s.cloak != 0.0) {
            cues[2] = Some((A1, if cloaked { Cue::Uncloak } else { Cue::Fire }));
        }
        s.rest = 0f64.max(s.rest - DT);
        if s.lock_ticks == 0 && s.rest == 0.0 && s.shield == 0 && s.cloak == 0.0 && s.charge < 1.0 {
            s.energy = s.cfg().bat.min(s.energy + DT * s.cfg().regen * (1.0 + s.boost / 100.0));
        }
        if let Some(&q) = s.item(A13).filter(|q| free && down(keys, q.key)) {
            s.omni = true;
            let axis = |more, less| i8::from(down(keys, more)) - i8::from(down(keys, less));
            let (drive, strafe) = (axis(THRUST, REVERSE), axis(RIGHT, LEFT));
            if (drive != 0 || strafe != 0) && s.pay(q.drain * DT) {
                s.rest = 0.4;
                (s.drive, s.strafe) = (drive, strafe);
                s.shown |= A13.bit();
                if !s.jets_on {
                    cues[3] = Some((A13, Cue::Fire));
                }
            }
        }
        s.jets_on = s.strafe != 0 || s.drive != 0;
        if let Some(&q) = s.item(A12) {
            if free && pressed(s.last, q.key) {
                s.armed = s.armed.saturating_add(1);
                s.shown |= A12.bit();
                if s.armed < 3 {
                    cues[4] = Some((A12, Cue::Fire));
                }
            }
        }
        for (item, cue) in cues.into_iter().flatten() {
            self.cue(i, item, cue);
        }
    }

    fn beam(&mut self, i: usize, target: Option<usize>, q: &Spec) {
        let s = &self.pilots[i];
        let (auto, fire) = (q.id == W3, q.id == W8);
        let rel = target.map(|t| frame(s.at(), self.pilots[t].at()));
        let angle = match rel {
            Some(rel) if auto => rel.a,
            _ => s.angle,
        };
        let along = |o: Point| {
            let b = frame(s.at(), o);
            (b.d * cos(b.a - angle), b.d * sin(b.a - angle))
        };
        let (mut reach, mut block) = (q.r, None);
        for (k, b) in self.bodies.iter().enumerate() {
            let (u, v) = along(b.at());
            if u > 0.0 && v.abs() < b.r {
                let edge = u - (b.r * b.r - v * v).sqrt();
                if edge < reach {
                    (reach, block) = (0f64.max(edge), Some(k));
                }
            }
        }
        let wide = if q.l >= 3 { 0.53 } else { 0.32 };
        let mut connect = false;
        if let (Some(t), Some(rel)) = (target.map(|t| &self.pilots[t]), rel) {
            if auto {
                connect = !t.hidden() && rel.d <= reach;
            } else if fire {
                connect = rel.d <= reach && diff(rel.a - angle, TAU).abs() < wide;
            } else {
                let (u, v) = along(t.at());
                if v.abs() < 38.0 {
                    let mut k = 0f64.max(u - 34.0);
                    while k <= reach.min(u + 34.0) {
                        if t.touches(k * cos(angle) - rel.x, k * sin(angle) - rel.y, 2.0) {
                            connect = true;
                            reach = k;
                            break;
                        }
                        k += 3.0;
                    }
                }
            }
        }
        let shielded = target.is_some_and(|t| self.pilots[t].shield > 0);
        let s = &mut self.pilots[i];
        if q.id == W13 {
            s.contact = if connect && !shielded { s.contact + DT } else { 0.0 };
        }
        let (x, y, team, slot, power) = (s.x, s.y, s.team, s.slot, s.cfg().damage);
        let focus = if q.id == W13 && q.l == 4 { 1.0 + 0.6f64.min(s.contact) } else { 1.0 };
        match (target, block) {
            (Some(t), _) if connect => {
                self.hit(t, self.source(i, q.id), q.d * power * DT * focus, true, false);
                let t = &mut self.pilots[t];
                if fire && q.l == 4 && t.shield == 0 {
                    t.burn = 2.0;
                    t.igniter = Some(Igniter { x, y, team, slot, power });
                }
            }
            (_, Some(block)) => {
                self.rock_hit(block, q.d * power * DT);
            }
            _ => {}
        }
        if auto {
            self.trace(i, angle, rel.filter(|_| connect).map_or(reach, |rel| rel.d), Paint::Red, 2.0);
        } else if fire {
            self.lines.push(Line { x, y, a: angle, d: reach, spread: Some(wide), left: 0.025, owner: team, width: 0.0, paint: Paint::Red });
        } else {
            self.trace(i, angle, reach, Paint::Cyan, 2.0);
        }
    }

    fn fire_gear(&mut self, i: usize, target: Option<usize>, q: &Spec, held: bool, pressed: bool) {
        let id = q.id;
        let c = id as usize;
        let s = &self.pilots[i];
        if s.silent > 0.0 && id == W13 {
            self.pilots[i].contact = 0.0;
        }
        let s = &self.pilots[i];
        // These work in `tick_pilot`.
        let elsewhere = matches!(id, A1 | A11 | A12 | A13 | A14);
        if elsewhere || s.spin > 0.0 && !id.is_weapon() || s.jump != 0.0 || s.silent > 0.0 && id.is_weapon() {
            return;
        }
        // A cloaked target cannot be aimed at.
        let aim = target.map(|t| &self.pilots[t]).filter(|t| !t.hidden()).map(|t| (frame(s.at(), t.at()), t.vx, t.vy, t.cfg().m));
        if id == W6 {
            let Some((rel, tvx, tvy, _)) = aim else { return };
            let lead = rel.d / q.v;
            let a = atan2(rel.y + (tvy - s.vy * q.inherit) * lead, rel.x + (tvx - s.vx * q.inherit) * lead);
            let s = &mut self.pilots[i];
            s.turret += clamp(diff(a - s.turret, TAU), -q.force * DT, q.force * DT);
            if diff(a - s.turret, TAU).abs() > 0.18 {
                return;
            }
        }
        let s = &mut self.pilots[i];
        if id == W13 && !held {
            s.contact = 0.0;
        }
        if id == W10 && s.charge > 0.0 {
            if held {
                let next = s.charge + DT / q.duration;
                let full = next >= 1.0 - 1e-9;
                let ready = s.charge < 1.0 && full;
                s.charge = if full { 1.0 } else { next };
                if ready {
                    self.ship_effect(Cue::Charged, i);
                }
                return;
            }
            let u = s.charge;
            let mut p = self.shoot(i, q, self.pilots[i].angle, 0.0);
            p.charge = Some(u);
            p.dmg = (12.0 + (q.d - 12.0) * u) * p.power;
            p.r = 4.0 + u * (q.z - 4.0);
            p.hp = (q.h * u).ceil();
            p.max = p.hp;
            self.add_shot(p);
            let s = &mut self.pilots[i];
            s.rest = 0.4;
            s.cool[c] = q.c;
            s.charge = 0.0;
            s.cloak = 0.0;
            self.cue(i, W10, if u == 1.0 { Cue::Full } else { Cue::Fire });
            if let Some(e) = self.events.last_mut() {
                e.charge = Some(u);
            }
            return;
        }
        if !held || id == A16 && !pressed {
            return;
        }
        let (team, slot) = (s.team, s.slot);
        let owned = |p: &Shot| p.owner == team && p.is(id) && !p.dead;
        if id == W4 {
            if !pressed {
                return;
            }
            if let Some(shell) = self.shots.iter().position(owned) {
                self.burst(shell);
                self.pilots[i].cloak = 0.0;
                return;
            }
        }
        if self.pilots[i].cool[c] > 1e-8
            || id == W11 && self.shots.iter().filter(|p| owned(p) && p.slot == Some(slot)).count() >= 3
            // The laser follows a ship that it can see even beyond its range.
            || id == W3 && aim.is_none()
            || id == A3 && !aim.is_some_and(|(rel, ..)| rel.d <= q.r)
            || id == W9 && self.shots.iter().filter(|p| owned(p)).count() > q.n
        {
            return;
        }
        let (time, s) = (self.time, &mut self.pilots[i]);
        if !s.pay(q.e + q.drain * DT) {
            if id == W13 {
                s.contact = 0.0;
            }
            return;
        }
        if id.is_weapon() {
            s.rest = 0.4;
            s.cloak = 0.0;
        }
        s.cool[c] = q.c;
        s.shown |= id.bit();
        if q.drain == 0.0 {
            self.cue(i, id, if id == W10 { Cue::Windup } else { Cue::Fire });
        } else if let Some(k) = LOOPS.iter().position(|l| *l == id) {
            if s.loops[k] <= time {
                s.loops[k] = time + 0.14;
                self.cue(i, id, Cue::Fire);
            }
        }
        let (x, y, angle, turret) = (self.pilots[i].x, self.pilots[i].y, self.pilots[i].angle, self.pilots[i].turret);
        match id {
            W3 | W8 | W13 => self.beam(i, target, q),
            W17 => {
                self.spawn(i, q, angle, 0.0);
                self.recoil(i);
            }
            W6 => self.spawn(i, q, turret, 0.0),
            W7 => {
                for j in 0..q.n {
                    self.spawn(i, q, angle + 0.72 * (j as f64 / (q.n as f64 - 1.0) - 0.5), 0.0);
                }
            }
            W9 => {
                if self.shots.iter().filter(|p| owned(p)).count() >= q.n {
                    if let Some(oldest) = self.shots.iter().position(owned) {
                        self.explode(oldest);
                    }
                }
                let mut p = self.shoot(i, q, angle + PI, 0.0);
                (p.vx, p.vy, p.life, p.remaining) = (0.0, 0.0, f64::INFINITY, f64::INFINITY);
                p.mine = Some(Mine { detect: q.r, anchor: (p.x, p.y), parked: false, chase: false });
                self.add_shot(p);
            }
            W10 => self.pilots[i].charge = DT / q.duration,
            W12 => self.spawn(i, q, angle + PI, 0.0),
            W14 => {
                self.spawn(i, q, angle, -5.0);
                self.spawn(i, q, angle, 5.0);
            }
            W15 => {
                let s = &mut self.pilots[i];
                s.ram = 0.35;
                s.ram_ready = true;
                if q.l >= 3 {
                    s.guard = 0.5;
                }
            }
            A16 => self.point_defense(i, q),
            A3 => {
                if let (Some(t), Some((rel, _, _, mass))) = (target, aim) {
                    let force = q.force * DT / mass;
                    self.pilots[t].vx -= cos(rel.a) * force;
                    self.pilots[t].vy -= sin(rel.a) * force;
                    let s = &self.pilots[i];
                    let (x, y, owner, d) = (s.x, s.y, s.team, (s.cfg().h * 3.0).min(rel.d * 0.74));
                    self.lines.retain(|l| l.paint != Paint::Violet || l.owner != owner);
                    self.lines.push(Line { x, y, a: rel.a, d, paint: Paint::Violet, width: 1.0, left: 0.038, owner, spread: None });
                }
            }
            A7 => {
                for j in 0..q.n {
                    self.waves.push(Wave {
                        owner: team, slot: Some(slot), x, y, v: q.v, r: -(j as f64) * q.v * 0.32, max: q.r, dmg: q.d, visual: false, struck: Vec::new(),
                        met: Vec::new(), item: Some(A7), waiting: j > 0,
                    });
                }
            }
            _ => self.spawn(i, q, angle, 0.0),
        }
    }

    /// The howitzer pushes its ship back. It takes most of the forward speed and then some, but leaves sideways speed alone,
    /// and never makes the ship faster backward than a little above its cruising speed.
    fn recoil(&mut self, i: usize) {
        let s = &mut self.pilots[i];
        let (x, y) = (cos(s.angle), sin(s.angle));
        let (forward, cruise) = (x * s.vx + y * s.vy, 3.25 * s.cfg().v);
        let push = clamp(forward, 0.0, cruise) * 0.87 + 104.0 / s.cfg().m.sqrt();
        let kick = push.min(0f64.max(forward + 185f64.max(cruise * 1.35)));
        s.vx -= kick * x;
        s.vy -= kick * y;
    }

    /// One pulse stops the few objects that would arrive first. What breaks off during the pulse waits for the next one.
    fn point_defense(&mut self, i: usize, q: &Spec) {
        #[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
        enum Goal {
            Shot(usize),
            Rock(usize),
            Ship(usize),
        }
        self.pilots[i].cloak = 0.0;
        let s = &self.pilots[i];
        let (team, size) = (s.team, s.cfg().w.max(s.cfg().h) * 0.46);
        let mut goals = Vec::new();
        let mut consider = |goal: Goal, place: Point, vx: f64, vy: f64, r: f64| {
            let b = frame(s.at(), place);
            if b.d > q.r {
                return;
            }
            let (vx, vy) = (vx - s.vx, vy - s.vy);
            let (v2, radius) = (vx * vx + vy * vy, size + r);
            let (c, p) = (b.d * b.d - radius * radius, -(vx * b.x + vy * b.y));
            let root = p * p - v2 * c;
            let eta = if c <= 0.0 { 0.0 } else if p > 0.0 && root >= 0.0 { (p - root.sqrt()) / v2 } else { f64::INFINITY };
            goals.push((eta, goal, b));
        };
        for (k, p) in self.shots.iter().enumerate() {
            if !p.dead && !p.is(A8) && hostile(p.owner, team) {
                consider(Goal::Shot(k), p.at(), p.vx, p.vy, p.r);
            }
        }
        for (k, o) in self.bodies.iter().enumerate() {
            if !o.heavy() && o.kind <= 8 {
                consider(Goal::Rock(k), o.at(), o.vx, o.vy, o.r);
            }
        }
        for &t in &self.active {
            let o = &self.pilots[t];
            if hostile(o.team, team) && o.in_play() {
                consider(Goal::Ship(t), o.at(), o.vx, o.vy, 0.0);
            }
        }
        let rank = |g: &Goal| match g {
            Goal::Shot(_) => 0,
            Goal::Rock(_) => 1,
            Goal::Ship(_) => 2,
        };
        goals.sort_by(|a, b| a.0.total_cmp(&b.0).then(rank(&a.1).cmp(&rank(&b.1))).then(a.2.d.total_cmp(&b.2.d)));
        goals.truncate(q.n);
        for n in 0..goals.len() {
            let (_, goal, b) = goals[n];
            self.trace(i, b.a, b.d, if rank(&goal) == 2 { Paint::Shock } else { Paint::Zap }, 1.0);
            match goal {
                Goal::Rock(k) => {
                    if self.rock_hit(k, 24.0) {
                        for (_, later, _) in &mut goals[n + 1..] {
                            if let Goal::Rock(j) = later {
                                *j -= usize::from(*j > k);
                            }
                        }
                    }
                }
                Goal::Ship(t) => self.hit(t, self.source(i, A16), q.d, false, false),
                Goal::Shot(k) => {
                    let p = &mut self.shots[k];
                    p.hp -= if p.is(W1) || q.l >= 4 && p.max >= 3.0 && !p.is(W4) { 2.0 } else { 1.0 };
                    if p.hp <= 0.0 {
                        self.zapped.push(p.serial);
                        self.destroy(k, false);
                    }
                }
            }
        }
    }

    fn flight(&mut self, i: usize) {
        let mut p = self.shots[i];
        let target = self.nearest(p.at(), p.owner, None);
        let aim = target.map(|t| frame(p.at(), self.pilots[t].at()));
        let far = aim.map_or(f64::INFINITY, |a| a.d);
        let visible = target.is_some_and(|t| !self.pilots[t].hidden());
        p.age += DT;
        if p.is(W11) && !p.faded && p.life - p.age <= 5.0 + 1e-8 {
            p.dmg *= 0.5;
            p.faded = true;
        }
        if let Some(mut mine) = p.mine {
            if far < mine.detect {
                self.shots[i] = p;
                return self.explode(i);
            }
            if p.l < 4 || far > 210.0 || !visible || mine.parked {
                mine.chase = false;
                p.stop();
                if far > 210.0 {
                    mine.parked = false;
                }
                p.mine = Some(mine);
                self.shots[i] = p;
                if let Some(o) = self.bodies.iter().position(|o| gap(o.at(), p.at()) < o.r + p.r) {
                    self.rock_hit(o, p.dmg);
                    self.explode(i);
                }
                return;
            }
            mine.chase = true;
            p.mine = Some(mine);
            p.guide = 2.0;
            if let (Some(aim), true) = (aim, p.vx == 0.0 && p.vy == 0.0) {
                (p.vx, p.vy) = (95.0 * cos(aim.a), 95.0 * sin(aim.a));
            }
        }
        let v = dist(p.vx, p.vy);
        if let (Some(aim), true) = (aim, p.guide != 0.0 && visible) {
            let a = atan2(p.vy, p.vx);
            let theta = a + clamp(diff(aim.a - a, TAU), -DT * p.guide, DT * p.guide);
            (p.vx, p.vy) = (v * cos(theta), v * sin(theta));
        }
        p.x = wrap(p.x + p.vx * DT, W);
        p.y = wrap(p.y + p.vy * DT, H);
        if let Some(mine) = &mut p.mine {
            let anchor = at(mine.anchor.0, mine.anchor.1);
            let b = frame(anchor, at(p.x, p.y));
            if b.d >= 250.0 {
                p.x = wrap(anchor.x + 250.0 * b.x / b.d, W);
                p.y = wrap(anchor.y + 250.0 * b.y / b.d, H);
                mine.parked = true;
                mine.chase = false;
                p.stop();
            }
        }
        p.remaining -= v * DT;
        self.shots[i] = p;
        if p.remaining < 0.0 || p.age > p.life || p.split && p.age > 0.24 {
            if p.is(W4) || p.split {
                self.burst(i);
            } else {
                self.shots[i].dead = true;
            }
            return;
        }
        if let Some(o) = self.bodies.iter().position(|o| gap(p.at(), o.at()) < o.r + p.r) {
            self.rock_hit(o, p.dmg);
            if p.is(W4) {
                self.burst(i);
            } else {
                self.destroy(i, false);
            }
            return;
        }
        for k in 0..self.active.len() {
            let t = self.active[k];
            let s = &self.pilots[t];
            if !s.in_play() || !hostile(p.owner, s.team) {
                continue;
            }
            let (dx, dy) = (diff(p.x - s.x, W), diff(p.y - s.y, H));
            if dist(dx, dy) > 35.0 + p.r || !s.touches(dx, dy, p.r) {
                continue;
            }
            let light = match p.id {
                ShotKind::Shard => true,
                ShotKind::Item(id) => matches!(id, W1 | W6 | W7 | W12 | W14),
            };
            if s.shield >= 4 && light {
                let q = &mut self.shots[i];
                (q.owner, q.slot, q.vx, q.vy, q.age) = (s.team, Some(s.slot), -q.vx, -q.vy, 0.0);
                self.pilots[t].block_flash = 0.18;
                return self.ship_effect(Cue::Barrier, t);
            }
            if p.is(A8) {
                if s.immune == 0.0 {
                    let s = &mut self.pilots[t];
                    s.spin = spec(A8, p.l, 100.0).duration;
                    s.immune = s.spin + 5.0;
                    s.reveal = 0.35;
                    if s.shield > 0 {
                        s.cool[A11 as usize] = 0.75;
                    }
                    (s.shield, s.cloak, s.barrier_on) = Default::default();
                    self.cue(t, A8, Cue::Disrupt);
                }
                self.shot_effect(Cue::Spark, &p);
            } else if p.is(W9) {
                return self.explode(i);
            } else {
                self.hit(t, Source::shot(&p), p.dmg, false, false);
            }
            return self.destroy(i, true);
        }
    }

    fn fly(&mut self, k: usize, keys: Keys) {
        let i = self.active[k];
        let target = self.nearest(self.pilots[i].at(), self.pilots[i].team, None);
        let s = &mut self.pilots[i];
        let direction = if s.jump != 0.0 || s.omni {
            0
        } else if s.spin > 0.0 {
            1
        } else {
            i8::from(down(keys, RIGHT)) - i8::from(down(keys, LEFT))
        };
        s.steer(direction);
        s.thrust = if s.omni { s.drive > 0 } else { down(keys, THRUST) && s.jump == 0.0 };
        let (thrust, here, team) = (s.thrust, s.at(), s.team);
        if let (Some(t), false) = (target.map(|t| &self.pilots[t]).filter(|t| !t.hidden()), self.opts.practice) {
            let info = &mut self.intel[team as usize];
            info.top = info.top.max(dist(t.vx, t.vy));
            info.hull = Some(t.hull());
            if thrust && gap(here, t.at()) > 500.0 {
                info.closing += DT;
            }
        }
        let s = &mut self.pilots[i];
        if s.omni && (s.drive != 0 || s.strafe != 0) {
            // A push relative to the ship, which leaves the drift as it is.
            let a = s.angle + atan2(s.strafe.into(), s.drive.into());
            let (x, y) = (cos(a), sin(a));
            let force = s.item(A13).map_or(0.0, |q| q.force);
            let push = force * DT * s.cfg().a * 2.65 * if s.cloak != 0.0 { 0.8 } else { 1.0 };
            let impulse = clamp(s.speed() - s.vx * x - s.vy * y, 0.0, push);
            s.vx += x * impulse;
            s.vy += y * impulse;
        } else if thrust {
            let limit = if self.opts.classic { self.pilots[i].speed() } else { self.pilots[i].well_limit(&self.bodies) };
            let s = &mut self.pilots[i];
            let v = limit.max(dist(s.vx, s.vy));
            let acc = DT * s.cfg().a * 2.65 * if s.cloak != 0.0 { 0.8 } else { 1.0 };
            s.vx += cos(s.angle) * acc;
            s.vy += sin(s.angle) * acc;
            let now = dist(s.vx, s.vy);
            let scale = 1f64.min(v / if now == 0.0 { 1.0 } else { now });
            s.vx *= scale;
            s.vy *= scale;
        }
        let s = &self.pilots[i];
        if let (Some(b), true) = (s.igniter, s.burn > 0.0 && s.shield == 0) {
            self.hit(i, Source { x: b.x, y: b.y, team: b.team, slot: Some(b.slot), ship: None, item: Some(ShotKind::Item(W8)), charge: None }, DT * 6.0 * b.power, true, false);
        }
        if self.pilots[i].hp <= 0.0 {
            return;
        }
        let last = self.pilots[i].last;
        let cloaked = self.pilots[i].cloak != 0.0;
        // Taken out for a moment, because firing changes the ship.
        let gear = std::mem::take(&mut self.pilots[i].fit.gear);
        for q in &gear {
            let s = &self.pilots[i];
            let aim = if self.opts.practice && matches!(q.id, W8 | W13 | W15) { self.nearest(s.at(), team, Some(s.angle)) } else { target };
            let held = down(keys, q.key);
            self.fire_gear(i, aim, q, held, held && !down(last, q.key));
        }
        let s = &mut self.pilots[i];
        s.fit.gear = gear;
        let (time, pull) = (self.time, &mut s.loops[3]);
        let released = *pull > 0.0 && time >= *pull;
        if released {
            *pull = 0.0;
        }
        let uncloaked = cloaked && s.cloak == 0.0;
        if released {
            self.cue(i, A3, Cue::Release);
        }
        if uncloaked {
            self.cue(i, A1, Cue::Uncloak);
        }
        self.seen[team as usize] |= self.pilots[i].shown;
        let s = &mut self.pilots[i];
        s.last = keys;
        if s.ram > 0.0 && s.ram_ready && target.is_some() {
            self.ram(i);
        }
        let mut b = 0;
        while b < self.bodies.len() {
            self.meet(i, b);
            b += 1;
        }
        self.pilots[i].drift(DT);
    }

    fn ram(&mut self, i: usize) {
        let s = &self.pilots[i];
        let (Some(t), Some(&q)) = (self.nearest(s.at(), s.team, Some(s.angle)), s.item(W15)) else { return };
        let o = &self.pilots[t];
        let r = frame(s.at(), o.at());
        let delta = diff(r.a - s.angle, TAU);
        if r.d < q.r + 14.0 && delta.abs() < 0.65 && (sin(delta) * r.d).abs() < 26.0 {
            let (co, si) = (cos(r.a), sin(r.a));
            let closing = (s.vx - o.vx) * co + (s.vy - o.vy) * si;
            let amount = ram_damage(&q, s.vx * co + s.vy * si, closing) * s.cfg().damage;
            self.hit(t, self.source(i, W15), amount, false, q.l >= 4);
            let s = &mut self.pilots[i];
            s.ram_ready = false;
            s.vx -= co * 130.0;
            s.vy -= si * 130.0;
            let o = &mut self.pilots[t];
            let m = o.cfg().m;
            o.vx += co * 100.0 / m;
            o.vy += si * 100.0 / m;
        }
    }

    /// Gravity of one body, and a collision with it.
    fn meet(&mut self, i: usize, b: usize) {
        let b = self.bodies[b];
        let s = &mut self.pilots[i];
        let f = frame(s.at(), b.at());
        let (planet, d) = (b.kind == PLANET, if f.d == 0.0 { 1.0 } else { f.d });
        let mut boosted = false;
        if b.heavy() && f.d > 0.0 {
            let a = b.pull(f.d, DT, self.opts.classic);
            if planet {
                boosted = s.planetary_flight(f, a);
                s.carry(DT);
            } else {
                s.vx += a * f.x / f.d;
                s.vy += a * f.y / f.d;
            }
        }
        if boosted {
            self.effect(Cue::Assist, self.pilots[i].at(), self.pilots[i].team, Some(i));
        }
        let s = &mut self.pilots[i];
        if f.d >= b.r + 36.0 || !s.touches(f.x, f.y, b.r) {
            return;
        }
        if b.heavy() {
            s.assist = 0.0;
            s.wake = 0.0;
            if planet {
                s.locked = true;
            }
        }
        // Bounce off.
        let away = frame(b.at(), s.at());
        let ad = if away.d == 0.0 { 1.0 } else { away.d };
        let (nx, ny) = (away.x / ad, away.y / ad);
        let v = (s.vx - b.vx) * nx + (s.vy - b.vy) * ny;
        if v < 0.0 {
            s.vx -= 1.8 * v * nx;
            s.vy -= 1.8 * v * ny;
        }
        let impact = 0f64.max(-v);
        s.x -= f.x / d * 2.0;
        s.y -= f.y / d * 2.0;
        if impact <= 0.0 {
            return;
        }
        if b.heavy() {
            let kick = 0f64.max(if planet { 122.0 } else { 62.0 } - impact * 0.8);
            s.vx -= f.x * kick / d;
            s.vy -= f.y * kick / d;
            if s.bump <= 0.0 {
                s.bump = 0.32;
                s.hp -= if planet { 1.0 } else { 0.55 } * s.cfg().m * (3.0 + impact * 0.052) * if s.shield > 0 { 0.5 } else { 1.0 };
                s.flash = 0.085;
                let blocked = s.shield > 0;
                if blocked {
                    s.block_flash = 0.18;
                }
                self.ship_effect(if blocked { Cue::Barrier } else { Cue::Hit }, i);
            }
        } else if s.rock_bump <= 0.0 {
            // Deflections spend no weapon protection and never mask planet or moon damage.
            s.rock_bump = 0.32;
            let k = s.zone(atan2(f.y, f.x));
            if s.shield > 0 || s.armor[k] > 0.0 {
                if s.shield == 0 {
                    s.lit[k] = 0.25;
                }
                s.block_flash = 0.18;
                let (team, cue) = (s.team, if s.shield > 0 { Cue::Barrier } else { Cue::Shield });
                self.effect(cue, b.at(), team, None);
            } else {
                s.hp -= 1.0;
                s.flash = 0.085;
                self.ship_effect(Cue::Hit, i);
            }
        }
    }

    fn collide_ships(&mut self) {
        for i in 0..self.active.len() {
            for j in 0..self.active.len() {
                let (ia, ib) = (self.active[i], self.active[j]);
                let (a, b) = (&self.pilots[ia], &self.pilots[ib]);
                if !hostile(a.team, b.team) || b.team <= a.team || !a.in_play() || !b.in_play() || a.dummy || b.dummy {
                    continue;
                }
                let rel = frame(a.at(), b.at());
                if rel.d >= 65.0 || !a.touches(rel.x, rel.y, 14.0) || !b.touches(-rel.x, -rel.y, 14.0) {
                    continue;
                }
                let (ma, mb) = (a.cfg().m, b.cfg().m);
                let c = 1.85 * mb / (ma + mb);
                let f = frame(b.at(), a.at());
                let d = if f.d == 0.0 { 1.0 } else { f.d };
                let (x, y) = (f.x / d, f.y / d);
                let v = (a.vx - b.vx) * x + (a.vy - b.vy) * y;
                if v < 0.0 {
                    let a = &mut self.pilots[ia];
                    a.vx -= c * v * x;
                    a.vy -= c * v * y;
                    let b = &mut self.pilots[ib];
                    b.vx += c * v * x * ma / mb;
                    b.vy += c * v * y * ma / mb;
                }
                if rel.d > 0.0 {
                    let (x, y) = (rel.x / rel.d, rel.y / rel.d);
                    self.pilots[ia].x -= x;
                    self.pilots[ia].y -= y;
                    self.pilots[ib].x += x;
                    self.pilots[ib].y += y;
                }
                if -v > 10.0 {
                    self.ship_effect(Cue::Hit, ia);
                }
            }
        }
    }

    fn spread_waves(&mut self) {
        for i in (0..self.waves.len()).rev() {
            self.waves[i].r += self.waves[i].v * DT;
            let mut w = self.waves[i].clone();
            if w.r < 0.0 {
                continue;
            }
            let center = at(w.x, w.y);
            if std::mem::take(&mut w.waiting) {
                self.events.push(Event { cue: Cue::Fire, x: w.x, y: w.y, team: w.owner, ship: None, item: Some(ShotKind::Item(A7)), charge: None });
            }
            if !w.visual {
                self.repel(&mut w);
                for k in 0..self.active.len() {
                    let t = self.active[k];
                    let s = &self.pilots[t];
                    if s.in_play() && hostile(s.team, w.owner) && !w.struck.contains(&t) && (gap(center, s.at()) - w.r).abs() < 20.0 {
                        self.hit(t, Source { x: w.x, y: w.y, team: w.owner, slot: w.slot, ship: None, item: w.item.map(ShotKind::Item), charge: None }, w.dmg, false, false);
                        w.struck.push(t);
                    }
                }
            }
            if w.r >= w.max {
                self.waves.remove(i);
            } else {
                self.waves[i] = w;
            }
        }
    }

    /// A repulsor wave breaks rocks and weakens shots. Each wave touches a shot once, even if the shot moves with it.
    fn repel(&mut self, w: &mut Wave) {
        let center = at(w.x, w.y);
        let mut k = 0;
        while k < self.bodies.len() {
            let o = self.bodies[k];
            if o.heavy() || (gap(center, o.at()) - w.r).abs() >= o.r + 2.0 || !self.rock_hit(k, o.hp) {
                k += 1;
            }
        }
        for k in 0..self.shots.len() {
            let p = &mut self.shots[k];
            // Heavy shells pass through.
            if p.dead || p.is(W17) || !hostile(p.owner, w.owner) || (gap(center, p.at()) - w.r).abs() >= p.r + 6.0 || w.met.contains(&p.serial) {
                continue;
            }
            w.met.push(p.serial);
            if p.is(W11) {
                if !p.faded && p.life - p.age > 5.0 + 1e-8 {
                    p.faded = true;
                    p.dmg *= 0.5;
                    p.hp = 1f64.max((p.hp * 0.5).ceil());
                    let p = *p;
                    self.shot_effect(Cue::Spark, &p);
                    continue;
                }
                p.hp = 0.0;
            } else {
                p.hp -= 1.0;
            }
            if p.hp <= 0.0 {
                // The fragments of a burst shell are safe from this wave.
                let first = self.serial + 1;
                self.destroy(k, false);
                w.met.extend(first..=self.serial);
            }
        }
    }

    fn collide_shots(&mut self) {
        // New fragments wait for the next step.
        let count = self.shots.len();
        for i in 0..count {
            if self.shots[i].dead {
                continue;
            }
            for j in i + 1..count {
                let (p, q) = (&self.shots[i], &self.shots[j]);
                if q.dead || !hostile(p.owner, q.owner) || p.max == 1.0 && q.max == 1.0 || p.is(A8) || q.is(A8) || gap(p.at(), q.at()) > p.r + q.r {
                    continue;
                }
                if p.is(W2) && q.light() {
                    self.destroy(j, false);
                    continue;
                }
                if q.is(W2) && p.light() {
                    self.destroy(i, false);
                    break;
                }
                let (a, b) = (p.hp, q.hp);
                self.shots[i].hp -= b;
                self.shots[j].hp -= a;
                if self.shots[j].hp <= 0.0 {
                    self.destroy(j, false);
                }
                if self.shots[i].hp <= 0.0 {
                    self.destroy(i, false);
                    break;
                }
            }
        }
        self.shots.retain(|p| !p.dead);
    }

    /// Plays one step. `keys` holds the keys of each side.
    pub fn step(&mut self, keys: &[Keys]) {
        if self.done || !self.need.is_empty() {
            return;
        }
        let input = |team: u8| keys.get(team as usize).copied().unwrap_or(0);
        self.time += DT;
        self.zapped.clear();
        if self.orbital {
            self.orbit(self.time);
        }
        for rock in self.bodies.iter_mut().filter(|b| !b.heavy()) {
            rock.x = wrap(rock.x + rock.vx * DT, W);
            rock.y = wrap(rock.y + rock.vy * DT, H);
        }
        self.lines.retain_mut(|l| {
            l.left -= DT;
            l.left > 0.0
        });
        for &i in &self.active {
            self.pilots[i].hp_before = self.pilots[i].hp;
        }
        for k in 0..self.active.len() {
            let i = self.active[k];
            if self.pilots[i].in_play() {
                self.tick_pilot(i, input(self.pilots[i].team));
            }
        }
        for k in 0..self.active.len() {
            let i = self.active[k];
            let s = &self.pilots[i];
            if s.armed == 3 && !s.scuttled && !s.exited && !self.opts.predict {
                self.self_destruct(i);
            }
        }
        for k in 0..self.active.len() {
            let s = self.ship_mut(k);
            if !s.in_play() {
                continue;
            }
            if s.dummy {
                s.drift(DT);
                continue;
            }
            let keys = input(s.team);
            self.fly(k, keys);
        }
        self.collide_ships();
        self.spread_waves();
        for i in 0..self.shots.len() {
            if !self.shots[i].dead {
                self.flight(i);
            }
        }
        self.collide_shots();
        for &i in &self.active {
            let s = &mut self.pilots[i];
            let loss = s.hp_before - s.hp;
            if loss > 0.0 {
                s.trail_hp = s.trail_hp.max(s.hp_before);
                s.trail_until = self.time + 0.7;
                if loss > 0.2 * s.cfg().hp {
                    s.major_flash = 0.27;
                }
            } else if s.trail_until > 0.0 && self.time >= s.trail_until {
                s.trail_hp = s.hp;
            }
        }
        if self.opts.practice {
            self.tidy_range();
        } else {
            self.judge();
        }
    }

    fn tidy_range(&mut self) {
        for k in 0..self.active.len() {
            let i = self.active[k];
            let (opts, time) = (self.opts, self.time);
            let s = &mut self.pilots[i];
            if s.team == 0 && opts.invincible && !s.scuttled {
                s.hp = s.cfg().hp;
            }
            if s.team == 0 && opts.infinite && s.lock_ticks == 0 {
                s.energy = s.cfg().bat;
            }
            if s.hp <= 0.0 && !s.down {
                s.down = true;
                s.respawn_at = time + 1.6;
                self.destroyed += u32::from(s.team > 0);
                self.ship_effect(Cue::Kill, i);
            }
            if self.pilots[i].down && opts.respawn && time >= self.pilots[i].respawn_at {
                let mut p = self.spot();
                for _ in 0..60 {
                    if self.clear(p) && !self.ships().any(|t| t.hp > 0.0 && gap(t.at(), p) < 380.0) {
                        break;
                    }
                    p = self.spot();
                }
                let s = &mut self.pilots[i];
                *s = Pilot {
                    x: p.x, y: p.y, vx: if s.moving { 74.0 } else { 0.0 }, dummy: s.dummy, moving: s.moving, invincible: s.invincible, loops: s.loops, hiss: s.hiss,
                    block_flash: s.block_flash, break_flash: s.break_flash, major_flash: s.major_flash, trail_hp: s.trail_hp,
                    trail_until: s.trail_until, jets_on: s.jets_on,
                    ram_ready: s.ram_ready, igniter: s.igniter, ..Pilot::new(&s.build, s.team, 0)
                };
            }
        }
    }

    fn judge(&mut self) {
        // Exactly 360 further steps count, including damage on the last one.
        let running = self.after.is_some();
        for k in 0..self.active.len() {
            let i = self.active[k];
            let time = self.time;
            let s = &mut self.pilots[i];
            if s.hp <= 0.0 && !s.down {
                s.down = true;
                s.jump = 0.0;
                let (team, hull, by, scuttled) = (s.team, s.hull(), s.kill_slot, s.scuttled);
                self.ship_effect(Cue::Kill, i);
                let foe = 1 - team as usize;
                let killer = by.and_then(|slot| *self.teams[foe].get(slot as usize)?).unwrap_or(self.active[foe]);
                self.pilots[killer].build.kills += u32::from(!scuttled);
                self.losses.push(Loss { team, hull, at: time });
                if self.after.is_none() {
                    self.after = Some(AFTERMATH);
                    self.ship_effect(Cue::Aftermath, i);
                }
            } else if s.in_play() && s.jump != 0.0 && s.jump < 1e-6 {
                s.exited = true;
                s.jump = 0.0;
                self.ship_effect(Cue::Warp, i);
            }
        }
        if let Some(left) = self.after {
            if !running {
                return;
            }
            if left > 1 {
                self.after = Some(left - 1);
                return;
            }
            self.after = None;
            let lost: Vec<u8> = (0..2).filter(|&i| self.ship(i).hp <= 0.0 && self.reserves(i).next().is_none()).map(|i| i as u8).collect();
            if !lost.is_empty() {
                self.done = true;
                self.winner = if lost.len() == 2 { None } else { Some(1 - lost[0]) };
                return;
            }
        }
        self.need = self.ships().filter(|s| s.down || s.exited).map(|s| s.team).collect();
    }

    /// Call between steps. Events that are still waiting are not included, so handle them first.
    pub fn save(&self) -> Vec<u8> {
        crate::encode(self)
    }
    pub fn load(bytes: &[u8]) -> Option<Game> {
        let mut g: Game = crate::decode(bytes)?;
        for p in &mut g.pilots {
            p.fit = Fit::of(&p.build);
        }
        Some(g)
    }

    /// For predicting an online duel: goes on from what the server told this player instead of a full save.
    pub fn follow(&mut self, time: f64, moon_spin: f64, bodies: Vec<Body>, shots: Vec<Shot>, waves: Vec<Wave>) {
        self.time = time;
        self.need.clear();
        self.after = None;
        self.done = false;
        self.orbital = false;
        if let Some(m) = bodies.iter().find(|b| b.kind == MOON && b.heavy()) {
            self.orbital = true;
            self.moon_spin = moon_spin;
            self.moon_angle = atan2(m.y - CENTER.y, m.x - CENTER.x) - time * moon_spin;
        }
        self.bodies = bodies;
        self.shots = shots;
        for (i, p) in self.shots.iter_mut().enumerate() {
            p.serial = i as u32 + 1;
        }
        self.serial = self.shots.len() as u32;
        self.waves = waves;
        self.lines.clear();
        self.events.clear();
    }
}
const CENTER: Point = at(W / 2.0, H / 2.0);
/// Items that go on while their key is held.
const LOOPS: [Item; 4] = [W3, W8, W13, A3];

/// Damage of the battering ram. Only the attacker's own speed toward the target counts for a full strike, so flying into
/// a ram that stands still does little.
pub fn ram_damage(q: &Spec, approach: f64, closing: f64) -> f64 {
    let floor = if q.l >= 3 { 3.0 } else { 2.0 };
    let hard = q.d + 0f64.max(closing) * if q.l >= 4 { 0.14 } else { 0.09 };
    let u = clamp(approach / 200.0, 0.0, 1.0);
    floor + (hard - floor) * u * u * (3.0 - 2.0 * u)
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Danger {
    pub kind: u8,
    pub time: f64,
}

/// Whether a ship will hit the planet or moon within 2.5 seconds if it drifts. Uses the same gravity, boost and rotating
/// moon as flight, but no controls, enemy fire, tractor beams or rocks.
pub fn forecast(ship: &Pilot, bodies: &[Body], moon_spin: f64, classic: bool) -> Option<Danger> {
    const STEP: f64 = 1.0 / 60.0;
    let planet = *bodies.iter().find(|b| b.heavy())?;
    let mut moon = bodies.iter().filter(|b| b.heavy()).nth(1).copied();
    if !ship.in_play() {
        return None;
    }
    let mut s = Pilot { fit: Fit { cfg: ship.fit.cfg, gear: Vec::new() }, brain: None, ..ship.clone() };
    let start = moon.map_or(0.0, |m| atan2(m.y - planet.y, m.x - planet.x));
    for j in 0..=150 {
        let time = f64::from(j) * STEP;
        if let Some(m) = &mut moon {
            let a = start + time * moon_spin;
            m.x = planet.x + MOON_ORBIT * cos(a);
            m.y = planet.y + MOON_ORBIT * sin(a);
        }
        for (k, b) in [Some(planet), moon].into_iter().flatten().enumerate() {
            let f = frame(s.at(), b.at());
            if f.d <= b.r + 38.0 && s.touches(f.x, f.y, b.r) {
                return Some(Danger { kind: b.kind, time });
            }
            let pull = b.pull(f.d, STEP, classic);
            if k == 0 {
                s.planetary_flight(f, pull);
                s.carry(STEP);
            } else {
                s.vx += pull * f.x / f.d;
                s.vy += pull * f.y / f.d;
            }
        }
        s.drift(STEP);
    }
    None
}
