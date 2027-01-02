//! Menus, settings, custom rules, the sandbox, and the choice of a ship to deploy.
use crate::app::{item_ink, Mode, Screen, Ui};
use crate::canvas::rgb;
use crate::draw::*;
use crate::platform;
use serde::{Deserialize, Serialize};
use shared::catalog::{hull, list, Item};
use shared::combat::{Behavior, Game, Options, Pilot};
use shared::fleet::{build_cpu, Fleet, Seen, Ship, STYLES};
use shared::math::{frame, wrap, Point, H, TAU, W};

pub const SKILLS: [&str; 3] = ["EASY", "NORMAL", "HARD"];

/// The settings of the player, in percent where they are numbers.
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct Preferences {
    pub sound: i32,
    pub music: i32,
    pub shake: bool,
    pub stars: bool,
    pub scale: i32,
}
impl Default for Preferences {
    fn default() -> Self {
        Preferences { sound: 70, music: 60, shake: true, stars: true, scale: 100 }
    }
}
impl Preferences {
    pub fn load() -> Preferences {
        platform::load("ss11-prefs").and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default()
    }
}

/// The rules of a custom match or of the sandbox.
#[derive(Clone, Debug)]
pub struct Setup {
    pub opponent: i32,
    pub credits: i32,
    pub cap: i32,
    pub slots: i32,
    pub rounds: i32,
    pub skill: i32,
    pub rocks: i32,
    /// Chance, on or off. In the sandbox, off or on.
    pub moon: i32,
    pub bots: i32,
    pub fixed: i32,
    pub moving: i32,
    pub behavior: i32,
    pub planet: bool,
    pub orbit: bool,
    pub invincible: bool,
    pub infinite: bool,
    pub respawn: bool,
    pub free: bool,
}
impl Setup {
    pub fn custom() -> Setup {
        Setup {
            opponent: 1, credits: 1000, cap: 2000, slots: 6, rounds: 1, skill: 1, rocks: 8, moon: 0, bots: 1, fixed: 1, moving: 1, behavior: 3,
            planet: true, orbit: false, invincible: true, infinite: false, respawn: true, free: false,
        }
    }
    fn sandbox() -> Setup {
        Setup { rocks: 4, ..Setup::custom() }
    }
}

/// A value that the player can step through.
enum Dial {
    Number { at: fn(&mut Ui) -> &mut i32, min: i32, max: i32, step: i32, names: &'static [&'static str] },
    Switch(fn(&mut Ui) -> &mut bool),
}
const fn number(at: fn(&mut Ui) -> &mut i32, min: i32, max: i32, step: i32) -> Dial {
    Dial::Number { at, min, max, step, names: &[] }
}
const fn choice(at: fn(&mut Ui) -> &mut i32, names: &'static [&'static str]) -> Dial {
    Dial::Number { at, min: 0, max: names.len() as i32 - 1, step: 1, names }
}
static SANDBOX: [(&str, Dial); 12] = [
    ("ENEMY SHIPS", number(|u| &mut u.setup.bots, 0, 10, 1)),
    ("FIXED TARGETS", number(|u| &mut u.setup.fixed, 0, 20, 1)),
    ("MOVING TARGETS", number(|u| &mut u.setup.moving, 0, 20, 1)),
    ("ENEMY BEHAVIOR", choice(|u| &mut u.setup.behavior, &["PASSIVE", "EVASIVE", "AGGRESSIVE", "NORMAL"])),
    ("CPU SKILL", choice(|u| &mut u.setup.skill, &SKILLS)),
    ("ASTEROIDS", number(|u| &mut u.setup.rocks, 0, 50, 1)),
    ("PLANET", Dial::Switch(|u| &mut u.setup.planet)),
    ("MOON", Dial::Switch(|u| &mut u.setup.orbit)),
    ("INVULNERABLE", Dial::Switch(|u| &mut u.setup.invincible)),
    ("INFINITE BATTERY", Dial::Switch(|u| &mut u.setup.infinite)),
    ("RESPAWN ALL", Dial::Switch(|u| &mut u.setup.respawn)),
    ("LIFT SLOT LIMITS", Dial::Switch(|u| &mut u.setup.free)),
];
static CUSTOM: [(&str, Dial); 8] = [
    ("OPPONENT", choice(|u| &mut u.setup.opponent, &["PLAYER 2", "CPU"])),
    ("STARTING CREDITS", number(|u| &mut u.setup.credits, 400, 7500, 100)),
    ("SHIP LIMIT", number(|u| &mut u.setup.cap, 400, 5000, 100)),
    ("FLEET SLOTS", number(|u| &mut u.setup.slots, 1, 10, 1)),
    ("SKIRMISHES", number(|u| &mut u.setup.rounds, 1, 9, 2)),
    ("CPU SKILL", choice(|u| &mut u.setup.skill, &SKILLS)),
    ("ASTEROIDS", number(|u| &mut u.setup.rocks, 0, 50, 1)),
    ("MOON", choice(|u| &mut u.setup.moon, &["25%", "ON", "OFF"])),
];
static SETTINGS: [(&str, Dial); 5] = [
    ("EFFECTS VOLUME", number(|u| &mut u.prefs.sound, 0, 100, 10)),
    ("MUSIC VOLUME", number(|u| &mut u.prefs.music, 0, 100, 10)),
    ("SCREEN SHAKE", Dial::Switch(|u| &mut u.prefs.shake)),
    ("DEEP SKY ART", Dial::Switch(|u| &mut u.prefs.stars)),
    ("DISPLAY SIZE %", number(|u| &mut u.prefs.scale, 70, 100, 5)),
];

