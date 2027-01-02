//! Online duels. The server owns the match, and this file shows it with the screens of the local game, where side 0 is
//! always you. The server may have seated you on the other side.
//!
//! A fight has three parts here. `sight` is the latest news from the server, always a little old. `sim` is the same
//! simulation that the server runs. It starts from that news and repeats the keys sent since then, so your own ship and
//! shots react at once. `Ui::game` is what the drawing code shows: positions from the simulation, but HP, hits, shields
//! and destroyed ships from the server.
use crate::app::{character, Mode, Screen, Ui, ACTIONS};
use crate::canvas::{rgb, rgba};
use crate::draw::*;
use crate::effects::Effect;
use crate::wreck::Wreck;
use crate::feedback::Journal;
use crate::module_bindings::{Ending, Phase};
use crate::net::{Link, Mine, News, Request, Status};
#[cfg(feature = "measure")]
use crate::measure;
use crate::platform;
use crate::stall::{Beat, Stall};
use serde_json::{json, Value};
use shared::catalog::{spec, Item, Item::*};
use shared::combat::{Body, Cue, Game, Igniter, Keys, Line, Loss, Mine as Mined, Options, Paint, Pilot, Shot, ShotKind, Wave};
use shared::combat::{LEFT, MOON, MOON_GRAVITY, PLANET, PLANET_GRAVITY, RIGHT, THRUST};
use shared::edits::{fleet_edits, Edit};
use shared::fleet::{Fleet, Ship, TIE};
use shared::math::{at, clamp, diff, dist, frame, wrap, DT, H, TAU, W};
use shared::sight::{Foe, OwnShip};
use shared::MAX_LEAD;
use std::collections::{BTreeMap, HashMap, HashSet};
use std::rc::Rc;

/// "On screen" shows the connection during a fight.
pub const DEBUG_NAMES: [&str; 2] = ["OFF", "ON SCREEN"];
const CODE_LETTERS: &str = "23456789ABCDEFGHJKMNPQRSTUVWXYZ";
const CODE_LENGTH: usize = 5;
const NAME_LENGTH: usize = 14;
/// The local server, unless the build names another one.
const SERVER: &str = match option_env!("SS_SERVER") {
    Some(server) => server,
    None => "http://127.0.0.1:3100",
};
const DATABASE: &str = "star-skirmishers-rust";
/// How long an enemy shot may take to catch up with its true place, in seconds.
const CATCH_UP: f64 = 0.25;
/// How many steps before their time keys should reach the server, if it plays `every` steps at once: enough for keys that
/// have to wait for the rest of their batch, and for a picture that comes a little late.
fn spare(every: u32) -> f64 {
    f64::from(every * 2)
}
/// Seconds that a player may be away before the match is lost.
const PATIENCE: f64 = 30.0;

/// What to do once the server has answered.
#[derive(Clone, Copy, Debug)]
pub enum Ask {
    Nothing,
    /// Shows the wait screen, unless this screen has been left meanwhile.
    Wait(Screen),
    Rethink,
    /// Keys sent at this time. They do not keep the player from doing something else.
    Keys(f64),
    Goodbye,
}

/// How far the picture still is from the simulation.
#[derive(Clone, Copy, Debug, Default)]
struct Slip {
    x: f64,
    y: f64,
    angle: f64,
}
/// The way from where an enemy shot is shown first to where it is.
struct Path {
    x: f64,
    y: f64,
    step: u32,
    time: f64,
}

/// The HP that the player's ship just lost, which its bar still shows in white. The prediction does not know about hits, so
/// this follows the server's HP. The times are those of the simulation.
#[derive(Clone, Copy, Debug)]
struct Hurt {
    from: f64,
    until: f64,
    major: f64,
}

/// One fight, from the first news of it to the last.
struct Fight {
    sim: Game,
    sight: Rc<News>,
    /// The news that the simulation has started from.
    played: Option<Rc<News>>,
    unseen: Vec<Rc<News>>,
    /// How far the server's clock is ahead of this one, in seconds.
    lead: f64,
    /// The step that was due when the server's clock stood at zero.
    zero: f64,
    /// The next step to send keys for.
    step: Option<u32>,
    /// The step the simulation has reached, and up to which its sounds were played.
    now: u32,
    heard: u32,
    keys: BTreeMap<u32, Keys>,
    mask: Keys,
    foe_keys: Keys,
    batch: Vec<u16>,
    shown: [Option<Slip>; 2],
    slip: [Slip; 2],
    paths: HashMap<(u8, i64, u32), Path>,
    blown: HashSet<(u8, u64)>,
    hurt: Option<Hurt>,
    /// When the flashes for a held shield sector or barrier and for a lost sector end.
    block: f64,
    crack: f64,
    /// The keys have been the same since then.
    steady: (Keys, f64),
    /// The next news comes after a stall.
    skipped: bool,
}

pub struct Online {
    link: Option<Link<Ask>>,
    status: Status,
    error: String,
    busy: bool,
    /// Tells apart the parts of a match, to change the screen only when one ends.
    key: String,
    seat: u8,
    pub names: [String; 2],
    code: String,
    forfeit_at: Option<f64>,
    result: Option<(Option<u8>, Option<Ending>)>,
    fight: Option<Fight>,
    /// While the server's news is missing or old.
    stall: Option<Stall<News>>,
    /// The usual time from sending keys to the answer, in seconds. Zero is not known yet.
    delay: f64,
    measured: bool,
    /// How many steps before their time keys should arrive now, which is more after some came too late.
    margin: f64,
    /// How many steps the server plays at once. Keys are sent in batches of the same size.
    every: u32,
    /// Text being typed.
    entry: String,
    pub debug: u8,
    /// When news was last written to the log.
    noted: f64,
    failures: HashMap<&'static str, f64>,
    failed: Option<(f64, &'static str)>,
    /// When news arrived, and whether the server had played the keys that were sent.
    #[cfg(feature = "measure")]
    pub measured_news: Vec<(f64, bool)>,
}
impl Online {
    pub fn new() -> Online {
        let debug = platform::load("ss11-debug").and_then(|t| t.parse().ok()).unwrap_or(0);
        Online {
            link: None, status: Status::Off, error: String::new(), busy: false, key: String::new(), seat: 0, names: Default::default(),
            code: String::new(), forfeit_at: None, result: None, fight: None, stall: None, delay: 0.0, measured: false, margin: spare(4), every: 4, entry: String::new(),
            debug: if debug > 0 { 1 } else { 0 }, noted: 0.0, failures: HashMap::new(), failed: None,
            #[cfg(feature = "measure")]
            measured_news: Vec::new(),
        }
    }
    pub fn seat(&self) -> u8 {
        self.seat
    }
    fn mirror(&self, side: u8) -> u8 {
        side ^ self.seat
    }
    /// For tests.
    pub fn state(&self) -> Value {
        let failed: Vec<_> = self.failures.keys().collect();
        let fight = self.fight.as_ref().map(|f| {
            let slip = dist(f.slip[0].x, f.slip[0].y);
            json!({ "step": f.step, "server": f.sight.step, "slip": slip, "need": f.sight.sight.need })
        });
        json!({
            "status": format!("{:?}", self.status), "code": self.code, "error": self.error, "key": self.key, "seat": self.seat, "names": self.names,
            "stall": self.stall.as_ref().map(|s| platform::now() - s.since), "delay": self.delay, "margin": self.margin, "failed": failed, "fight": fight,
        })
    }
    #[cfg(feature = "measure")]
    pub fn status(&self) -> Status {
        self.status
    }
    #[cfg(feature = "measure")]
    pub fn room_code(&self) -> String {
        self.code.clone()
    }
    #[cfg(feature = "measure")]
    pub fn margin(&self) -> f64 {
        self.margin
    }
    #[cfg(feature = "measure")]
    pub fn delay(&self) -> f64 {
        self.delay
    }
    #[cfg(feature = "measure")]
    pub fn sees_foe(&self) -> bool {
        self.fight.as_ref().is_some_and(|f| matches!(f.sight.sight.foe, Foe::Visible(_)))
    }
    /// Lets the keys keep pace with the server, which plays and tells this many times a second.
    fn follow_rate(&mut self, updates: u32) {
        let every = (120 / updates.max(1)).clamp(1, 12);
        if every != self.every {
            (self.every, self.margin) = (every, spare(every));
        }
    }
    fn beat(&self, n: &News) -> Beat {
        let need = &n.sight.need;
        Beat {
            sent: n.sent, heard: n.heard, before: n.before, starts: n.sent + n.countdown.max(0.0), waits_for_me: need.contains(&self.seat),
            waits_for_foe: need.contains(&self.mirror(1)),
        }
    }
    fn needs(&self, side: u8) -> bool {
        self.fight.as_ref().is_some_and(|f| f.sight.sight.need.contains(&self.mirror(side)))
    }
}

pub fn server() -> (String, String) {
    (platform::option("server").unwrap_or(SERVER.into()), platform::option("db").unwrap_or(DATABASE.into()))
}
// One player per tab, so two windows on the same computer can play each other. A reload keeps the player. Servers do not
// accept each other's players.
pub fn token_key() -> String {
    format!("ss11-online-player{}", server().0)
}
fn saved_name() -> String {
    platform::load("ss11-pilot").and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default()
}

/// A snapshot can only be late, never early, so the largest difference between the clocks is the best one. A held-up
/// connection must not look like a slower server, or keys would be sent for the wrong steps. The value sinks slowly, in
/// case the connection has become slower for good.
fn server_lead(lead: Option<f64>, seen: f64, since: f64) -> f64 {
    lead.map_or(seen, |lead| seen.max(lead - since.min(1.0) * 0.01))
}
/// The step to send keys for next: normally the same one, but moved when it is far from the aim, and never too far past
/// the last news.
fn key_step(step: Option<u32>, aim: f64, last: u32) -> u32 {
    let step = step.filter(|s| (aim - f64::from(*s)).abs() <= 30.0).unwrap_or(last.max(aim.round().max(0.0) as u32));
    step.min(last + MAX_LEAD)
}
fn loss_key(l: &Loss) -> (u8, u64) {
    (l.team, l.at.to_bits())
}
/// What the player hears at once. The server's report of the same thing is skipped.
fn instant(cue: Cue) -> bool {
    use Cue::*;
    matches!(cue, Fire | Windup | Charged | Full | Release | Uncloak | Assist | Warp | Reload | Denied)
}
fn wide(all: [f32; 4]) -> [f64; 4] {
    all.map(f64::from)
}

/// The simulated copy of the player's own ship. It cannot be destroyed, because only the server decides that.
fn fly_on(s: &mut Pilot, me: &OwnShip) {
    let old = me.clone();
    for (i, q) in s.fit.gear.iter().enumerate() {
        s.cool[q.id as usize] = old.cool.get(i).copied().unwrap_or(0.0).into();
    }
    (s.x, s.y, s.vx, s.vy, s.angle) = (old.x.into(), old.y.into(), old.vx.into(), old.vy.into(), old.angle.into());
    (s.energy, s.armor, s.lit) = (old.energy.into(), wide(old.armor), wide(old.lit));
    (s.thrust, s.steer_dir, s.steer_time) = (old.thrust, old.steer_dir, old.steer_time.into());
    (s.approach, s.locked, s.assist, s.gain, s.wake) = (old.approach, old.locked, old.assist.into(), old.gain.into(), old.wake.into());
    (s.hold, s.rest, s.turret, s.jump) = (old.hold.into(), old.rest.into(), old.turret.into(), old.jump.into());
    (s.ram, s.guard, s.charge) = (old.ram.into(), old.guard.into(), old.charge.into());
    (s.cloak, s.reveal, s.shield, s.barrier_on) = (old.cloak.into(), old.reveal.into(), old.shield, old.barrier_on);
    (s.spin, s.silent, s.burn) = (old.spin.into(), old.silent.into(), old.burn.into());
    (s.immune, s.armed, s.lock_ticks, s.boost_ticks, s.boost) = (old.immune.into(), old.armed, old.lock_ticks, old.boost_ticks, old.boost.into());
    (s.rock_bump, s.bump, s.flash) = (old.rock_bump.into(), old.bump.into(), old.flash.into());
    (s.last, s.ram_ready, s.igniter) = (old.keys, false, Some(Igniter { x: 0.0, y: 0.0, team: 1, slot: 0, power: 0.0 }));
    (s.hp, s.invincible, s.down) = (1e6, true, false);
    s.exited = old.exited || old.hp <= 0.0;
    // The news holds rounded numbers, but a supercharge needs a battery that is really full.
    if s.energy > s.cfg().bat - 1e-4 {
        s.energy = s.cfg().bat;
    }
}

/// The enemy ship as far as it is known.
fn known_foe(foe: &Foe, fac: u8, last: Option<Pilot>) -> Pilot {
    let ship = |id: u8, name: &str, levels: &[(Item, u8)], w: Vec<Item>| {
        let mut b = Ship { id, fac: Some(fac), name: name.into(), w, ..Ship::default() };
        for (item, l) in levels {
            b.levels[*item] = *l;
        }
        Pilot::new(&b, 1, 0)
    };
    match foe {
        Foe::Destroyed | Foe::Escaped => last.unwrap_or_else(|| ship(0, "", &[], vec![])),
        Foe::Cloaked => Pilot { cloak: 1.0, ..ship(last.map_or(0, |s| s.hull()), "", &[(A1, 4)], vec![]) },
        Foe::Flicker { hull, x, y, angle } => {
            Pilot { x: (*x).into(), y: (*y).into(), angle: (*angle).into(), cloak: 1.0, ..ship(*hull, "", &[(A1, 1)], vec![]) }
        }
        Foe::Visible(v) => {
            let mut s = ship(v.hull, &v.name, &[(S1, v.engine), (A13, v.jets)], if v.turret.is_some() { vec![W6] } else { vec![] });
            let base = s.fit.cfg.base;
            s.fit.gear = shared::catalog::ALL.into_iter().filter(|i| v.used & i.bit() != 0).map(|i| spec(i, 1, base)).collect();
            if let Some(q) = s.fit.gear.iter_mut().find(|q| q.id == W15) {
                q.r = v.reach.into();
            }
            (s.x, s.y, s.vx, s.vy, s.angle) = (v.x.into(), v.y.into(), v.vx.into(), v.vy.into(), v.angle.into());
            (s.steer_dir, s.steer_time) = (v.steer_dir, v.steer_time.into());
            (s.thrust, s.wake, s.jump, s.charge, s.ram) = (v.thrust, v.wake.into(), v.jump.into(), v.charge.into(), v.ram.into());
            (s.shield, s.guard, s.burn, s.flash) = (v.shield.into(), f64::from(v.guard), f64::from(v.burn), f64::from(v.flash));
            (s.omni, s.drive, s.strafe, s.spin) = (v.omni, v.drive, v.strafe, f64::from(v.jammed));
            (s.turret, s.shown) = (v.turret.unwrap_or(0.0).into(), v.used);
            // The server sends a stage of damage, not the HP. Any value within the stage draws the same smoke.
            s.hp = s.cfg().hp * [1.0, 0.7, 0.4, 0.2, 0.05][usize::from(v.damage).min(4)];
            s.armor = [2.0; 4];
            for l in &v.lit {
                let k = usize::from(l.sector).min(3);
                s.lit[k] = l.glow.into();
                if l.weak {
                    s.armor[k] = 1.0;
                }
            }
            s
        }
    }
}

/// The enemy ship for the simulation, and the keys that let it go on turning and thrusting as it does.
fn flying_foe(mut foe: Pilot, visible: bool) -> (Pilot, Keys) {
    let turning = if visible { foe.steer_dir } else { 0 };
    let keys = u32::from(visible && foe.thrust) << THRUST | u32::from(turning < 0) << LEFT | u32::from(turning > 0) << RIGHT;
    foe.fit.gear.clear();
    (foe.hp, foe.invincible, foe.down, foe.burn, foe.spin) = (1e6, true, false, 0.0, 0.0);
    foe.exited = !visible;
    (foe, keys)
}

impl Fight {
    fn new(sight: Rc<News>, mine: &Mine, foe: u8) -> Fight {
        let dummy = Fleet { ships: vec![Some(Ship { fac: Some(foe), ..Ship::default() })], ..Fleet::default() };
        let slot = usize::from(sight.sight.me.slot);
        let sim = Game::new(&[&mine.base, &dummy], &[slot, 0], 1, Options { predict: true, ..Options::default() });
        let blown = sight.sight.losses.iter().map(loss_key).collect();
        Fight {
            sim, played: None, unseen: Vec::new(), lead: 0.0, zero: 0.0, step: None, now: sight.step, heard: sight.step, keys: BTreeMap::new(),
            mask: 0, foe_keys: 0, batch: Vec::new(), shown: [None; 2], slip: [Slip::default(); 2], paths: HashMap::new(), blown,
            hurt: None, block: 0.0, crack: 0.0,
            steady: (0, 0.0), skipped: false, sight,
        }
    }