type Action = Box<dyn FnOnce(&mut Ui)>;
pub fn act(f: impl FnOnce(&mut Ui) + 'static) -> Action {
    Box::new(f)
}

impl Ui {
    pub fn mode_menu(&mut self, title: &str, sub: &str, actions: Vec<(&str, Action)>, back: Option<Screen>) {
        self.shade_title(title, sub);
        let top = 360.0 - actions.len() as f64 * 39.0;
        for (j, (text, f)) in actions.into_iter().enumerate() {
            self.button(text, [310.0, top + j as f64 * 82.0, 660.0, 61.0], if j > 0 { PAPER } else { ICE }, 3.0, f);
        }
        if let Some(back) = back {
            self.button("BACK", [490.0, 603.0, 300.0, 44.0], PAPER, 2.0, move |ui| ui.go(back));
        }
    }
    pub fn local_menu(&mut self) {
        let actions = vec![("PLAYER VS PLAYER", act(|ui| ui.standard(false))), ("PLAYER VS CPU", act(|ui| ui.go(Screen::Skill)))];
        self.mode_menu("LOCAL PLAY", "STANDARD MATCH   /   FIVE SKIRMISHES", actions, Some(Screen::Home));
    }
    fn standard(&mut self, cpu: bool) {
        self.mode = Mode::Standard;
        self.setup = Setup::custom();
        self.rounds = 5;
        self.choose(cpu);
    }
    pub fn skill_menu(&mut self) {
        let level = |i: u8| {
            act(move |ui| {
                ui.skill = i;
                ui.standard(true);
            })
        };
        let actions = SKILLS.into_iter().zip([level(0), level(1), level(2)]).collect();
        self.mode_menu("CPU PILOT", "SAME CREDITS AND HULLS ON EVERY DIFFICULTY", actions, Some(Screen::Local));
    }
    pub fn modes_menu(&mut self) {
        let actions = vec![("CUSTOM SKIRMISH", act(|ui| ui.configure(Mode::Custom))), ("SANDBOX", act(|ui| ui.configure(Mode::Sandbox)))];
        self.mode_menu("OTHER GAME MODES", "SET YOUR OWN RULES OR TRY A BUILD ON THE RANGE.", actions, Some(Screen::Home));
    }
    fn configure(&mut self, mode: Mode) {
        self.return_range = false;
        self.mode = mode;
        self.setup = if mode == Mode::Sandbox { Setup::sandbox() } else { Setup::custom() };
        self.go(Screen::Config);
    }
    pub fn cancel_config(&mut self) {
        if self.return_range {
            self.setup = self.previous_setup.clone();
            self.return_range = false;
            self.go(Screen::Pause);
        } else {
            self.go(Screen::Modes);
        }
    }