    /// Lets the next news stand for itself: no gliding, no keys to compare with, and no explosions from long ago.
    fn skip(&mut self) {
        self.keys.clear();
        self.batch.clear();
        self.unseen.clear();
        self.shown = [None; 2];
        // The prediction had run on into the silence. It starts again at the news.
        (self.step, self.now, self.heard) = (None, 0, 0);
        self.skipped = true;
    }
    fn play_keys(&mut self, step: u32, journal: &mut Journal) {
        if self.keys.get(&step.wrapping_sub(1)).copied().unwrap_or(0) != self.mask {
            journal.note("step", json!([step, self.mask]));
        }
        self.keys.insert(step, self.mask);
        self.batch.push(self.mask as u16);
        self.step = Some(step + 1);
    }

    fn simulate(&mut self, to: u32) -> Vec<Effect> {
        let mut news = Vec::new();
        while self.now < to {
            self.sim.need.clear();
            let keys = self.keys.get(&self.now).copied().unwrap_or(self.mask);
            self.sim.step(&[keys, self.foe_keys]);
            if self.now >= self.heard {
                self.heard = self.now + 1;
                let own = self.sim.active[0];
                if !self.sim.pilots[own].exited {
                    news.extend(self.sim.events.iter().filter(|e| e.ship == Some(own) && instant(e.cue)).map(|e| Effect::of(e, &self.sim)));
                }
            }
            self.sim.events.clear();
            self.now += 1;
        }
        news
    }

    /// Enemy shots become known a little after they were fired, and by then the simulation has them well on their way.
    /// This draws such a shot from the muzzle, a little faster than it really is, until it has caught up. Only the
    /// picture changes: the server decides what is hit, and a shot has caught up before it can reach you.
    fn shots(&mut self, me: &Pilot, foe: &Pilot) -> Vec<Shot> {
        let visible = matches!(self.sight.sight.foe, Foe::Visible(_));
        let now = self.now;
        self.paths.retain(|_, p| now.saturating_sub(p.step) <= 600);
        let mut count: HashMap<(u8, i64), u32> = HashMap::new();
        let mut all = self.sim.shots.clone();
        for p in all.iter_mut().filter(|p| p.owner != 0) {
            // The simulation makes new shots for every snapshot. The step it was fired in tells which one this is.
            let kind = if let ShotKind::Item(i) = p.id { i as u8 } else { u8::MAX };
            let birth = i64::from(now) - (p.age / DT).round() as i64;
            let n = count.entry((kind, birth)).or_default();
            *n += 1;
            let path = self.paths.entry((kind, birth, *n)).or_insert_with(|| {
                let mut path = Path { x: 0.0, y: 0.0, step: now, time: 0.0 };
                let v = dist(p.vx, p.vy);
                if visible && v > 50.0 && p.age < 0.6 {
                    let closing = dist(p.vx - me.vx, p.vy - me.vy);
                    let reach = (frame(me.at(), p.at()).d - 45.0) / if closing == 0.0 { 1.0 } else { closing };
                    // The enemy ship has moved on as well since it fired. Fragments start where their shell burst.
                    let mut start = at(p.x - p.vx * p.age, p.y - p.vy * p.age);
                    if p.id != ShotKind::Shard {
                        start = at(start.x + foe.vx * p.age, start.y + foe.vy * p.age);
                        if frame(foe.at(), start).d > 60.0 {
                            start = at(foe.x + 26.0 * p.vx / v, foe.y + 26.0 * p.vy / v);
                        }
                    }
                    (path.x, path.y, path.time) = (diff(start.x - p.x, W), diff(start.y - p.y, H), clamp(reach * 0.8, 0.0, CATCH_UP));
                }
                path
            });
            let left = if path.time > 0.0 { 1.0 - f64::from(now.saturating_sub(path.step)) * DT / path.time } else { 0.0 };
            if left > 0.0 {
                (p.x, p.y) = (wrap(p.x + path.x * left, W), wrap(p.y + path.y * left, H));
            }
        }
        all
    }
}

impl Ui {
    // The log

    /// Checks something that must always be true. It only logs, at most once a second for each rule, and never stops the
    /// fight.
    fn ensure(&mut self, ok: bool, rule: &'static str, details: impl FnOnce() -> String) {
        let now = platform::now();
        if ok || self.online.failures.get(rule).is_some_and(|t| now - t < 1.0) {
            return;
        }
        self.online.failures.insert(rule, now);
        self.online.failed = Some((now, rule));
        let details = details();
        self.log_event(&["CHECK FAILED", rule, &details]);
        log::warn!("check failed: {rule} ({details})");
    }
    pub fn next_debug(&mut self) {
        self.online.debug = 1 - self.online.debug;
        platform::store("ss11-debug", &self.online.debug.to_string());
    }

    // The connection

    pub fn open_online(&mut self) {
        self.mode = Mode::Online;
        self.solo = true;
        self.rounds = 5;
        self.online.error.clear();
        self.online.key.clear();
        self.go(Screen::Online);
        if self.online.link.is_none() {
            self.connect();
        }
    }
    fn connect(&mut self) {
        self.close_online();
        let (uri, database) = server();
        self.online.status = Status::Connecting;
        self.online.error.clear();
        self.online.link = Some(Link::connect(&uri, &database, platform::load_tab(&token_key())));
    }
    pub fn close_online(&mut self) {
        let o = &mut self.online;
        o.status = Status::Off;
        o.busy = false;
        o.key.clear();
        o.fight = None;
        o.stall = None;
        if let Some(link) = o.link.take() {
            link.close();
        }
    }
    /// Asks the server for something. Its refusals are written for players, so they can be shown as they are.
    fn ask(&mut self, request: Request, then: Ask) {
        if self.online.busy || self.online.status != Status::Ready {
            return;
        }
        if let Some(link) = &self.online.link {
            self.online.busy = true;
            self.online.error.clear();
            link.send(request, then);
        }
    }

    /// Works through everything that has arrived since the last picture.
    pub fn poll_online(&mut self) {
        let Some(link) = &self.online.link else { return };
        let mail = link.mail();
        if mail.status == Status::Lost && self.online.status == Status::Ready {
            self.log_lost();
        }
        self.online.status = mail.status;
        if let Some(token) = mail.token {
            platform::store_tab(&token_key(), &token);
        }
        if mail.status == Status::Failed {
            self.online.link = None;
            self.online.busy = false;
            if !self.online.key.is_empty() {
                self.online.key.clear();
                self.online.fight = None;
                self.go(Screen::Online);
            }
            return;
        }
        let news = self.hold_back(if mail.changed { mail.news } else { Vec::new() });
        if mail.changed || !news.is_empty() {
            self.sync(news);
        }
        if self.online.fight.is_none() {
            self.end_stall("fight over");
        }
        for answer in mail.answers {
            match (answer.about, answer.result) {
                (Ask::Keys(sent), Ok(())) => self.measure(answer.at - sent),
                (Ask::Keys(_), Err(e)) => self.log_event(&["keys refused", cut(&e, 80)]),
                (Ask::Goodbye, _) => {}
                (_, Err(e)) => {
                    self.online.busy = false;
                    let text = e.to_uppercase();
                    self.online.error = cut(&text, 70).into();
                    self.sound.beep(180.0, 90.0, 0.2, 0.05);
                }
                (then, Ok(())) => {
                    self.online.busy = false;
                    match then {
                        Ask::Wait(from) if self.screen == from => self.go(Screen::Waiting),
                        Ask::Rethink => self.rethink(),
                        _ => {}
                    }
                }
            }
        }
    }
    /// Notices when news is missing. From then on, old news is held back until the fight can go on with the latest one.
    fn hold_back(&mut self, news: Vec<News>) -> Vec<News> {
        let now = platform::now();
        let Some(f) = &self.online.fight else { return news };
        let (lead, mut latest) = (f.lead, self.online.beat(&f.sight));
        let mut ready = Vec::new();
        for n in news {
            let beat = self.online.beat(&n);
            // Nobody looks at the news while the window is hidden, and some of it is dropped then.
            latest.heard = latest.heard.max(beat.before);
            if self.online.stall.is_none() {
                self.begin_stall(&latest, lead, n.heard);
            }
            latest = beat;
            let Some(stall) = &mut self.online.stall else {
                ready.push(n);
                continue;
            };
            if let Some(n) = stall.hear(beat, lead, n) {
                ready = vec![n];
                self.jump_ahead();
            }
        }
        if self.online.stall.is_none() {
            self.begin_stall(&latest, lead, now);
        }
        let closed = self.online.status == Status::Lost;
        let logging = self.feedback.journal.on;
        if let Some(stall) = &mut self.online.stall {
            if logging {
                stall.investigate(now, closed, &server().0);
            }
            if let Some(n) = stall.look(lead, now) {
                ready = vec![n];
                self.jump_ahead();
            }
        }
        ready
    }
    fn begin_stall(&mut self, latest: &Beat, lead: f64, now: f64) {
        if let Some(since) = Stall::<News>::silence(latest, lead, now) {
            let step = self.online.fight.as_ref().map_or(0, |f| f.sight.step);
            self.log_stall(json!(["began", step]));
            self.online.stall = Some(Stall::new(since, platform::now()));
        }
    }
    pub fn end_stall(&mut self, ending: &str) {
        if let Some(s) = self.online.stall.take() {
            self.log_stall(s.summary(platform::now(), ending));
        }
    }
    /// Forgets what happened before and during a stall, so that the picture goes straight to the news that follows.
    fn jump_ahead(&mut self) {
        self.end_stall("caught up");
        if let Some(f) = &mut self.online.fight {
            f.skip();
        }
    }
    fn measure(&mut self, took: f64) {
        self.log_round_trip(took);
        // Like the server's clock: a delay in passing says little about the usual one.
        let (took, usual) = (took.min(0.5), self.online.delay);
        if usual == 0.0 {
            self.online.measured = true;
            self.online.delay = took;
        } else {
            self.online.delay += (took - usual) * if took < usual { 0.2 } else { 0.01 };
        }
    }

    /// Shows what the server says about the match.
    fn sync(&mut self, news: Vec<News>) {
        let Some(link) = &self.online.link else { return };
        let (room, seats, mine) = (link.room(), link.seats(), link.fleet());
        if let Some(updates) = link.updates() {
            self.online.follow_rate(updates);
        }
        let me = seats.iter().find(|s| s.me);
        let (Some(room), Some(me)) = (room, me) else {
            // The server removed this player, most likely after 30 seconds without a connection.
            if !self.online.key.is_empty() {
                self.online.key.clear();
                self.online.fight = None;
                self.online.error = "YOU WERE AWAY FOR TOO LONG. THE MATCH IS OVER.".into();
                self.go(Screen::Online);
            }
            return;
        };
        let foe = seats.iter().find(|s| !s.me);
        let o = &mut self.online;
        o.seat = me.side;
        o.names[0].clone_from(&me.name);
        if let Some(name) = foe.map(|f| &f.name).filter(|n| !n.is_empty()) {
            o.names[1].clone_from(name);
        }
        o.code.clone_from(&room.code);
        let away = foe.is_some_and(|f| f.away_until.is_some());
        o.forfeit_at = away.then(|| o.forfeit_at.unwrap_or(self.clock + PATIENCE));
        self.record = room.history.iter().map(|w| if *w == TIE { TIE } else { o.mirror(*w) }).collect();
        if room.phase != Phase::Lobby {
            self.faction = [me.faction.unwrap_or(0), foe.and_then(|f| f.faction).unwrap_or(self.faction[1])];
        }
        let mut part = "";
        if room.phase == Phase::Fight {
            let Some(mine) = &mine else { return };
            for row in news {
                self.see(row, mine);
            }
            if self.online.fight.is_none() {
                if let Some(row) = self.online.link.as_ref().and_then(Link::latest) {
                    self.see(row, mine);
                }
            }
            if self.online.fight.is_none() {
                return;
            }
            part = if self.online.needs(0) { "choose" } else if self.online.needs(1) { "wait" } else { "fly" };
        }
        let key = format!("{:?},{},{part}", room.phase, room.history.len());
        let countdown = self.online.fight.as_ref().map_or(0.0, |f| f.sight.countdown);
        // The countdown stands still while the menu is open, so follow the server when it has started.
        let same = key == self.online.key;
        // During a fight the next picture does this, so that news arriving in a burst is worked through only once.
        if self.online.fight.is_some() && !(same && self.screen == Screen::Fight) {
            self.predict();
        }
        if same {
            if self.screen == Screen::Launch && countdown <= 0.0 {
                self.go(Screen::Fight);
            }
            return;
        }
        self.online.key = key;
        self.online.error.clear();
        if let Some(f) = &mut self.online.fight {
            f.batch.clear();
        }
        if room.phase != Phase::Fight {
            self.online.fight = None;
        }
        if room.phase == Phase::Lobby {
            return self.go(Screen::Lobby);
        }
        if room.phase == Phase::Factions {
            self.intel = Default::default();
            self.record.clear();
            self.game = None;
            self.selections = [Some(me.faction.unwrap_or(0)), Some(1)];
            return self.go(if me.ready { Screen::Waiting } else { Screen::Choose });
        }
        if let Some(mine) = mine {
            // The other fleet stays empty here, because the server never sends it.
            let empty = Fleet { ships: vec![None; mine.base.ships.len()], ..mine.base.clone() };
            self.bay.base = mine.base;
            self.fleets = vec![mine.draft, empty];
            if room.phase == Phase::Design && me.ready {
                self.bay.dock = 0;
                self.bay.ship = mine.lead.into();
            }
        }
        match room.phase {
            Phase::Design if me.ready => self.go(Screen::Waiting),
            Phase::Design => self.online_design(),
            Phase::Results => {
                self.winner = self.record.last().copied().filter(|w| *w != TIE);
                self.go(if me.ready { Screen::Waiting } else { Screen::Results });
            }
            Phase::Over => {
                self.online.result = Some((room.winner.map(|w| self.online.mirror(w)), room.ending));
                self.go(Screen::Over);
            }
            _ if part == "choose" => {
                self.bay.dock = 0;
                self.deploying = true;
                let first = self.online.fight.as_ref().and_then(|f| f.sight.sight.reserves.first()).map_or(0, |r| r.slot);
                self.select_ship(first.into());
                self.go(Screen::Deploy);
            }
            _ if part == "wait" => self.go(Screen::Waiting),
            _ => {
                self.timer = countdown;
                self.go(if countdown > 0.0 { Screen::Launch } else { Screen::Fight });
            }
        }
    }

    fn online_design(&mut self) {
        let base = self.online.link.as_ref().and_then(Link::fleet).map(|f| f.base);
        self.start_bay(0);
        if let Some(base) = base {
            self.bay.base = base;
        }
    }
    /// Leaves the wait screen to change a design that was already sent.
    fn rethink(&mut self) {
        let slot = self.bay.ship;
        self.online_design();
        if self.fleets[0].ship(slot).is_some() {
            self.select_ship(slot);
        }
    }
    pub fn online_dispatch(&mut self) {
        let slot = self.bay.ship as u8;
        let then = Ask::Wait(Screen::Deploy);
        if self.deploying {
            return self.ask(Request::Replace(slot), then);
        }
        let edits: Result<Vec<Edit>, String> = match self.online.link.as_ref().and_then(Link::fleet) {
            Some(mine) => fleet_edits(&mine.base, &self.fleets[0]),
            None => return,
        };
        match edits {
            Ok(edits) => self.ask(Request::SubmitFleet { edits: shared::encode(&edits), lead: slot }, then),
            Err(e) => self.online.error = e,
        }
    }
    pub fn online_pick(&mut self) {
        self.ask(Request::PickFaction(self.selections[0].unwrap_or(0)), Ask::Wait(Screen::Choose));
    }
    pub fn online_next(&mut self) {
        self.ask(Request::NextSkirmish, Ask::Wait(Screen::Results));
    }

    // A fight