    fn dial(&mut self, title: &str, dial: &'static Dial, x: f64, y: f64) {
        self.txt(title, x, y + 13.0, DIM, 2.0);
        let text = match dial {
            Dial::Number { at, names, .. } => {
                let v = *at(self);
                names.get(v as usize).map_or(v.to_string(), |n| n.to_string())
            }
            Dial::Switch(at) => if *at(self) { "ON" } else { "OFF" }.to_string(),
        };
        let turn = move |ui: &mut Ui, by: i32| {
            match dial {
                Dial::Number { at, min, max, step, .. } => {
                    let v = at(ui);
                    let n = *v + by * step;
                    *v = if n > *max { *min } else if n < *min { *max } else { n };
                }
                Dial::Switch(at) => {
                    let v = at(ui);
                    *v = !*v;
                }
            }
            if ui.screen == Screen::Settings {
                ui.sound.volume = f64::from(ui.prefs.sound) / 100.0;
                platform::store("ss11-prefs", &serde_json::to_string(&ui.prefs).unwrap_or_default());
            }
        };
        self.button("-", [x + 279.0, y, 40.0, 39.0], PAPER, 2.0, move |ui| turn(ui, -1));
        self.label(&text, x + 395.0, y + 13.0, WHITE, 2.0);
        self.button("+", [x + 474.0, y, 40.0, 39.0], PAPER, 2.0, move |ui| turn(ui, 1));
    }
    pub fn config_view(&mut self) {
        let range = self.mode == Mode::Sandbox;
        if range {
            self.shade_title("SANDBOX", "UNLIMITED CREDITS / SIMULTANEOUS ENEMIES / ESC TO REFIT");
        } else {
            self.shade_title("CUSTOM SKIRMISH", "FIRST ROUND BUDGET PER PILOT. LATER ROUNDS USE STANDARD INCOME.");
        }
        let items: &'static [(&str, Dial)] = if range { &SANDBOX } else { &CUSTOM };
        let half = items.len() / 2;
        for (j, (title, dial)) in items.iter().enumerate() {
            let y = 194.0 + (j % half) as f64 * if range { 58.0 } else { 75.0 };
            self.dial(title, dial, 93.0 + 575.0 * (j / half) as f64, y);
        }
        if !self.setup.planet {
            self.setup.orbit = false;
        }
        let ship = self.fleets.first().and_then(|f| f.ship(0)).filter(|_| self.return_range && !self.setup.free);
        let over = ship.is_some_and(|b| b.w.len() > hull(b.id).weapons || b.a.len() > hull(b.id).abilities);
        let hint = if over {
            "REMOVE EXTRA EQUIPMENT IN REFIT OR LIFT SLOT LIMITS."
        } else if range {
            "NO DUPLICATE WEAPONS. EXTRA SLOTS USE ADDITIONAL KEYS."
        } else {
            "CAP INCLUDES THE HULL. SPARE CREDITS CARRY OVER."
        };
        self.label(hint, 640.0, 562.0, if over { GOLD } else { DIM }, 2.0);
        self.button("BACK", [199.0, 602.0, 300.0, 53.0], PAPER, 2.0, Ui::cancel_config);
        let text = if self.return_range { "RESTART RANGE" } else { "CHOOSE FACTION" };
        self.button_if(!over, text, [588.0, 602.0, 489.0, 53.0], ICE, 3.0, move |ui| {
            ui.skill = ui.setup.skill as u8;
            if std::mem::take(&mut ui.return_range) {
                ui.fleets[0].free = ui.setup.free;
                return ui.start_range();
            }
            ui.rounds = if range { 1 } else { ui.setup.rounds as usize };
            ui.choose(range || ui.setup.opponent > 0);
        });
    }
    pub fn settings_view(&mut self) {
        self.shade_title("SETTINGS", "PREFERENCES ARE STORED ON THIS DEVICE.");
        self.button("CONTROLS AND KEYBINDINGS", [315.0, 194.0, 650.0, 54.0], ICE, 3.0, Ui::controls);
        for (i, (title, dial)) in SETTINGS.iter().enumerate() {
            self.dial(title, dial, 380.0, 274.0 + 55.0 * i as f64);
        }
        self.label("MUSIC LEVEL RESERVED FOR A FUTURE SOUNDTRACK.", 640.0, 567.0, DIM, 2.0);
        self.button("BACK", [455.0, 609.0, 370.0, 44.0], PAPER, 2.0, |ui| ui.go(Screen::Home));
    }

    // The sandbox