    /// Takes in one snapshot. `predict` then brings the simulation up to date with the latest one.
    fn see(&mut self, news: News, mine: &Mine) {
        let row = Rc::new(news);
        let (now, sight, step) = (row.heard, &row.sight, row.step);
        let fresh = self.online.fight.as_ref().is_none_or(|f| step < f.sight.step);
        let rival = self.faction[1];
        let mut fight = match self.online.fight.take() {
            Some(f) if !fresh => f,
            _ => Fight::new(row.clone(), mine, rival),
        };
        let me = &sight.me;
        let numbers = [me.x, me.y, me.vx, me.vy, me.angle, me.hp, me.energy].iter().all(|v| v.is_finite());
        self.ensure(numbers, "the server sends numbers", || step.to_string());
        fight.lead = server_lead((!fresh).then_some(fight.lead), row.sent - now, now - fight.sight.heard);
        // This changes only if the fight itself was held up.
        fight.zero = f64::from(step) - (row.countdown.max(0.0) + row.sent) * 120.0;
        // If the server had to play a step without its keys, send them a little earlier from now on.
        let sent = step.checked_sub(1).and_then(|s| fight.keys.get(&s)).copied();
        // While a ship is being chosen and until the countdown ends, the server forgets all keys it had been sent.
        let rests = !sight.need.is_empty() || row.countdown > 0.0;
        if rests {
            fight.keys.range_mut(step.saturating_sub(1)..).for_each(|(_, keys)| *keys = 0);
            // Keys that are held all along only count from then on.
            fight.steady.1 = now + row.countdown.max(0.0);
        }
        let good = rests || sent.is_none_or(|k| k == me.keys);
        #[cfg(feature = "measure")]
        self.online.measured_news.push((row.heard, good));
        let (margin, least) = (self.online.margin, spare(self.online.every));
        // It sinks by one step in about seven seconds.
        let sinks = f64::from(step.saturating_sub(fight.sight.step)) * 0.00125;
        self.online.margin = if good { (margin - sinks).max(least) } else { (margin + 2.0).clamp(least, 30.0) };
        // Once keys have arrived they are played as sent. Late ones cost a few steps, so this points to the connection.
        self.ensure(good, "the server plays the keys that were sent", || format!("{step} {sent:?} {}", me.keys));
        let ahead = fight.step.map_or(0, |s| i64::from(s) - i64::from(step));
        // All news would fill the log within a minute.
        if !good || now - self.online.noted > 0.25 {
            self.online.noted = now;
            self.feedback.journal.note("news", json!([step, me.keys, sent, ahead, row.sent]));
        }
        fight.keys = fight.keys.split_off(&step.saturating_sub(1));
        if std::mem::take(&mut fight.skipped) {
            fight.blown.extend(sight.losses.iter().filter(|l| sight.time - l.at > 0.5).map(loss_key));
        }

        // The picture: a whole game of its own, with the reserves and the enemy as far as they are known.
        let last = self.game.take().filter(|_| !fresh);
        let mut pilots = Vec::new();
        let mut team = Vec::new();
        for (slot, b) in mine.base.ships.iter().enumerate() {
            team.push(b.as_ref().map(|b| {
                let mut s = Pilot::new(b, 0, slot as u8);
                s.hp = 0.0;
                if let Some(r) = sight.reserves.iter().find(|r| usize::from(r.slot) == slot) {
                    (s.hp, s.armor, s.build.kills) = (r.hp.into(), wide(r.armor), r.kills);
                }
                pilots.push(s);
                pilots.len() - 1
            }));
        }
        let Some(own) = team.get(usize::from(me.slot)).copied().flatten() else { return };
        let before = &fight.sight.sight.me;
        let (was, hp, time) = (f64::from(before.hp), f64::from(me.hp), fight.sim.time);
        if fresh || before.slot != me.slot {
            fight.hurt = None;
        } else if was > hp {
            let last = fight.hurt;
            fight.hurt = Some(Hurt {
                from: last.filter(|h| time < h.until).map_or(was, |h| h.from.max(was)), until: time + 0.7,
                major: if was - hp > 0.2 * pilots[own].cfg().hp { time + 0.27 } else { last.map_or(0.0, |h| h.major) },
            });
        }
        let foe = known_foe(&sight.foe, rival, last.as_ref().map(|g| g.ship(1).clone()));
        pilots.push(foe);
        let foe = pilots.len() - 1;
        let new = last.is_none();
        let mut g = last.unwrap_or_else(|| fight.sim.clone());
        (g.theme, g.sky, g.pilots, g.teams, g.active) = (sight.theme, sight.sky, pilots, vec![team, vec![Some(foe)]], vec![own, foe]);
        g.need = sight.need.iter().map(|s| self.online.mirror(*s)).collect();
        if matches!(sight.foe, Foe::Visible(_)) {
            self.remember(&g);
        }
        if new { self.show_game(g) } else { self.game = Some(g) }
        fight.sight = row.clone();
        fight.unseen.push(row);
        self.online.fight = Some(fight);
    }

    /// Starts the simulation from the latest news and repeats everything up to where it was.
    fn predict(&mut self) {
        let Some(mut f) = self.online.fight.take() else { return };
        if f.played.as_ref().is_some_and(|p| Rc::ptr_eq(p, &f.sight)) {
            self.online.fight = Some(f);
            return;
        }
        let (row, old) = (f.sight.clone(), f.played.replace(f.sight.clone()));
        let (sight, seat) = (&row.sight, self.online.seat);
        let mirror = |side: u8| side ^ seat;
        let seen = |n: &News| if let Foe::Visible(v) = &n.sight.foe { Some((v.x, v.y)) } else { None };
        let (visible, was) = (seen(&row), old.as_ref().and_then(|n| seen(n)));
        let replaced = old.as_ref().is_none_or(|n| n.sight.me.slot != sight.me.slot);

        let sim = &mut f.sim;
        for s in sim.pilots.iter_mut().filter(|s| s.team == 0) {
            s.hp = f64::from(u8::from(sight.reserves.iter().any(|r| r.slot == s.slot)));
        }
        if let Some(own) = sim.teams[0].get(usize::from(sight.me.slot)).copied().flatten() {
            sim.active[0] = own;
            fly_on(&mut sim.pilots[own], &sight.me);
        }
        if let Some(g) = &self.game {
            let (foe, keys) = flying_foe(g.ship(1).clone(), visible.is_some());
            f.foe_keys = keys;
            let i = sim.active[1];
            sim.pilots[i] = foe;
        }
        let own_slot = sight.me.slot;
        let gear = sim.ship(0).fit.gear.clone();
        let bodies = sight.bodies.iter().map(|b| Body {
            // The moon and the smallest rocks share a kind.
            g: if !b.heavy { 0.0 } else if b.kind == PLANET { PLANET_GRAVITY } else if b.kind == MOON { MOON_GRAVITY } else { 0.0 },
            kind: b.kind, x: b.x.into(), y: b.y.into(), vx: b.vx.into(), vy: b.vy.into(), r: b.r.into(), hp: f64::INFINITY,
        });
        let shots = sight.shots.iter().map(|p| {
            let (x, y) = (p.x.into(), p.y.into());
            let own = p.side == seat;
            let l = gear.iter().find(|q| own && p.id == ShotKind::Item(q.id)).map_or(1, |q| q.l);
            let mine = (p.id == ShotKind::Item(W9)).then_some(Mined { detect: 0.0, anchor: (x, y), parked: false, chase: p.chase });
            // Only the server knows how many more hits a shot survives. Shots never stop each other here.
            Shot {
                hp: if p.tough { 1e6 } else { 1.0 },
                slot: Some(if own { own_slot } else { 0 }), l, r: p.r.into(), age: p.age.into(), life: p.life.into(), remaining: p.left.into(),
                guide: p.guide.into(), charge: p.charge.map(f64::from), faded: p.faded, mine, ..Shot::new(p.id, mirror(p.side), x, y, p.vx.into(), p.vy.into())
            }
        });
        let waves = sight.waves.iter().map(|w| Wave {
            owner: mirror(w.side), slot: None, x: w.x.into(), y: w.y.into(), r: w.r.into(), max: w.max.into(), v: w.speed.into(), dmg: 0.0,
            visual: w.visual, struck: Vec::new(), met: Vec::new(), item: w.item, waiting: false,
        });
        sim.follow(sight.time, sight.moon_spin.into(), bodies.collect(), shots.collect(), waves.collect());

        let to = f.now.min(f.step.unwrap_or(f.now));
        f.now = row.step;
        let mut effects = f.simulate(to.min(row.step + MAX_LEAD));
        // Where the new prediction differs from the old one, glide there instead of jumping.
        for (i, same) in [!replaced, visible.is_some() && was.is_some()].into_iter().enumerate() {
            let p = f.sim.ship(i);
            f.slip[i] = match f.shown[i] {
                Some(last) if same && to >= row.step => {
                    let slip = Slip { x: diff(last.x - p.x, W), y: diff(last.y - p.y, H), angle: diff(last.angle - p.angle, TAU) };
                    let far = dist(slip.x, slip.y);
                    if i == 0 {
                        self.ensure(far < 60.0, "your ship is where it was predicted", || format!("{} {:.0} {:.0}", row.step, slip.x, slip.y));
                    }
                    if far > 160.0 { Slip::default() } else { slip }
                }
                _ => Slip::default(),
            };
        }
        for news in std::mem::take(&mut f.unseen) {
            for e in &news.sight.events {
                let who = mirror(e.side);
                if matches!(e.cue, Cue::Kill | Cue::Aftermath) || e.own && who == 0 && instant(e.cue) && !news.sight.me.exited {
                    continue;
                }
                // A cloaked ship can be heard but not placed. Its sparks land out of view.
                let (mut x, mut y) = e.place.map_or((wrap(self.camera.x + W / 2.0, W), self.camera.y), |(x, y)| (x.into(), y.into()));
                // Ships are drawn ahead of the news, so their hits move along with them.
                let places = [Some((news.sight.me.x, news.sight.me.y)), seen(&news).filter(|_| visible.is_some())];
                let on = match e.cue {
                    // An explosion belongs to the ship it touched.
                    Cue::Blast => places.iter().position(|p| p.is_some_and(|(sx, sy)| frame(at(sx.into(), sy.into()), at(x, y)).d < 60.0)),
                    Cue::Hit | Cue::Shield | Cue::Barrier | Cue::Crack => Some(usize::from(who)),
                    _ => None,
                };
                if let (Some(_), Some((i, (rx, ry)))) = (e.place, on.and_then(|i| Some((i, (*places.get(i)?)?)))) {
                    let p = f.sim.ship(i);
                    x += diff(p.x - f64::from(rx), W);
                    y += diff(p.y - f64::from(ry), H);
                }
                if who == 0 && !e.own {
                    match e.cue {
                        Cue::Shield | Cue::Barrier => f.block = f.sim.time + 0.19,
                        Cue::Crack => f.crack = f.sim.time + 0.32,
                        _ => {}
                    }
                }
                let charge = e.charge.map(f64::from);
                effects.push(Effect { cue: e.cue, x, y, jump: if e.jumping { 4.6 } else { 0.0 }, item: e.item, charge, wreck: None });
            }
        }
        self.online.fight = Some(f);
        self.show_fight(0.0, effects);
    }

    /// Puts the simulation and the server's news together for the drawing code.
    fn show_fight(&mut self, sec: f64, mut effects: Vec<Effect>) {
        let (Some(mut f), Some(mut g)) = (self.online.fight.take(), self.game.take()) else { return };
        let row = f.sight.clone();
        let (sight, seat) = (&row.sight, self.online.seat);
        let fallen: Vec<Loss> = sight.losses.iter().filter(|l| f.blown.insert(loss_key(l))).copied().collect();

        let s = f.sim.ship(0).clone();
        let me = g.ship_mut(0);
        let hp = f64::from(sight.me.hp);
        // Your ship leaves when the server says so, not when the prediction does.
        let jump = if s.exited && !sight.me.exited && hp > 0.0 { 0.01 } else { s.jump };
        let lasting = |until: f64| (until - f.sim.time).max(0.0);
        let hurt = f.hurt.unwrap_or(Hurt { from: hp, until: 0.0, major: 0.0 });
        *me = Pilot {
            trail_hp: hurt.from, trail_until: hurt.until, major_flash: lasting(hurt.major), block_flash: lasting(f.block), break_flash: lasting(f.crack),
            armor: wide(sight.me.armor), lit: wide(sight.me.lit), flash: sight.me.flash.into(), reveal: sight.me.reveal.into(), invincible: false,
            exited: sight.me.exited, down: hp <= 0.0, jump, hp, ..s
        };
        me.build.kills = sight.me.kills;
        let foe = g.ship_mut(1);
        let visible = if let Foe::Visible(v) = &sight.foe { Some((f64::from(v.x), f64::from(v.y))) } else { None };
        match &sight.foe {
            Foe::Visible(_) => {
                let p = f.sim.ship(1);
                (foe.x, foe.y, foe.vx, foe.vy, foe.angle) = (p.x, p.y, p.vx, p.vy, p.angle);
            }
            Foe::Destroyed => (foe.hp, foe.down) = (0.0, true),
            Foe::Escaped => foe.exited = true,
            _ => {}
        }
        let fade = (-sec / 0.1).exp();
        for i in 0..if visible.is_some() { 2 } else { 1 } {
            let (p, slip) = (g.ship_mut(i), &mut f.slip[i]);
            (slip.x, slip.y, slip.angle) = (slip.x * fade, slip.y * fade, slip.angle * fade);
            (p.x, p.y, p.angle) = (wrap(p.x + slip.x, W), wrap(p.y + slip.y, H), wrap(p.angle + slip.angle, TAU));
            f.shown[i] = Some(Slip { x: p.x, y: p.y, angle: p.angle });
        }
        g.shots = f.shots(g.ship(0), g.ship(1));
        (g.time, g.after) = (f.sim.time, sight.after);
        g.bodies.clone_from(&f.sim.bodies);
        g.waves.clone_from(&f.sim.waves);
        g.losses = sight.losses.iter().map(|l| Loss { team: l.team ^ seat, ..*l }).collect();
        g.lines = f.sim.lines.iter().filter(|l| l.owner == 0).copied().collect();
        if platform::now() - row.heard < 0.1 {
            let (dx, dy) = visible.map_or((0.0, 0.0), |(x, y)| (g.ship(1).x - x, g.ship(1).y - y));
            g.lines.extend(sight.lines.iter().filter(|l| l.side != seat).map(|l| Line {
                owner: 1, x: f64::from(l.x) + dx, y: f64::from(l.y) + dy, a: l.angle.into(), d: l.length.into(), left: l.left.into(),
                width: l.width.into(), paint: l.paint, spread: l.spread.map(f64::from),
            }));
        }
        for l in fallen {
            let time = g.time;
            let p = g.ship_mut(usize::from(l.team ^ seat));
            // A ship that was cloaked had no known position until now.
            if p.hidden() {
                if let Some((x, y)) = sight.events.iter().find(|e| e.cue == Cue::Kill && e.side == l.team).and_then(|e| e.place) {
                    (p.x, p.y) = (x.into(), y.into());
                }
                p.cloak = 0.0;
            }
            let blast = Effect { cue: Cue::Kill, x: p.x, y: p.y, jump: 0.0, item: None, charge: None, wreck: Some(Wreck::of(p, time)) };
            effects.extend([Effect { cue: Cue::Aftermath, wreck: None, ..blast.clone() }, blast]);
        }
        self.online.fight = Some(f);
        self.game = Some(g);
        if self.screen == Screen::Fight {
            self.effects(effects);
        }
    }

    #[cfg(feature = "measure")]
    pub fn relay_ask(&mut self, request: Request) {
        self.ask(request, Ask::Nothing);
    }
    /// Takes the test through a match against a player that is a script. Returns true after the first skirmish.
    #[cfg(feature = "measure")]
    pub fn bench_online(&mut self) -> bool {
        if self.online.busy {
            return false;
        }
        match self.screen {
            Screen::Home => self.open_online(),
            Screen::Online if self.online.status == Status::Ready => {
                self.online.entry = platform::option("code").unwrap_or_default();
                self.join_code();
            }
            Screen::Choose => self.online_pick(),
            Screen::Bay => {
                let level = |slot| Edit::AddLevel { slot, item: W14 };
                let edits = vec![Edit::BuyHull { slot: 0, hull: 0 }, level(0), level(0), Edit::BuyHull { slot: 1, hull: 0 }, level(1)];
                self.ask(Request::SubmitFleet { edits: shared::encode(&edits), lead: 0 }, Ask::Wait(Screen::Bay));
            }
            Screen::Deploy => self.online_dispatch(),
            Screen::Results | Screen::Over => return true,
            _ => {}
        }
        false
    }
    /// The keys of the computer pilot, for the whole picture.
    #[cfg(feature = "measure")]
    fn bench_keys(&mut self, f: &mut Fight) {
        if self.bench.on {
            measure::lap(measure::Step::Simulation);
            self.bench.keys = shared::cpu::autopilot(&mut f.sim, 0, 1);
            measure::lap(measure::Step::Pilot);
        }
    }