    pub fn start_range(&mut self) {
        let o = self.setup.clone();
        let (bots, still) = (o.bots as usize, (o.bots + o.fixed) as usize);
        let mut teams = vec![self.fleets[0].clone()];
        for j in 0..still + o.moving as usize {
            let mut f = Fleet { cash: 1000, ..Fleet::new(2000, 1, false, Some(self.faction[1])) };
            if j < bots {
                build_cpu(&mut f, (j * 5 + 5) % STYLES, 1, Seen::default(), self.skill);
            } else {
                f.purchase(0, 1);
            }
            teams.push(f);
        }
        let opts = Options {
            planet: o.planet, moon: Some(o.orbit), rocks: o.rocks as u32, practice: true, invincible: o.invincible, infinite: o.infinite,
            respawn: o.respawn, classic: false, predict: false,
            behavior: [Behavior::Passive, Behavior::Evasive, Behavior::Aggressive, Behavior::Normal][o.behavior as usize],
        };
        let seed = (platform::random() * 4_294_967_296.0) as u32;
        let mut g = Game::new(&teams.iter().collect::<Vec<_>>(), &vec![0; teams.len()], seed, opts);
        g.ship_mut(0).invincible = o.invincible;
        for i in bots + 1..g.active.len() {
            let s = g.ship_mut(i);
            s.dummy = true;
            s.moving = i > still;
            (s.vx, s.vy) = (if s.moving { 74.0 } else { 0.0 }, 0.0);
            if i == bots + 1 {
                place_in_front(&mut g, i);
            }
        }
        self.particles.clear();
        self.show_game(g);
        self.camera.z = 0.49;
        self.go(Screen::Fight);
    }
    pub fn range_menu(&mut self) {
        let actions = vec![
            ("RESUME", act(Ui::pause)),
            ("REFIT SHIP", act(|ui| ui.go(Screen::Bay))),
            ("RESTART RANGE", act(Ui::start_range)),
            ("RANGE SETTINGS", act(|ui| {
                ui.previous_setup = ui.setup.clone();
                ui.return_range = true;
                ui.go(Screen::Config);
            })),
        ];
        self.mode_menu("RANGE PAUSED", "YOUR DESIGN REMAINS AVAILABLE UNTIL YOU LEAVE THE RANGE.", actions, None);
        self.button("EXIT TO MENU", [475.0, 601.0, 330.0, 48.0], ORANGE, 2.0, |ui| ui.go(Screen::Home));
    }

    // Choosing a ship

    /// The pilot of a ship on this side, and whether it can be sent into the fight.
    fn reserve(&self, slot: usize) -> Option<(Pilot, bool)> {
        let g = self.game.as_ref().filter(|_| self.deploying)?;
        let s = g.pilot(self.bay.dock, slot)?;
        Some((s.clone(), g.reserves(self.bay.dock).any(|r| r.slot as usize == slot)))
    }
    pub fn deploy_view(&mut self) {
        let dock = self.bay.dock;
        let f = self.fleets[dock].clone();
        let (fac, ink) = (self.faction[dock], faction_ink(self.faction[dock]));
        self.deep_space();
        self.txt(if self.deploying { "SEND A RESERVE" } else { "CHOOSE LEAD SHIP" }, 36.0, 28.0, ink, 4.0);
        let who = format!("{} / P{} / SKIRMISH {}", self.team_name(dock), dock + 1, self.skirmish());
        self.txt_right(&who, 1241.0, 35.0, PAPER, 2.0);
        let (page, pages) = (self.bay.ship / 4, f.ships.len().div_ceil(4));
        for k in 0..4 {
            let (j, x) = (4 * page + k, 29.0 + k as f64 * 308.0);
            let ship = f.ship(j);
            let reserve = ship.and_then(|_| self.reserve(j));
            let ready = ship.is_some() && (!self.deploying || reserve.as_ref().is_some_and(|r| r.1));
            let over = ready && self.hot(x, 91.0, 296.0, 463.0, move |ui| ui.bay.ship = j);
            let chosen = self.bay.ship == j;
            let line = if over { WHITE } else if chosen { ink } else { EDGE };
            self.panel(x, 91.0, 296.0, 463.0, line, rgb(if chosen { 0x163047 } else { 0x0b131e }));
            let Some(b) = ship else {
                self.label(if j >= f.ships.len() { "LOCKED" } else { "EMPTY" }, x + 148.0, 310.0, EDGE, 2.0);
                continue;
            };
            let destroyed = reserve.as_ref().is_some_and(|r| r.0.hp <= 0.0);
            self.c.alpha(if destroyed { 0.55 } else { 1.0 });
            self.label(&format!("{} {}", j + 1, b.title()), x + 148.0, 107.0, if ready { WHITE } else { DIM }, 2.0);
            self.hull_picture(b.id, fac, x + 148.0, 168.0, 68.0, destroyed);
            let state = if ready {
                format!("{} CR / {} {}", b.investment(), b.kills, if b.kills == 1 { "KILL" } else { "KILLS" })
            } else if destroyed {
                String::new()
            } else {
                "EXITING".into()
            };
            self.label(&state, x + 148.0, 211.0, if ready { ink } else { RED }, 2.0);
            if !destroyed {
                self.honors(b.kills, fac, x + 20.0, 143.0);
            }
            if let Some((s, _)) = reserve.filter(|r| r.0.hp > 0.0) {
                self.txt(&format!("HP {}", s.hp.ceil()), x + 14.0, 173.0, WHITE, 2.0);
                self.c.save();
                self.c.scale(2.0);
                self.shield_dial(&s, (x + 253.0) / 2.0, 85.0, 13.0);
                self.c.restore();
            }
            for (row, id) in equipment(b).into_iter().enumerate() {
                let y = 248.0 + 21.0 * row as f64;
                self.txt(list_name(id), x + 14.0, y, if destroyed { rgb(0xa5acb6) } else { item_ink(id) }, 2.0);
                self.txt_right(&format!("L{}", b.levels[id]), x + 280.0, y, if destroyed { rgb(0xa5acb6) } else { ink }, 2.0);
            }
            self.c.alpha(1.0);
            if destroyed {
                self.rect(x + 12.0, 200.0, 272.0, 36.0, rgb(0x20262f));
                self.label("DESTROYED", x + 148.0, 211.0, rgb(0xbcc1cb), 2.0);
            }
        }
        for i in 0..f.ships.len() {
            let ok = f.ship(i).is_some() && (!self.deploying || self.reserve(i).is_some_and(|r| r.1));
            let color = if i == self.bay.ship { ink } else { PAPER };
            self.button_if(ok, &(i + 1).to_string(), [35.0 + i as f64 * 74.0, 564.0, 64.0, 37.0], color, 2.0, move |ui| ui.bay.ship = i);
        }
        self.txt_right(&format!("PAGE {}/{pages}", page + 1), 1230.0, 574.0, DIM, 2.0);
        if let Some(b) = f.ship(self.bay.ship) {
            let gear = Pilot::new(b, dock as u8, 0);
            let keys = [0, 1, 2, 9].map(|k| self.binding(dock, k));
            self.txt(&format!("THRUST {}   TURN {} / {}   JUMP {}", keys[0], keys[1], keys[2], keys[3]), 35.0, 612.0, DIM, 2.0);
            for (k, items) in [&b.w, &b.a].into_iter().enumerate() {
                let one = |id: &Item| {
                    let key = gear.item(*id).map_or(0, |q| q.key as usize);
                    format!("{} {}", cut(&self.binding(dock, key), 5), short_name(*id))
                };
                let text = items.iter().map(one).collect::<Vec<_>>().join("  ");
                let size = if text.len() > 73 { 1.0 } else { 2.0 };
                self.txt(&text, 35.0, 639.0 + k as f64 * 25.0, if k > 0 { ICE } else { WHITE }, size);
            }
            self.button("SELECT", [940.0, 611.0, 309.0, 62.0], ink, 3.0, Ui::dispatch);
            if self.mode == Mode::Academy {
                self.label("SELECT YOUR RELIEF SHIP TO RESUME FLIGHT", 640.0, 65.0, GOLD, 2.0);
                self.glow_box(938.0, 609.0, 313.0, 66.0);
            }
        }
    }
    /// A star for each kill, up to five.
    pub fn honors(&mut self, kills: u32, fac: u8, x: f64, y: f64) {
        for i in 0..kills.min(5) {
            let u = x + 14.0 * f64::from(i);
            if fac > 0 {
                self.star(u, y, 5.0, RED);
                self.rect(u - 3.0, y - 3.0, 7.0, 7.0, ORANGE);
                self.rect(u - 1.0, y - 1.0, 3.0, 3.0, GOLD);
            } else {
                self.star(u, y, 5.0, ICE);
                self.rect(u - 1.0, y - 2.0, 3.0, 5.0, ICE);
                self.rect(u - 2.0, y - 1.0, 5.0, 3.0, WHITE);
            }
        }
    }
}

/// Everything that a ship has, in the order of its keys and then of the list.
fn equipment(b: &Ship) -> Vec<Item> {
    b.w.iter().chain(&b.a).chain(list(2).iter().filter(|i| b.levels[**i] > 0)).copied().collect()
}

/// Puts a target where the player looks, if there is room.
fn place_in_front(g: &mut Game, i: usize) {
    let p = g.ship(0).clone();
    for k in 0..24 {
        let a = p.angle + f64::from(k) * TAU / 24.0;
        let spot = Point { x: wrap(p.x + 255.0 * a.cos(), W), y: wrap(p.y + 255.0 * a.sin(), H) };
        let blocked = g.bodies.iter().any(|b| frame(b.at(), spot).d < b.r + 65.0)
            || g.ships().enumerate().any(|(j, b)| j != i && frame(b.at(), spot).d < 95.0);
        if !blocked {
            let s = g.ship_mut(i);
            (s.x, s.y) = (spot.x, spot.y);
            g.ship_mut(0).angle = a;
            return;
        }
    }
}