    pub fn online_fight(&mut self, sec: f64) {
        if self.online.status != Status::Ready || self.online.fight.is_none() {
            return;
        }
        self.predict();
        let Some(mut f) = self.online.fight.take() else { return };
        let row = f.sight.clone();
        let mut effects = Vec::new();
        if row.sight.need.is_empty() {
            // Play ahead of the server by the time keys take to arrive, plus some spare.
            let now = platform::now();
            let delay = if self.online.delay > 0.0 { self.online.delay } else { 0.1 };
            let aim = f.zero + (f.lead + now + delay) * 120.0 + self.online.margin;
            // The first keys were sent on a guess of the delay. Once it is known, move there at once.
            let next = if std::mem::take(&mut self.online.measured) {
                key_step(None, aim.max(f.step.map_or(0.0, f64::from)), row.step)
            } else {
                key_step(f.step, aim, row.step)
            };
            #[cfg(feature = "measure")]
            self.bench_keys(&mut f);
            f.mask = self.read_keys(0) & ((1 << ACTIONS) - 1);
            let mut step = f.step.unwrap_or(next);
            if step != next {
                self.log_event(&["steps moved", &step.to_string(), &next.to_string()]);
            }
            if next > step && next - step <= MAX_LEAD {
                // After a hitch in the picture, the keys held now stand in for the ones that were not read.
                while step < next {
                    f.play_keys(step, &mut self.feedback.journal);
                    step += 1;
                }
            } else if next != step || f.step.is_none() {
                step = next;
                f.batch.clear();
            }
            // Small differences are made up by running slightly faster or slower. The smallest are left alone, for a
            // steady picture. Where keys have little time to spare, a difference matters sooner.
            let (off, small) = (aim - f64::from(step), f64::from(self.online.every).max(1.5));
            for _ in 0..self.steps(sec * (1.0 + if off.abs() < small { 0.0 } else { clamp(off / 60.0, -0.1, 0.1) })) {
                f.mask = self.read_keys(0) & ((1 << ACTIONS) - 1);
                self.pending.clear();
                // The server has paused, or its news is held up. It would refuse keys from here on.
                if step >= row.step + MAX_LEAD {
                    f.sim.lines.clear();
                    continue;
                }
                f.play_keys(step, &mut self.feedback.journal);
                step += 1;
            }
            f.step = Some(step);
            while f.batch.len() >= self.online.every as usize {
                let first = step - f.batch.len() as u32;
                let keys = f.batch.drain(..f.batch.len().min(60)).collect();
                if let Some(link) = &self.online.link {
                    link.send(Request::Keys { first, keys }, Ask::Keys(now));
                }
            }
            effects = f.simulate(step);
            self.inspect_controls(&mut f, now);
        }
        self.online.fight = Some(f);
        self.show_fight(sec, effects);
        #[cfg(feature = "measure")]
        measure::lap(measure::Step::Simulation);
    }
    /// Looks for the complaints that players had: keys that stick, turns that stall and lasers that stay on.
    fn inspect_controls(&mut self, f: &mut Fight, now: f64) {
        let bound = |k: &&String| self.bindings.iter().flatten().any(|b| b == *k);
        let stuck: Vec<&str> = self.keys.iter().filter(bound).filter(|k| !self.pressed.contains(*k)).map(String::as_str).collect();
        let stuck = stuck.join(" ");
        self.ensure(stuck.is_empty(), "no key stays held after it is released", || stuck.clone());
        if f.mask != f.steady.0 {
            f.steady = (f.mask, now);
        }
        let (s, step) = (f.sim.ship(0), f.step.unwrap_or(0));
        if now - f.steady.1 < 0.25 || s.exited || s.jump != 0.0 || step >= f.sight.step + MAX_LEAD {
            return;
        }
        let turn = if s.spin != 0.0 { 1 } else if s.omni { 0 } else { (f.mask >> 2 & 1) as i8 - (f.mask >> 1 & 1) as i8 };
        let steer = s.steer_dir;
        self.ensure(steer == turn, "the ship turns with the keys", || format!("{step} {steer} {turn}"));
        let beam = f.sim.lines.iter().any(|l| l.owner == 0 && l.paint == Paint::Cyan);
        self.ensure(f.mask >> 3 & 15 != 0 || !beam, "no laser without a fire key", || step.to_string());
    }

    // Screens

    fn dots(&self) -> &'static str {
        [".", "..", "..."][(self.clock * 2.0) as usize % 3]
    }
    fn online_note(&mut self, y: f64) {
        let text = self.online.error.clone();
        self.label(&text, 640.0, y, RED, 2.0);
    }
    pub fn online_menu(&mut self) {
        self.shade_title("ONLINE DUEL", "STANDARD MATCH   /   FIVE SKIRMISHES   /   PRIVATE ROOMS");
        let (ready, name) = (self.online.status == Status::Ready, saved_name());
        if self.online.status == Status::Failed {
            self.label("COULD NOT REACH THE GAME SERVER.", 640.0, 262.0, RED, 3.0);
            self.label("LOCAL PLAY AND THE TUTORIAL WORK WITHOUT IT.", 640.0, 312.0, DIM, 2.0);
            self.button("TRY AGAIN", [310.0, 372.0, 660.0, 61.0], ICE, 3.0, Ui::connect);
        } else {
            self.button_if(ready, "CREATE ROOM", [310.0, 212.0, 660.0, 72.0], ICE, 4.0, |ui| {
                ui.ask(Request::CreateRoom { name: saved_name() }, Ask::Nothing);
            });
            self.button_if(ready, "JOIN ROOM", [310.0, 304.0, 660.0, 72.0], PAPER, 4.0, |ui| {
                ui.online.entry.clear();
                ui.online.error.clear();
                ui.go(Screen::Code);
            });
            let text = format!("PILOT NAME   {}", if name.is_empty() { "NOT SET" } else { &name });
            self.button(&text, [310.0, 396.0, 660.0, 54.0], PAPER, 3.0, |ui| {
                ui.online.entry = saved_name();
                ui.go(Screen::Pilot);
            });
            if !ready {
                self.label(&format!("CONNECTING{}", self.dots()), 640.0, 488.0, DIM, 2.0);
            }
        }
        self.online_note(528.0);
        self.button("BACK", [490.0, 603.0, 300.0, 44.0], PAPER, 2.0, |ui| ui.go(Screen::Home));
    }
    pub fn pilot_view(&mut self) {
        self.shade_title("PILOT NAME", "UP TO 14 CHARACTERS. YOUR OPPONENT SEES IT.");
        let text = self.online.entry.clone();
        self.text_field(&text, 274.0, ICE);
        self.button("SAVE", [344.0, 412.0, 592.0, 61.0], ICE, 3.0, Ui::save_pilot);
        self.button("BACK", [490.0, 603.0, 300.0, 44.0], PAPER, 2.0, |ui| ui.go(Screen::Online));
    }
    fn save_pilot(&mut self) {
        platform::store("ss11-pilot", &json!(self.online.entry.trim()).to_string());
        self.go(Screen::Online);
    }
    pub fn code_view(&mut self) {
        self.shade_title("JOIN ROOM", "TYPE THE FIVE-LETTER CODE FROM THE OTHER PLAYER.");
        let entry = self.online.entry.clone();
        for i in 0..CODE_LENGTH {
            let x = 400.0 + i as f64 * 98.0;
            self.panel(x, 188.0, 88.0, 96.0, if i == entry.len() { WHITE } else { EDGE }, DARK);
            self.label(entry.get(i..i + 1).unwrap_or(""), x + 45.0, 212.0, ICE, 7.0);
        }
        for (i, c) in CODE_LETTERS.chars().enumerate() {
            let area = [226.0 + (i % 11) as f64 * 76.0, 312.0 + (i / 11) as f64 * 60.0, 68.0, 50.0];
            self.button(&c.to_string(), area, PAPER, 3.0, move |ui| ui.type_code(c));
        }
        self.button_if(!entry.is_empty(), "ERASE", [226.0 + 9.0 * 76.0, 432.0, 144.0, 50.0], PAPER, 2.0, |ui| {
            ui.online.entry.pop();
        });
        self.online_note(508.0);
        self.button_if(entry.len() == CODE_LENGTH, "JOIN", [344.0, 535.0, 592.0, 55.0], ICE, 3.0, Ui::join_code);
        self.button("BACK", [490.0, 603.0, 300.0, 44.0], PAPER, 2.0, |ui| ui.go(Screen::Online));
    }
    fn type_code(&mut self, c: char) {
        if self.online.entry.len() < CODE_LENGTH && CODE_LETTERS.contains(c) {
            self.online.entry.push(c);
        }
    }
    fn join_code(&mut self) {
        self.ask(Request::JoinRoom { name: saved_name(), code: self.online.entry.clone() }, Ask::Nothing);
    }
    pub fn lobby_view(&mut self) {
        self.shade_title("ROOM READY", "GIVE THIS CODE TO THE OTHER PLAYER.");
        let code = self.online.code.clone();
        self.label(&code, 640.0, 262.0, ICE, 16.0);
        self.label(&format!("WAITING ON OTHER PLAYER{}", self.dots()), 640.0, 452.0, PAPER, 3.0);
        self.button("LEAVE ROOM", [490.0, 560.0, 300.0, 54.0], PAPER, 2.0, |ui| {
            if let Some(link) = &ui.online.link {
                link.send(Request::Leave, Ask::Goodbye);
            }
            ui.online.key.clear();
            ui.go(Screen::Online);
        });
    }
    pub fn waiting_view(&mut self) {
        let phase = self.online.link.as_ref().and_then(Link::room).map(|r| r.phase);
        let sub = match phase {
            Some(Phase::Factions) => "BOTH FACTIONS ARE SHOWN ONCE BOTH ARE CHOSEN.",
            Some(Phase::Design) => "THE SKIRMISH BEGINS WHEN BOTH FLEETS ARE READY.",
            Some(Phase::Fight) => "THE FIGHT STOPS WHILE A RESERVE SHIP IS CHOSEN.",
            Some(Phase::Results) => "BOTH PLAYERS CONTINUE TOGETHER.",
            _ => "",
        };
        self.shade_title("WAITING ON OTHER PLAYER", sub);
        let name = self.rival();
        self.c.bold(&name, 640.0, 262.0, ORANGE, 5.0);
        self.label(&format!("IS STILL CHOOSING{}", self.dots()), 640.0, 330.0, PAPER, 3.0);
        self.online_note(400.0);
        let area = [344.0, 440.0, 592.0, 61.0];
        if phase == Some(Phase::Factions) {
            self.button("CHANGE FACTION", area, PAPER, 3.0, |ui| ui.go(Screen::Choose));
        }
        if phase == Some(Phase::Design) {
            self.button("GO BACK TO SHIP DESIGN", area, PAPER, 3.0, |ui| ui.ask(Request::Unready, Ask::Rethink));
        }
        self.button("LEAVE MATCH", [490.0, 560.0, 300.0, 54.0], PAPER, 2.0, |ui| {
            ui.paused_at = Screen::Waiting;
            ui.go(Screen::Quit);
        });
    }
    fn rival(&self) -> String {
        let name = &self.online.names[1];
        if name.is_empty() { "THE OTHER PLAYER".into() } else { name.clone() }
    }
    pub fn over_view(&mut self) {
        let (winner, ending) = self.online.result.clone().unwrap_or((None, None));
        let why = match ending {
            Some(Ending::Left) => "THE OTHER PLAYER LEFT.",
            Some(Ending::Disconnected) => "THE OTHER PLAYER LOST THEIR CONNECTION.",
            Some(Ending::Finished) => "THE OTHER PLAYER LEFT AFTER THE DECIDING SKIRMISH.",
            None => "",
        };
        match winner {
            None => self.shade_title("NO RESULT", "BOTH PLAYERS LOST THEIR CONNECTION."),
            Some(0) => self.shade_title("YOU WIN THE MATCH", why),
            Some(_) => self.shade_title("YOU LOSE THE MATCH", why),
        }
        let f = self.faction[0];
        self.logo(f, 640.0 - if f > 0 { 158.0 } else { 207.0 }, 250.0, 1.0);
        let name = self.online.names[0].clone();
        self.label(&name, 640.0, 370.0, ICE, 3.0);
        self.button("MAIN MENU", [424.0, 480.0, 432.0, 65.0], ICE, 3.0, |ui| ui.go(Screen::Home));
    }

    /// Shown on top of whichever screen is open.
    pub fn online_banner(&mut self) {
        self.debug_view();
        let o = &self.online;
        let lost = o.stall.as_ref().map(|s| format!("CONNECTION LOST FOR {:.0} S", (platform::now() - s.since).floor()));
        let wait = if o.status == Status::Lost { "RECONNECTING..." } else { "WAITING FOR THE SERVER..." };
        if let Some(lost) = lost.as_ref().filter(|_| self.screen == Screen::Fight) {
            // Nobody looks at the edge of the screen in a fight.
            self.panel(320.0, 150.0, 640.0, 84.0, RED, rgba(0x1c0b10f2));
            self.label(lost, 640.0, 168.0, WHITE, 4.0);
            self.label(&format!("THE FIGHT GOES ON. {wait}"), 640.0, 208.0, PAPER, 2.0);
            return;
        }
        let text = if let Some(lost) = lost {
            format!("{lost}. {wait}")
        } else if o.status == Status::Lost {
            "CONNECTION LOST. RECONNECTING...".into()
        } else if let Some(end) = o.forfeit_at.filter(|_| !matches!(self.screen, Screen::Over | Screen::Home)) {
            format!("{} LOST CONNECTION. FORFEIT IN {:.0}", self.rival(), (end - self.clock).ceil().max(0.0))
        } else if matches!(self.screen, Screen::Deploy | Screen::Choose | Screen::Results) {
            o.error.clone()
        } else {
            String::new()
        };
        if !text.is_empty() {
            self.panel(200.0, 6.0, 880.0, 28.0, RED, rgba(0x1c0b10f2));
            self.label(&text, 640.0, 13.0, WHITE, 2.0);
        }
    }
    /// Debug level 1 and up, on top of the fight.
    fn debug_view(&mut self) {
        let o = &self.online;
        let Some(f) = o.fight.as_ref().filter(|_| o.debug > 0 && self.screen == Screen::Fight) else { return };
        let (now, step) = (platform::now(), f.sight.step);
        let ahead = f.step.map_or(0, |s| i64::from(s) - i64::from(step));
        let lines = [
            format!("ROUND TRIP {:.0} MS   NEWS {:.0} MS OLD   AHEAD {ahead} STEPS", o.delay * 1000.0, (now - f.sight.heard) * 1000.0),
            format!("STEP {step}   KEYS {}   SERVER {}   SPARE {:.0}   UPDATES {} A SECOND", f.mask, f.sight.sight.me.keys, o.margin, 120 / o.every),
            o.failed.map_or("NO FAILED CHECKS".into(), |(t, rule)| format!("LAST FAILED CHECK {:.0} S AGO: {}", now - t, rule.to_uppercase())),
        ];
        let failed = o.failed.is_some();
        self.panel(200.0, 40.0, 880.0, 62.0, EDGE, rgb(0x060b14).fade(0xd8));
        for (i, text) in lines.iter().enumerate() {
            self.label(text, 640.0, 47.0 + i as f64 * 18.0, if failed && i == 2 { GOLD } else { DIM }, 1.0);
        }
    }
    /// Tells whether an online screen used the key.
    pub fn online_key(&mut self, code: &str) -> bool {
        match (self.screen, code) {
            (Screen::Code | Screen::Pilot, "Escape") => self.go(Screen::Online),
            (Screen::Code | Screen::Pilot, "Backspace") => {
                self.online.entry.pop();
            }
            (Screen::Code, "Enter") if self.online.entry.len() == CODE_LENGTH => self.join_code(),
            (Screen::Pilot, "Enter") => self.save_pilot(),
            (Screen::Code, _) => {
                if let Some(c) = character(code) {
                    self.type_code(c);
                }
            }
            (Screen::Pilot, _) => {
                if let Some(c) = crate::bay::name_letter(code).filter(|_| self.online.entry.len() < NAME_LENGTH) {
                    self.online.entry.push(c);
                }
            }
            _ => return false,
        }
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn game(id: u8) -> Game {
        let fleet = |fac| Fleet { ships: vec![Some(Ship { id, fac: Some(fac), ..Ship::default() })], ..Fleet::default() };
        Game::new(&[&fleet(0), &fleet(1)], &[0, 0], 1, Options::default())
    }
    /// How far off the enemy's angle is on every step, in degrees, when the news is `delay` steps old.
    fn errors(keys: impl Fn(u32) -> Keys, hull: u8, steps: u32, delay: u32) -> Vec<f64> {
        let (mut server, mut truth, mut news) = (game(hull), Vec::new(), Vec::new());
        for step in 0..steps {
            if step % 4 == 0 {
                let sight = shared::sight::Sight::of(&server, 0, vec![], 0, vec![]);
                news.push(shared::decode::<shared::sight::Sight>(&shared::encode(&sight)).unwrap());
            }
            truth.push(server.ship(1).angle);
            server.step(&[0, keys(step)]);
        }
        let mut all = Vec::new();
        for step in delay + 4..steps {
            let n = (step - delay) / 4;
            let known = known_foe(&news[n as usize].foe, 1, None);
            let (foe, keys) = flying_foe(known, true);
            let mut sim = game(hull);
            let i = sim.active[1];
            sim.pilots[i] = foe;
            for _ in n * 4..step {
                sim.step(&[0, keys]);
            }
            all.push(diff(sim.ship(1).angle - truth[step as usize], TAU).to_degrees().abs());
        }
        all
    }

    #[test]
    fn sends_keys_as_often_as_the_server_plays() {
        let at = |updates| {
            let mut o = Online::new();
            o.follow_rate(updates);
            (o.every, o.margin)
        };
        assert_eq!([at(30), at(60), at(120), at(10)], [(4, 8.0), (2, 4.0), (1, 2.0), (12, 24.0)]);
        // A connection that needs more time keeps it while the rate stays the same.
        let mut o = Online::new();
        o.margin = 14.0;
        o.follow_rate(30);
        assert_eq!(o.margin, 14.0);
    }

    #[test]
    fn follows_the_enemys_turn_exactly_while_the_same_key_is_held() {
        // A turn that began at step 40 is known from the news of step 44 on, while it still gathers speed.
        let turn = |s: u32| if s < 40 { 0 } else { 1 << RIGHT };
        for hull in 0..3 {
            let late = errors(turn, hull, 200, 8).split_off(40);
            assert!(late.iter().all(|e| *e < 0.01), "{hull} {late:?}");
        }
    }
}
