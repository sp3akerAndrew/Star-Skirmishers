//! The state of the client, the keys, the clock, and the order of the screens.
use crate::canvas::{rgb, Canvas, Ink};
use crate::draw::*;
use crate::effects::{Burst, Effect, Particle};
use crate::feedback::Feedback;
#[cfg(feature = "measure")]
use crate::measure;
use crate::modes::{Preferences, Setup};
use crate::online::Online;
use crate::platform::{self, random};
use crate::sound::Sound;
use crate::training::{Demo, Outcome, Training};
use shared::catalog::{Item, INTERCEPTOR};
use shared::combat::{Cue, Event, Game, Keys, Options};
use shared::cpu::autopilot;
use shared::fleet::{build_cpu, income, standing, Fleet, Seen, Standing, STYLES, TIE};
use shared::math::DT;
use std::collections::{BTreeMap, HashSet};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Screen {
    Home, Local, Skill, Modes, Config, Academy, Brief, Lesson, Settings, Guide, Controls, Choose, Bay, Deploy, Pass, Ready, ResumeReady, Launch,
    Fight, Results, Pause, Quit, Online, Pilot, Code, Lobby, Waiting, Over, Report,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mode {
    Standard,
    Custom,
    Sandbox,
    Academy,
    Online,
}

pub struct Target {
    pub area: [f64; 4],
    pub act: Box<dyn FnOnce(&mut Ui)>,
}

/// What a pilot does after the other one has looked away.
#[derive(Clone, Copy, Debug)]
pub enum Task {
    Design,
    /// Sends a reserve in the middle of a fight.
    Deploy,
    Edit,
}
pub struct Draft {
    pub undo: Vec<(Fleet, usize)>,
    pub base: Fleet,
    pub slot: usize,
}
/// Equipment that one side has seen on an enemy ship.
#[derive(Clone, Debug, PartialEq)]
pub struct Report {
    pub name: String,
    pub hull: u8,
    pub items: u32,
}

pub const ACTIONS: usize = shared::KEY_COUNT as usize;
const DEFAULT_KEYS: [[&str; ACTIONS]; 2] = [
    ["KeyW", "KeyA", "KeyD", "KeyF", "KeyG", "KeyH", "KeyT", "KeyV", "KeyB", "Digit1", "KeyC", "KeyS"],
    [
        "ArrowUp", "ArrowLeft", "ArrowRight", "Numpad4", "Numpad5", "Numpad6", "Numpad8", "Numpad1", "Numpad2", "NumpadSubtract", "Numpad3",
        "ArrowDown",
    ],
];
const RESERVED: [&str; 4] = ["Escape", "Tab", "KeyM", "Backquote"];

pub struct Ui {
    pub c: Canvas,
    pub sound: Sound,
    pub targets: Vec<Target>,
    pub mouse: (f64, f64),
    /// Seconds since the start, for animations.
    pub clock: f64,
    /// Time not yet played by the simulation.
    pub accum: f64,
    pub timer: f64,
    pub dots: Vec<[f64; 3]>,

    pub screen: Screen,
    pub last_screen: Screen,
    pub paused_at: Screen,
    pub mode: Mode,
    /// One player in front of this screen.
    pub solo: bool,
    pub skill: u8,
    pub rounds: usize,
    pub setup: Setup,
    pub previous_setup: Setup,
    pub return_range: bool,
    pub prefs: Preferences,

    pub faction: [u8; 2],
    pub fleets: Vec<Fleet>,
    /// The winner of each skirmish so far, or `TIE`.
    pub record: Vec<u8>,
    /// Of the skirmish that ended last. Nobody wins if both fleets are gone.
    pub winner: Option<u8>,
    pub queue: Vec<usize>,
    pub open: [usize; 2],
    pub style: usize,
    pub seen: Seen,
    pub hand: Option<(usize, Task, &'static str)>,
    pub selections: [Option<u8>; 2],
    pub drafts: [Option<Draft>; 2],
    pub replacements: [Option<usize>; 2],
    pub deploying: bool,
    pub game: Option<Game>,
    /// Enemy ships by slot, or by hull and name in an online match.
    pub intel: [BTreeMap<String, Report>; 2],

    pub bay: crate::bay::Bay,
    pub training: Training,
    pub completed: Vec<usize>,
    pub demo: Option<Demo>,
    /// When the current demonstration began.
    pub demo_start: f64,

    pub particles: Vec<Particle>,
    pub bursts: Vec<Burst>,
    pub rumble: f64,
    pub camera: Camera,
    pub hazards: Hazards,

    pub bindings: [Vec<String>; 2],
    /// For the extra slots of the sandbox.
    pub extra_keys: Vec<String>,
    pub keys: HashSet<String>,
    /// Pressed since the last step, even if already released.
    pub pending: HashSet<String>,
    /// What is really held down. Unlike `keys`, a change of screen does not empty it.
    pub pressed: HashSet<String>,
    pub capture: Option<(usize, usize)>,

    pub online: Online,
    pub feedback: Feedback,
    /// How long the key that is being handled has waited, in milliseconds, if the client knows.
    pub key_late: f64,
    /// Whether a graphics chip draws the pictures, for the log.
    pub graphics_chip: bool,
    /// Whether pictures go to the screen without waiting for the rest of the page.
    pub direct: bool,
    #[cfg(feature = "measure")]
    pub bench: crate::measure::Bench,
}

fn default_keys() -> [Vec<String>; 2] {
    DEFAULT_KEYS.map(|row| row.map(String::from).to_vec())
}
fn saved_keys() -> Option<[Vec<String>; 2]> {
    complete_keys(serde_json::from_str(&platform::load("ss11-bindings")?).ok()?)
}
/// Older versions saved fewer keys. The new ones get their usual key, or another one if that is taken.
fn complete_keys(mut rows: [Vec<String>; 2]) -> Option<[Vec<String>; 2]> {
    for i in 0..2 {
        while (10..ACTIONS).contains(&rows[i].len()) {
            let usual = DEFAULT_KEYS[i][rows[i].len()];
            let free = [usual, "KeyZ", "KeyX", "KeyQ", "Digit9", "KeyU"].into_iter().find(|k| !rows.iter().flatten().any(|r| r == k))?;
            rows[i].push(free.into());
        }
    }
    let all: HashSet<&String> = rows.iter().flatten().collect();
    let good = rows.iter().all(|r| r.len() == ACTIONS) && all.len() == 2 * ACTIONS && !all.iter().any(|k| RESERVED.contains(&k.as_str()));
    good.then_some(rows)
}
fn spare_keys(bindings: &[Vec<String>; 2]) -> Vec<String> {
    let first = "QERYUIOPJNXZC".chars().map(|c| format!("Key{c}")).chain(["Space".into()]);
    let letters = ('A'..='Z').filter(|c| !"KLM".contains(*c)).map(|c| format!("Key{c}"));
    let digits = "1234567890".chars().map(|c| format!("Digit{c}"));
    let others = ["Comma", "Period", "Slash", "Minus", "Equal", "Semicolon"].map(String::from);
    let mut keys: Vec<String> = Vec::new();
    for k in first.chain(letters).chain(digits).chain(others) {
        if !keys.contains(&k) && !bindings.iter().flatten().any(|b| *b == k) {
            keys.push(k);
        }
    }
    keys.truncate(17);
    keys
}
/// The letter or digit of a key.
pub fn character(code: &str) -> Option<char> {
    let c = code.strip_prefix("Key").or_else(|| code.strip_prefix("Digit")).or_else(|| code.strip_prefix("Numpad"))?;
    c.chars().next().filter(|x| c.len() == 1 && x.is_ascii_alphanumeric())
}

impl Ui {
    pub fn new() -> Ui {
        let bindings = saved_keys().unwrap_or_else(default_keys);
        let prefs = Preferences::load();
        let mut sound = Sound::new();
        sound.volume = f64::from(prefs.sound) / 100.0;
        Ui {
            c: Canvas::new(), sound, targets: Vec::new(), mouse: (-2.0, -2.0), clock: 0.0, accum: 0.0, timer: 0.0, dots: new_dots(),
            screen: Screen::Home, last_screen: Screen::Home, paused_at: Screen::Fight, mode: Mode::Standard, solo: true, skill: 1, rounds: 5,
            setup: Setup::custom(), previous_setup: Setup::custom(), return_range: false, prefs, faction: [0, 1],
            fleets: Vec::new(), record: Vec::new(), winner: None, queue: Vec::new(), open: [0; 2], style: 0, seen: Seen::default(), hand: None,
            selections: [Some(0), None], drafts: [None, None], replacements: [None; 2], deploying: false, game: None,
            intel: Default::default(), bay: crate::bay::Bay::new(), training: Training::default(), completed: crate::training::completed(),
            demo: None, demo_start: 0.0, particles: Vec::new(), bursts: Vec::new(), rumble: 0.0, camera: Camera { fresh: true, ..Camera::at(0.0, 0.0, 1.0) },
            hazards: Hazards::default(), extra_keys: spare_keys(&bindings), bindings, keys: HashSet::new(), pending: HashSet::new(),
            pressed: HashSet::new(), capture: None, online: Online::new(), feedback: Feedback::new(), key_late: 0.0, graphics_chip: true, direct: false,
            #[cfg(feature = "measure")]
            bench: Default::default(),
        }
    }

    pub fn standing(&self) -> Standing {
        standing(&self.record, self.rounds)
    }
    /// The number of the current skirmish. Ties do not count.
    pub fn skirmish(&self) -> usize {
        self.standing().played + 1
    }
    pub fn mute(&mut self) {
        self.sound.on = !self.sound.on;
        self.sound.beep(540.0, 380.0, 0.12, 0.05);
    }
    pub fn show_game(&mut self, game: Game) {
        self.camera.fresh = true;
        self.hazards = Hazards::default();
        self.game = Some(game);
    }

    /// Opens another screen.
    pub fn go(&mut self, next: Screen) {
        self.end_log(next);
        if matches!(next, Screen::Launch | Screen::Home) || next == Screen::Fight && !matches!(self.screen, Screen::Pause | Screen::Lesson) {
            self.bursts.clear();
            self.rumble = 0.0;
        }
        if next == Screen::Home {
            if self.mode == Mode::Online {
                self.close_online();
            }
            self.mode = Mode::Standard;
            self.rounds = 5;
            self.setup = Setup::custom();
            self.return_range = false;
            self.bay.modal = None;
            self.game = None;
        }
        self.screen = next;
        self.targets.clear();
        self.keys.clear();
        self.pending.clear();
        self.accum = 0.0;
        if self.mode == Mode::Online && next == Screen::Fight {
            // The online fight does not wait, so a key held since the countdown counts at once.
            self.keys.clone_from(&self.pressed);
        }
        platform::show_touch(next == Screen::Fight && self.solo);
        platform::show_box(next == Screen::Report);
    }

    // Keys

    /// The short name of a key on screen.
    pub fn binding(&self, i: usize, k: usize) -> String {
        let code = self.bindings[i].get(k).or_else(|| self.extra_keys.get(k.wrapping_sub(ACTIONS))).map_or("?", String::as_str);
        let short = match code {
            "Mouse0" => "LMB", "Mouse1" => "MMB", "Mouse2" => "RMB", "Mouse3" => "MB4", "Mouse4" => "MB5", "Space" => "SPACE", "Backspace" => "BKSP", "BracketLeft" => "LBRK", "BracketRight" => "RBRK", "ControlLeft" => "LCTRL",
            "ControlRight" => "RCTRL", "Semicolon" => "SEMI", "Backslash" => "BSL", "Slash" => "SL", "Period" => "DOT", "Comma" => "CMMA",
            "Quote" => "QUOT", "Backquote" => "TICK", "CapsLock" => "CAPS", "Delete" => "DEL", "NumpadAdd" => "N+", "NumpadSubtract" => "N-",
            "NumpadEnter" => "NENT", "NumpadDecimal" => "N.", "AltLeft" => "LALT", "AltRight" => "RALT", "ShiftLeft" => "LSHFT",
            "ShiftRight" => "RSHFT",
            _ => "",
        };
        if !short.is_empty() {
            return short.into();
        }
        let name = ["Key", "Arrow", "Digit"].iter().find_map(|p| code.strip_prefix(p)).unwrap_or(code);
        name.replace("Numpad", "N").to_uppercase()
    }
    fn save_keys(&mut self) {
        self.extra_keys = spare_keys(&self.bindings);
        platform::store("ss11-bindings", &serde_json::json!(self.bindings).to_string());
    }
    fn bind(&mut self, code: &str) {
        let Some((i, j)) = self.capture.take() else { return };
        let old = self.bindings[i][j].clone();
        for k in self.bindings.iter_mut().flatten().filter(|k| *k == code) {
            k.clone_from(&old);
        }
        self.bindings[i][j] = code.into();
        self.save_keys();
    }
    fn held(&self, k: &str) -> bool {
        self.keys.contains(k) || self.pending.contains(k)
    }
    /// The keys of one pilot as bits.
    pub fn read_keys(&self, i: usize) -> Keys {
        #[cfg(feature = "measure")]
        if self.bench.online {
            return self.bench.keys;
        }
        let mut keys = 0;
        for (j, k) in self.bindings[i].iter().enumerate() {
            if self.held(k) || self.solo && self.held(&self.bindings[1][j]) || self.held(&format!("{i}touch{j}")) {
                keys |= 1 << j;
            }
        }
        for (j, k) in ["KeyK", "KeyL"].iter().enumerate() {
            if (i > 0 || self.solo) && self.held(k) && !self.bindings.iter().flatten().any(|b| b == k) {
                keys |= 1 << (j + 3);
            }
        }
        if self.mode == Mode::Sandbox {
            for (j, k) in self.extra_keys.iter().enumerate() {
                keys |= Keys::from(self.held(k)) << (ACTIONS + j);
            }
        }
        keys
    }
    pub fn touch(&mut self, key: u8, down: bool) {
        let k = format!("0touch{key}");
        if down {
            self.sound.unlock();
            self.pending.insert(k.clone());
            self.keys.insert(k);
        } else {
            self.keys.remove(&k);
        }
    }
    pub fn key_down(&mut self, code: &str, repeat: bool) {
        self.pressed.insert(code.into());
        if !repeat {
            self.log_key(code, 1);
        } else if self.screen == Screen::Fight && !self.keys.contains(code) {
            self.log_key(code, 2);
        }
        let any = |keys: [&str; 2]| keys.iter().any(|k| self.pressed.contains(*k));
        if repeat || any(["SuperLeft", "SuperRight"]) || code == "F11" || code == "F12" {
            return;
        }
        if (any(["ControlLeft", "ControlRight"]) || any(["AltLeft", "AltRight"])) && self.screen != Screen::Fight && self.capture.is_none() {
            return;
        }
        self.sound.unlock();
        self.key_action(code);
    }
    pub fn key_up(&mut self, code: &str) {
        self.keys.remove(code);
        self.pressed.remove(code);
        self.log_key(code, 0);
    }
    pub fn lost_focus(&mut self) {
        #[cfg(feature = "measure")]
        if self.bench.on {
            return;
        }
        self.keys.clear();
        self.pending.clear();
        self.pressed.clear();
        self.log_event(&["focus lost"]);
        if self.mode != Mode::Online && matches!(self.screen, Screen::Launch | Screen::Fight) {
            self.pause();
        }
    }
    fn key_action(&mut self, code: &str) {
        if self.screen == Screen::Report {
            return self.report_key(code);
        }
        if self.screen == Screen::Bay && self.bay_name_key(code) {
            return;
        }
        if self.capture.is_some() {
            if matches!(code, "Escape" | "Tab") {
                self.capture = None;
            } else if !RESERVED.contains(&code) {
                self.bind(code);
            }
            return;
        }
        if self.mode == Mode::Online && self.online_key(code) {
            return;
        }
        if code == "KeyM" {
            return self.mute();
        }
        if code == "Tab" {
            return if self.screen == Screen::Controls { self.go(self.last_screen) } else { self.controls() };
        }
        if matches!(code, "Enter" | "NumpadEnter") {
            match self.screen {
                Screen::Results => return self.next_outcome(),
                Screen::ResumeReady => return self.resume_battle(),
                Screen::Brief => return self.begin_lesson(),
                Screen::Deploy if self.mode == Mode::Academy => return self.dispatch(),
                Screen::Lesson if self.training.passed => return self.next_lesson(),
                _ => {}
            }
        }
        match self.screen {
            Screen::Choose => return self.choose_key(code),
            Screen::Bay => self.bay_key(code),
            _ => {}
        }
        if code == "Escape" {
            return self.escape();
        }
        match (self.screen, code) {
            (Screen::Home, "Enter") => self.go(Screen::Local),
            (Screen::Home, "Space") => self.go(Screen::Modes),
            (Screen::Fight, "Backquote") => self.pause(),
            (Screen::Fight, _) => {
                self.keys.insert(code.into());
                self.pending.insert(code.into());
            }
            _ => {}
        }
    }
    fn escape(&mut self) {
        match self.screen {
            Screen::Bay if self.bay.modal.is_some() => self.bay.modal = None,
            Screen::Controls => self.go(self.last_screen),
            Screen::Config if self.return_range => self.cancel_config(),
            Screen::Guide => self.leave_guide(),
            Screen::Local | Screen::Settings | Screen::Academy | Screen::Online | Screen::Modes | Screen::Config
            | Screen::Skill | Screen::Over => self.go(Screen::Home),
            Screen::Lesson | Screen::Brief => self.go(Screen::Academy),
            Screen::Fight if self.mode == Mode::Sandbox => self.go(Screen::Bay),
            Screen::Fight if self.mode == Mode::Academy => self.go(Screen::Lesson),
            Screen::Quit => self.go(Screen::Pause),
            Screen::Home | Screen::Results | Screen::Lobby => {}
            _ => self.pause(),
        }
    }
    fn leave_guide(&mut self) {
        self.go(if self.mode == Mode::Academy { Screen::Academy } else { Screen::Home });
    }
    fn choose_key(&mut self, code: &str) {
        match code {
            "Escape" => return self.leave_choice(),
            "Enter" => return self.start_selected(),
            "KeyR" if self.solo && self.mode != Mode::Online => return self.pick_side(1, None),
            _ => {}
        }
        if let Some(k) = ["KeyA", "KeyD", "ArrowLeft", "ArrowRight"].iter().position(|k| *k == code) {
            let i = if self.mode == Mode::Online { 0 } else { k / 2 };
            let from = self.selections[i].unwrap_or(0);
            self.pick_side(i, Some((from + if k % 2 == 1 { 1 } else { 3 }) % 4));
        }
    }

    // Pointer

    fn underneath(&self) -> Option<usize> {
        let (x, y) = self.mouse;
        self.targets.iter().rposition(|t| x >= t.area[0] && x < t.area[0] + t.area[2] && y >= t.area[1] && y < t.area[1] + t.area[3])
    }
    pub fn over_target(&self) -> bool {
        self.underneath().is_some()
    }
    /// A button of the mouse, with the numbers that browsers use: 0 left, 1 middle, 2 right, 3 and 4 on the side.
    pub fn mouse_down(&mut self, button: u8) {
        let code = format!("Mouse{button}");
        if button > 4 {
        } else if self.capture.is_some() {
            self.bind(&code);
        } else if self.screen != Screen::Fight || button == 0 && self.over_target() {
            if button == 0 {
                self.click();
            }
        } else {
            self.sound.unlock();
            self.log_key(&code, 1);
            self.pressed.insert(code.clone());
            self.pending.insert(code.clone());
            self.keys.insert(code);
        }
    }
    pub fn mouse_up(&mut self, button: u8) {
        let code = format!("Mouse{button}");
        if self.pressed.remove(&code) {
            self.keys.remove(&code);
            self.log_key(&code, 0);
        }
    }
    pub fn click(&mut self) {
        self.sound.unlock();
        if let Some(i) = self.underneath() {
            let t = self.targets.swap_remove(i);
            self.targets.clear();
            self.sound.noise(1200.0, 0.046, 0.06, 0.0, 75.0);
            (t.act)(self);
        }
    }

    // The order of a match

    pub fn choose(&mut self, cpu: bool) {
        self.solo = cpu;
        self.selections = [Some(0), if cpu { None } else { Some(1) }];
        self.go(Screen::Choose);
    }
    fn leave_choice(&mut self) {
        match self.mode {
            Mode::Online => self.pause(),
            Mode::Standard => self.go(if self.solo { Screen::Skill } else { Screen::Local }),
            _ => self.go(Screen::Config),
        }
    }
    fn pick_side(&mut self, i: usize, faction: Option<u8>) {
        self.selections[i] = faction;
        let n = faction.map_or(-1.0, f64::from);
        self.sound.beep(260.0 + i as f64 * 120.0, 370.0 + 80.0 * n, 0.07, 0.025);
    }
    pub fn start_selected(&mut self) {
        if self.mode == Mode::Online { self.online_pick() } else { self.start() }
    }

    /// A new match with the chosen factions.
    pub fn start(&mut self) {
        self.bay.modal = None;
        self.intel = Default::default();
        self.faction = self.selections.map(|s| s.unwrap_or_else(|| (random() * 4.0) as u8));
        self.record.clear();
        let custom = self.mode == Mode::Custom;
        let (cap, slots) = if custom { (self.setup.cap, self.setup.slots as usize) } else { (2000, 6) };
        self.fleets = self.faction.iter().map(|f| Fleet::new(cap, slots, false, Some(*f))).collect();
        if self.mode == Mode::Sandbox {
            self.fleets[0] = Fleet { cash: 99999, ..Fleet::new(99999, 1, self.setup.free, Some(self.faction[0])) };
            return self.start_bay(0);
        }
        self.style = (random() * STYLES as f64) as usize;
        self.seen = Seen::default();
        self.next_round();
    }
    fn next_round(&mut self) {
        self.game = None;
        for i in 0..2 {
            let first = self.record.is_empty() && self.mode == Mode::Custom;
            self.fleets[i].cash += if first { self.setup.credits } else { income(&self.record, i as u8) };
        }
        if self.solo {
            build_cpu(&mut self.fleets[1], self.style, self.record.len() + 1, self.seen, self.skill);
            self.open[1] = self.fleets[1].first().unwrap_or(0);
        }
        self.queue = if self.solo { vec![0] } else if self.standing().played % 2 == 1 { vec![1, 0] } else { vec![0, 1] };
        self.drafts = [None, None];
        self.replacements = [None; 2];
        self.next_pilot();
    }
    fn next_pilot(&mut self) {
        if self.queue.is_empty() {
            return self.go(Screen::Ready);
        }
        let i = self.queue.remove(0);
        self.hand_off(i, Task::Design, "DESIGN BAY");
    }
    /// With two pilots at one screen, the other one has to look away first.
    fn hand_off(&mut self, i: usize, task: Task, place: &'static str) {
        if self.solo {
            return self.run_task(i, task);
        }
        self.hand = Some((i, task, place));
        self.go(Screen::Pass);
    }
    fn run_task(&mut self, i: usize, task: Task) {
        match task {
            Task::Design => self.start_bay(i),
            Task::Deploy => self.deploy_screen(i, true),
            Task::Edit => {
                self.start_bay(i);
                if let Some(d) = self.drafts[i].take() {
                    self.bay.base = d.base;
                    self.bay.undo = d.undo;
                    self.select_ship(d.slot);
                }
            }
        }
    }
    pub fn deploy_screen(&mut self, i: usize, mid: bool) {
        self.bay.dock = i;
        self.deploying = mid;
        let first = if mid { self.game.as_ref().and_then(|g| g.reserves(i).next()).map(|s| s.slot as usize) } else { self.fleets[i].first() };
        self.select_ship(first.unwrap_or(0));
        self.go(Screen::Deploy);
    }
    /// The chosen lead or reserve ship is final.
    pub fn dispatch(&mut self) {
        let (dock, slot) = (self.bay.dock, self.bay.ship);
        if self.mode == Mode::Online {
            return self.online_dispatch();
        }
        if self.mode == Mode::Academy && self.deploying {
            if let Some(g) = self.game.as_mut().filter(|g| g.need.contains(&0)) {
                if g.replace(0, slot) {
                    g.shots.clear();
                    self.training.stage = 1;
                    self.go(Screen::Fight);
                }
            }
            return;
        }
        if self.deploying {
            self.replacements[dock] = Some(slot);
            match self.next_need() {
                Some(next) => self.ask_replacement(next),
                None => self.go(Screen::ResumeReady),
            }
        } else {
            self.drafts[dock] = Some(Draft { undo: std::mem::take(&mut self.bay.undo), base: self.bay.base.clone(), slot });
            self.open[dock] = slot;
            self.next_pilot();
        }
    }
    fn needs(&self) -> Vec<usize> {
        self.game.as_ref().map(|g| g.need.iter().map(|i| *i as usize).collect()).unwrap_or_default()
    }
    fn next_need(&self) -> Option<usize> {
        self.needs().into_iter().find(|i| self.replacements[*i].is_none())
    }
    fn ask_replacement(&mut self, i: usize) {
        if self.solo && i == 1 {
            self.replacements[1] = self.game.as_ref().and_then(|g| g.reserves(1).next()).map(|s| s.slot as usize);
            return self.replacement();
        }
        self.hand_off(i, Task::Deploy, "REINFORCEMENT");
    }
    fn replacement(&mut self) {
        if let Some(i) = self.next_need() {
            return self.ask_replacement(i);
        }
        if !self.solo || self.replacements[0].is_some() { self.go(Screen::ResumeReady) } else { self.resume_battle() }
    }
    fn resume_battle(&mut self) {
        for i in self.needs() {
            if let (Some(g), Some(slot)) = (&mut self.game, self.replacements[i]) {
                g.replace(i as u8, slot);
            }
        }
        self.replacements = [None; 2];
        self.launch();
    }
    fn edit_draft(&mut self, i: usize) {
        self.hand_off(i, Task::Edit, "SHIP DESIGN");
    }
    fn begin(&mut self) {
        self.fleets.iter_mut().for_each(Fleet::commit);
        let seed = (random() * 4_294_967_296.0) as u32;
        let game = Game::new(&[&self.fleets[0], &self.fleets[1]], &self.open, seed, self.world_options());
        self.show_game(game);
        self.particles.clear();
        self.launch();
    }
    fn world_options(&self) -> Options {
        if self.mode != Mode::Custom {
            return Options::default();
        }
        Options { rocks: self.setup.rocks as u32, moon: [None, Some(true), Some(false)][self.setup.moon as usize], ..Options::default() }
    }
    fn launch(&mut self) {
        self.camera = Camera { fresh: true, ..Camera::at(0.0, 0.0, 1.0) };
        self.timer = 2.5;
        self.go(Screen::Launch);
    }
    fn finished(&mut self) {
        let Some(g) = &self.game else { return };
        self.seen.items |= g.seen[0];
        let cpu = &g.intel[1];
        if g.winner == Some(0) && cpu.hull == Some(INTERCEPTOR) && (cpu.far >= 15.0 || cpu.closing > 4.0 && cpu.taken > cpu.dealt) {
            self.seen.outranged = true;
        }
        self.winner = g.winner;
        self.record.push(g.winner.unwrap_or(TIE));
        self.go(Screen::Results);
    }
    fn next_outcome(&mut self) {
        if self.mode == Mode::Online {
            self.online_next();
        } else if self.standing().complete {
            self.choose(self.solo);
        } else {
            self.next_round();
        }
    }
    /// Notes what each side has seen of the other, and keeps the kills with the ships of the fleet.
    pub fn remember(&mut self, g: &Game) {
        if matches!(self.mode, Mode::Sandbox | Mode::Academy) {
            return;
        }
        let online = self.mode == Mode::Online;
        for s in g.ships() {
            let (name, hull) = (s.build.title().to_string(), s.hull());
            let key = if online { format!("{hull}{name}") } else { s.slot.to_string() };
            let mut own = 0;
            for q in s.gear() {
                own |= q.id.bit();
            }
            let fresh = Report { name, hull, items: 0 };
            let log = &mut self.intel[1 - usize::from(s.team).min(1)];
            let report = log.entry(key).or_insert_with(|| fresh.clone());
            if (&report.name, report.hull) != (&fresh.name, hull) {
                *report = fresh;
            }
            report.items |= s.shown & own;
        }
        if !online {
            for p in &g.pilots {
                if let Some(ship) = self.fleets.get_mut(p.team as usize).and_then(|f| f.ships.get_mut(p.slot as usize)).and_then(Option::as_mut) {
                    ship.kills = p.build.kills;
                }
            }
        }
    }
    pub fn controls(&mut self) {
        self.last_screen = match (self.screen, self.mode) {
            (Screen::Fight, Mode::Academy) => Screen::Lesson,
            (Screen::Fight, _) => Screen::Pause,
            (other, _) => other,
        };
        if self.screen == Screen::Fight {
            self.paused_at = Screen::Fight;
        }
        self.capture = None;
        self.go(Screen::Controls);
    }
    pub fn pause(&mut self) {
        if self.mode == Mode::Academy {
            self.go(Screen::Lesson);
        } else if self.screen == Screen::Pause {
            self.go(self.paused_at);
        } else {
            self.paused_at = self.screen;
            self.go(Screen::Pause);
        }
    }

    // The clock

    /// One picture. `sec` is the time since the last one.
    pub fn frame(&mut self, sec: f64) {
        // On a slow screen the three seconds after a loss still take three seconds.
        let after = self.screen == Screen::Fight && self.mode != Mode::Online && self.game.as_ref().is_some_and(|g| g.after.is_some());
        let time = sec.clamp(0.0, if after { 3.0 } else { 0.1 });
        let sec = time.min(0.1);
        for (key, down) in platform::touched() {
            self.touch(key, down);
        }
        self.clock += time;
        #[cfg(feature = "measure")]
        self.bench_frame();
        self.poll_online();
        self.poll_feedback();
        #[cfg(feature = "measure")]
        measure::lap(measure::Step::Network);
        self.tick(time);
        self.log_picture(sec);
        #[cfg(feature = "measure")]
        measure::lap(measure::Step::Effects);
        self.draw(sec);
        #[cfg(feature = "measure")]
        measure::lap(measure::Step::Picture);
        platform::publish_state(|| self.state().to_string());
    }
    /// What tests need to know. They cannot read it from the picture.
    fn state(&self) -> serde_json::Value {
        let ships: Vec<_> = self.game.iter().flat_map(Game::ships).map(|s| serde_json::json!([s.x, s.y, s.angle, s.hp, s.energy])).collect();
        serde_json::json!({
            "mode": format!("{:?}", self.mode), "screen": format!("{:?}", self.screen), "ships": ships, "winner": self.winner, "record": self.record,
            "slot": self.bay.ship, "credits": self.fleets.first().map(|f| f.cash), "particles": self.particles.len(), "online": self.online.state(),
            "feedback": self.feedback.state(),
        })
    }
    pub fn tick(&mut self, mut sec: f64) {
        if self.screen == Screen::Launch {
            let n = self.timer.ceil();
            self.timer -= sec;
            if self.timer <= 0.0 {
                sec = -self.timer;
                self.go(Screen::Fight);
                self.sound.beep(418.0, 880.0, 0.24, 0.085);
            } else if self.timer.ceil() != n {
                self.sound.beep(300.0, 300.0, 0.1, 0.04);
            }
        }
        if self.screen != Screen::Fight {
            return;
        }
        if self.mode == Mode::Online { self.online_fight(sec) } else { self.play(sec) }
        if self.screen == Screen::Fight {
            self.move_particles(sec);
        }
    }
    /// How many steps of the rules to play for a picture after `sec` seconds. The time between two pictures varies a little,
    /// and a remainder close to a full step would turn a steady 2, 2, 2 into 2, 1, 3, which looks like a stutter. So this
    /// allows the clock to be off by up to half a step.
    pub fn steps(&mut self, sec: f64) -> u32 {
        self.accum += sec;
        let usual = (sec / DT).round();
        let rest = self.accum - usual * DT;
        let steps = if (-0.5 * DT..1.5 * DT).contains(&rest) { usual } else { (self.accum / DT).floor().max(0.0) };
        self.accum -= steps * DT;
        steps as u32
    }
    fn play(&mut self, sec: f64) {
        let Some(mut g) = self.game.take() else { return };
        let mut lesson = None;
        for _ in 0..self.steps(sec) {
            let first = self.read_keys(0);
            #[cfg(feature = "measure")]
            let first = if self.bench.on { measure::lap(measure::Step::Effects); autopilot(&mut g, 0, 1) } else { first };
            let second = if self.solo { 0 } else { self.read_keys(1) };
            self.pending.clear();
            match self.mode {
                Mode::Academy => lesson = self.train_step(&mut g, first),
                Mode::Sandbox => {
                    let mut keys = vec![first];
                    for i in 1..g.active.len() {
                        let idle = g.ship(i).dummy || self.setup.behavior == 0;
                        keys.push(if idle { 0 } else { autopilot(&mut g, i, self.skill) });
                    }
                    g.step(&keys);
                }
                _ => {
                    let second = if self.solo { autopilot(&mut g, 1, self.skill) } else { second };
                    #[cfg(feature = "measure")]
                    measure::lap(measure::Step::Pilot);
                    g.step(&[first, second]);
                    #[cfg(feature = "measure")]
                    measure::lap(measure::Step::Simulation);
                }
            }
            // Only the pilot hears that a weapon is ready or a key does nothing. Two at one computer hear both.
            let heard = |e: &&Event| !self.solo || e.team == 0 || !matches!(e.cue, Cue::Reload | Cue::Denied);
            let news = g.events.iter().filter(heard).map(|e| Effect::of(e, &g)).collect();
            g.events.clear();
            self.effects(news);
            #[cfg(feature = "measure")]
            if self.bench.on {
                if self.bench_replace(&mut g) {
                    continue;
                }
                self.game = Some(g);
                return;
            }
            if lesson.is_some() || g.done || !g.need.is_empty() {
                break;
            }
        }
        let (done, stop) = (g.done, !g.need.is_empty());
        if done || stop {
            self.remember(&g);
        }
        self.game = Some(g);
        match lesson {
            Some(Outcome::Passed) => self.pass_lesson(),
            Some(Outcome::Deploy) => self.deploy_screen(0, true),
            Some(Outcome::Failed) => {
                self.training.failed = true;
                self.go(Screen::Lesson);
            }
            None if self.mode == Mode::Academy => {}
            None if done => self.finished(),
            None if stop => self.replacement(),
            None => {}
        }
    }

    pub fn draw(&mut self, sec: f64) {
        self.c.clear();
        self.targets.clear();
        match self.screen {
            Screen::Home => self.home(),
            Screen::Local => self.local_menu(),
            Screen::Skill => self.skill_menu(),
            Screen::Modes => self.modes_menu(),
            Screen::Config => self.config_view(),
            Screen::Academy => self.academy_menu(),
            Screen::Brief => self.brief_view(),
            Screen::Lesson => self.lesson_view(),
            Screen::Settings => self.settings_view(),
            Screen::Guide => self.guide_view(),
            Screen::Controls => self.controls_view(),
            Screen::Choose => self.choose_view(),
            Screen::Bay => self.bay_view(),
            Screen::Deploy => self.deploy_view(),
            Screen::Pass => self.pass_view(),
            Screen::Ready | Screen::ResumeReady => self.ready_view(),
            Screen::Launch => self.launch_view(),
            Screen::Fight => self.fight_view(sec),
            Screen::Results => self.results_view(),
            Screen::Pause => self.pause_view(),
            Screen::Quit => self.quit_view(),
            Screen::Online => self.online_menu(),
            Screen::Pilot => self.pilot_view(),
            Screen::Code => self.code_view(),
            Screen::Lobby => self.lobby_view(),
            Screen::Waiting => self.waiting_view(),
            Screen::Over => self.over_view(),
            Screen::Report => self.report_view(),
        }
        if !matches!(self.screen, Screen::Controls | Screen::Home) {
            let (x, y) = if self.screen == Screen::Fight { (1090.0, 682.0) } else { (1086.0, 687.0) };
            let over = self.hot(x, y, 185.0, 31.0, Ui::controls);
            self.panel(x, y, 185.0, 30.0, if over { WHITE } else { EDGE }, if over { rgb(0x264365) } else { rgb(0x0c1928) });
            self.label("TAB CONTROLS", x + 92.0, y + 9.0, ICE, 2.0);
        }
        if self.mode == Mode::Online {
            self.online_banner();
        }
    }
    fn fight_view(&mut self, sec: f64) {
        if let Some(g) = self.game.take() {
            self.c.save();
            self.c.scale(2.0);
            self.battle(&g, sec);
            self.c.restore();
            self.game = Some(g);
        }
        if self.mode == Mode::Academy {
            self.training_help();
        }
        if self.hot(1080.0, 645.0, 200.0, 36.0, Ui::pause) {
            self.rect(1092.0, 650.0, 176.0, 26.0, crate::canvas::rgba(0xffffff35));
        }
    }

    // Screens of a match

    fn ready_view(&mut self) {
        let mid = self.screen == Screen::ResumeReady;
        let title = if mid { "REINFORCEMENTS READY".into() } else { format!("SKIRMISH {} READY", self.skirmish()) };
        let (sub, back) = if mid {
            ("NO PURCHASES DURING BATTLE", "CHANGE SELECTION")
        } else {
            ("FLEET PURCHASES COMMIT WHEN THE SKIRMISH BEGINS.", "GO BACK TO SHIP DESIGN")
        };
        self.shade_title(&title, sub);
        let begin = if mid { Ui::resume_battle } else { Ui::begin };
        self.button(if mid { "RESUME BATTLE" } else { "BEGIN SKIRMISH" }, [308.0, 240.0, 664.0, 74.0], ICE, 4.0, begin);
        let mut who = if mid { self.needs() } else { vec![0, 1] };
        who.retain(|i| !self.solo || *i == 0);
        for (j, i) in who.into_iter().enumerate() {
            let text = if self.solo { back.into() } else { format!("P{} / {back}", i + 1) };
            self.button(&text, [308.0, 366.0 + j as f64 * 85.0, 664.0, 58.0], PAPER, 3.0, move |ui| {
                if mid { ui.ask_replacement(i) } else { ui.edit_draft(i) }
            });
        }
    }
    fn choose_view(&mut self) {
        let online = self.mode == Mode::Online;
        self.deep_space();
        self.txt("CHOOSE FACTIONS", 46.0, 39.0, WHITE, 5.0);
        let kind = match self.mode {
            Mode::Sandbox => "SANDBOX",
            Mode::Custom => "CUSTOM",
            _ => "STANDARD",
        };
        let rival = if online {
            "ONLINE DUEL".into()
        } else if self.solo {
            format!("VS CPU  {}", crate::modes::SKILLS[self.skill as usize])
        } else {
            "LOCAL DUEL".into()
        };
        self.txt_right(&format!("{kind}  /  {rival}"), 1230.0, 54.0, PAPER, 2.0);
        let sub = if online { "YOUR OPPONENT SEES YOUR FACTION ONCE BOTH ARE CHOSEN." } else { "PICK ONE FLEET PER ROW. BOTH PILOTS CAN FLY THE SAME FACTION." };
        self.txt(sub, 48.0, 100.0, DIM, 2.0);
        for i in 0..4u8 {
            let x = 46.0 + f64::from(i) * 300.0;
            self.faction_card(i, x);
            for j in 0..if online { 1 } else { 2 } {
                let (y, on, hue) = (455.0 + j as f64 * 64.0, self.selections[j] == Some(i), side(j));
                let over = self.hot(x, y, 288.0, 53.0, move |ui| ui.pick_side(j, Some(i)));
                let fill = if on { hue } else if over { rgb(0x233952) } else { rgb(0x0a1425) };
                self.panel(x, y, 288.0, 53.0, if over { WHITE } else if on { hue } else { EDGE }, fill);
                let who = match (j, online) {
                    (0, true) => "YOU",
                    (0, false) => "P1",
                    _ if self.solo => "CPU",
                    _ => "P2",
                };
                self.txt(who, x + 16.0, y + 20.0, if on { DARK } else { hue }, 2.0);
                self.txt(faction_name(i), x + 76.0, y + 20.0, if on { DARK } else if over { WHITE } else { DIM }, 2.0);
                if on {
                    self.label("<", x + 260.0, y + 16.0, DARK, 3.0);
                }
            }
        }
        self.button(if online { "MENU" } else { "BACK" }, [46.0, 606.0, 155.0, 54.0], PAPER, 3.0, Ui::leave_choice);
        let name = |s: Option<u8>| s.map_or("RANDOM", faction_name);
        let first = name(self.selections[0]);
        if online {
            self.label(first, 717.0, 625.0, WHITE, 2.0);
            self.button("PICK FACTION", [924.0, 601.0, 309.0, 64.0], ICE, 3.0, Ui::start_selected);
            return self.txt("LEFT / RIGHT  CHOOSE     ENTER  CONTINUE", 47.0, 693.0, DIM, 2.0);
        }
        if self.solo {
            let (text, ink) = if self.selections[1].is_none() { ("CPU RANDOM  ON", ORANGE) } else { ("RANDOMIZE CPU", PAPER) };
            self.button(text, [220.0, 606.0, 295.0, 54.0], ink, 3.0, |ui| ui.pick_side(1, None));
        }
        self.label(&format!("{first} VS {}", name(self.selections[1])), 717.0, 625.0, WHITE, 2.0);
        self.button("DESIGN FLEET", [924.0, 601.0, 309.0, 64.0], ICE, 3.0, Ui::start_selected);
        let keys = if self.solo { "A / D  P1     LEFT / RIGHT  CPU     R  RANDOM     ENTER  CONTINUE" } else { "A / D  P1     LEFT / RIGHT  P2     ENTER  CONTINUE" };
        self.txt(keys, 47.0, 693.0, DIM, 2.0);
    }
    fn faction_card(&mut self, i: u8, x: f64) {
        let (f, ink, cx) = (&shared::catalog::FACTIONS[i as usize], faction_ink(i), x + 144.0);
        self.panel(x, 139.0, 288.0, 302.0, EDGE, crate::canvas::rgba(0x060d1ee8));
        self.rect(x + 2.0, 139.0, 284.0, 4.0, ink);
        let (k, left) = if i == 0 { (0.62, 207.0) } else { (0.79, 158.0) };
        self.logo(i, cx - left * k, 177.0 - 32.0 * k, k);
        self.c.shade([x + 4.0, 200.0, 280.0, 151.0], 16, |px, py| {
            let d = shared::math::dist(px - cx, py - 277.0);
            ink.fade((37.0 * (1.0 - (d - 4.0) / 125.0).clamp(0.0, 1.0)) as u8)
        });
        for k in 0..45 {
            self.rect(x + 11.0 + f64::from(k * 83 % 265), 208.0 + f64::from(k * 53 % 136), 2.0, 2.0, if k % 4 != 0 { EDGE } else { DIM });
        }
        self.hull_art(0, i, x + 44.0, 270.0, 113.0);
        self.hull_art(2, i, x + 131.0, 275.0, 108.0);
        self.hull_art(1, i, x + 234.0, 273.0, 88.0);
        self.rect(x + 16.0, 355.0, 256.0, 1.0, EDGE);
        self.label(&format!("+ {} I", f.free.info().name), cx, 375.0, JADE, 2.0);
        self.label(f.cost, cx, 406.0, rgb(0xffa684), 2.0);
    }
    fn pass_view(&mut self) {
        let Some((i, task, place)) = self.hand else { return self.go(Screen::Home) };
        self.shade_title(&format!("PASS TO PILOT {}", i + 1), &format!("SKIRMISH {} / {place}", self.skirmish()));
        let f = self.faction[i];
        self.logo(f, 640.0 - if f > 0 { 237.0 } else { 311.0 }, 261.0, 1.5);
        self.label("OTHER PILOT, LOOK AWAY UNTIL THE NEXT HANDOFF.", 640.0, 433.0, DIM, 2.0);
        self.button(&format!("PILOT {} READY", i + 1), [407.0, 516.0, 466.0, 76.0], side(i), 4.0, move |ui| ui.run_task(i, task));
    }
    fn results_view(&mut self) {
        let Standing { score, winner, complete, offer, played } = self.standing();
        let decided = winner.filter(|_| self.winner.is_some() && (offer || complete));
        let (title, sub) = match self.winner {
            None => ("SKIRMISH TIED".into(), "BOTH FLEETS LOST / NO POINT AWARDED / RETURN TO DESIGN BAY".into()),
            Some(w) => {
                let w = w as usize;
                let title = match decided {
                    Some(m) => format!("{} WINS THE MATCH", self.full_name(m as usize)),
                    None => format!("{} WINS THE SKIRMISH", self.full_name(w)),
                };
                (title, format!("SKIRMISH {played} / {} / {} VICTORY", self.full_name(w), self.team_name(w)))
            }
        };
        self.shade_title(&title, &sub);
        for i in 0..2 {
            let x = if i > 0 { 904.0 } else { 376.0 };
            let f = self.faction[i];
            self.logo(f, x - if f > 0 { 158.0 } else { 207.0 }, 207.0, 1.0);
            self.label(&self.full_name(i), x, 284.0, side(i), 2.0);
            self.label(&score[i].to_string(), x, 311.0, side(i), 12.0);
            if !complete {
                self.label(&format!("NEXT GRANT  +{} CR", income(&self.record, i as u8)), x, 439.0, WHITE, 2.0);
            }
        }
        self.label("-", 640.0, 331.0, PAPER, 6.0);
        for k in 0..self.rounds {
            let x = 613.0 - 34.0 * (self.rounds as f64 - 1.0) + 68.0 * k as f64;
            let won = self.record.iter().filter(|w| **w != TIE).nth(k).map(|w| *w as usize);
            self.panel(x, 491.0, 54.0, 14.0, EDGE, won.map_or(DARK, |w| faction_ink(self.faction[w])));
            if let Some(w) = won.filter(|_| self.faction[0] == self.faction[1]) {
                // The same color on both sides: a tab above for the first pilot and below for the second.
                let ink = if w > 0 { GOLD } else { WHITE };
                self.panel(x - 2.0, 488.0, 58.0, 20.0, ink, DARK);
                self.rect(x + 1.0, 491.0, 52.0, 14.0, faction_ink(self.faction[w]));
                self.rect(x + 17.0, if w > 0 { 506.0 } else { 485.0 }, 20.0, 5.0, ink);
                self.label(self.pilot_name(w), x + 27.0, 494.0, DARK, 1.0);
            }
        }
        if self.record.len() > played {
            self.label(&format!("TIES {}", self.record.len() - played), 640.0, 521.0, DIM, 2.0);
        }
        let draw = self.winner.is_none();
        let text = if draw { "NEXT SKIRMISH" } else if complete { "PLAY AGAIN" } else if offer { "CONTINUE FIGHTING" } else { "NEXT SKIRMISH" };
        self.button(text, [141.0, 560.0, 578.0, 65.0], ICE, 4.0, Ui::next_outcome);
        let leave = if offer && !draw { "END MATCH" } else { "MAIN MENU" };
        self.button(leave, [760.0, 560.0, 380.0, 65.0], PAPER, 3.0, |ui| ui.go(Screen::Home));
        if decided.is_some() && !complete {
            self.label(&format!("THE WINNER IS DECIDED. YOU CAN STILL PLAY THROUGH ROUND {}.", self.rounds), 640.0, 648.0, GOLD, 2.0);
        }
    }
    fn controls_view(&mut self) {
        let sub = if self.capture.is_some() {
            "PRESS A KEY OR MOUSE BUTTON. ESC CANCELS. DUPLICATES SWAP."
        } else {
            "SELECT A CONTROL THEN PRESS A KEY OR MOUSE BUTTON. SOLO ACCEPTS BOTH LAYOUTS."
        };
        self.shade_title("CONTROLS", sub);
        self.label("PILOT 1", 649.0, 188.0, ICE, 2.0);
        self.label("PILOT 2", 955.0, 188.0, ORANGE, 2.0);
        let names = [
            "THRUST", "TURN LEFT", "TURN RIGHT", "WEAPON 1", "WEAPON 2", "WEAPON 3", "WEAPON 4", "ABILITY 1", "ABILITY 2", "JUMP", "ABILITY 3",
            "OMNI REVERSE",
        ];
        for (j, t) in names.into_iter().enumerate() {
            let y = 209.0 + j as f64 * 30.0;
            self.txt(t, 193.0, y + 8.0, PAPER, 2.0);
            for i in 0..2 {
                let selected = self.capture == Some((i, j));
                let text = if selected { "KEY / CLICK".into() } else { self.binding(i, j) };
                let ink = if selected { GOLD } else { [ICE, ORANGE][i] };
                self.button(&text, [524.0 + i as f64 * 306.0, y, 250.0, 28.0], ink, 2.0, move |ui| ui.capture = Some((i, j)));
            }
        }
        if self.mode == Mode::Sandbox && self.setup.free {
            let keys = |from: usize, to: usize| (from..to).map(|i| self.binding(0, i + ACTIONS)).collect::<Vec<_>>().join(" ");
            let text = format!("EXTRA WEAPONS  {}    EXTRA ABILITIES  {}", keys(0, 11), keys(11, self.extra_keys.len()));
            self.label(&text, 640.0, 582.0, GOLD, 1.0);
        }
        self.button("BACK", [181.0, 606.0, 240.0, 47.0], PAPER, 2.0, |ui| ui.go(ui.last_screen));
        self.button("DEFAULT KEYS", [494.0, 606.0, 278.0, 47.0], PAPER, 2.0, |ui| {
            ui.capture = None;
            ui.bindings = default_keys();
            ui.save_keys();
        });
        self.sound_button([845.0, 606.0, 245.0, 47.0], 2.0);
    }
    fn sound_button(&mut self, area: [f64; 4], size: f64) {
        let text = if self.sound.on { "SOUND ON" } else { "SOUND OFF" };
        self.button(text, area, PAPER, size, Ui::mute);
    }
    fn guide_view(&mut self) {
        self.shade_title("FLIGHT GUIDE", "WIN THREE SKIRMISHES. DESTROY EVERY ENEMY SHIP TO WIN ONE.");
        let lines = [
            ["01  BUILD", "HULL 250 CR / LEVELS 100, 200, 300, 400. FREE FACTION LEVELS COST NOTHING.", "BUY ANOTHER HULL IN A FREE SLOT OR PUT THE REST INTO YOUR FIRST SHIP."],
            ["02  REFIT", "SAVE UNSPENT CREDITS. UNDO DRAFT PURCHASES FOR FREE. BEGIN SKIRMISH LOCKS PURCHASES.", "REFITTING LATER RETURNS HALF. ALL SHIPS REPAIR BETWEEN SKIRMISHES."],
            ["03  FLY", "THRUST TO ACCELERATE. RELEASE TO COAST. FACE BACKWARD AND THRUST TO SLOW DOWN.", "EDGE ICONS WARN OF PLANET OR MOON. ORANGE FORECASTS IMPACT. RED MEANS 1 S."],
            ["04  FIGHT", "RED CELLS SHOW ENERGY. GREEN CELLS SHOW HULL STRENGTH.", "BOTH FLEETS WIPED OUT WITHIN 3 S = TIE. EACH SIDE GETS 1000 CR."],
            ["05  ESCAPE", "WITH A RESERVE, HOLD JUMP FOR 0.4 S. YOU DRIFT UNTIL 5 S TOTAL.", "PASSIVE SHIELDS STILL WORK. AN ESCAPED SHIP KEEPS ITS DAMAGE UNTIL NEXT ROUND."],
        ];
        for (j, [a, b, c]) in lines.into_iter().enumerate() {
            let y = j as f64 * 82.0;
            self.txt(a, 111.0, 196.0 + y, ICE, 2.0);
            self.txt(b, 147.0, 219.0 + y, WHITE, 2.0);
            self.txt(c, 147.0, 240.0 + y, DIM, 2.0);
        }
        self.button("BACK", [313.0, 612.0, 288.0, 43.0], PAPER, 2.0, Ui::leave_guide);
        self.button("CONTROLS", [674.0, 612.0, 288.0, 43.0], ICE, 2.0, Ui::controls);
    }
    fn pause_view(&mut self) {
        if self.mode == Mode::Sandbox && self.paused_at == Screen::Fight {
            return self.range_menu();
        }
        if self.mode == Mode::Academy {
            return self.lesson_view();
        }
        let online = self.mode == Mode::Online;
        if online {
            self.shade_title("MATCH MENU", "THE MATCH GOES ON WHILE THIS IS OPEN.");
        } else {
            self.shade_title("PAUSED", "STAR SKIRMISHERS / 2264");
        }
        self.button("RESUME", [424.0, 213.0, 432.0, 62.0], ICE, 3.0, Ui::pause);
        self.button("CONTROLS", [424.0, 302.0, 432.0, 62.0], PAPER, 3.0, Ui::controls);
        self.sound_button([424.0, 391.0, 432.0, 62.0], 3.0);
        self.button("QUIT MATCH", [424.0, 480.0, 432.0, 62.0], PAPER, 3.0, |ui| ui.go(Screen::Quit));
        if online {
            let text = format!("DEBUG {}", crate::online::DEBUG_NAMES[self.online.debug as usize]);
            self.button(&text, [424.0, 556.0, 432.0, 40.0], PAPER, 2.0, Ui::next_debug);
        }
        self.label("ESC  RESUME     TAB  CONTROLS     M  SOUND", 640.0, 608.0, DIM, 2.0);
    }
    fn quit_view(&mut self) {
        let online = self.mode == Mode::Online;
        self.shade_title("LEAVE MATCH?", if online { "LEAVING NOW FORFEITS THE MATCH." } else { "THIS ENDS THE CURRENT MATCH FOR BOTH SIDES." });
        self.button("RESUME", [431.0, 277.0, 418.0, 65.0], ICE, 3.0, |ui| ui.go(ui.paused_at));
        self.button("QUIT TO MENU", [431.0, 395.0, 418.0, 65.0], PAPER, 3.0, |ui| ui.go(Screen::Home));
    }
    fn launch_view(&mut self) {
        self.deep_space();
        self.label(&format!("SKIRMISH {}", self.skirmish()), 640.0, 177.0, PAPER, 5.0);
        let pair = format!("{} {}  /  {} {}", self.full_name(0), self.team_name(0), self.full_name(1), self.team_name(1));
        self.label(&pair, 640.0, 260.0, WHITE, if pair.len() > 60 { 2.0 } else { 3.0 });
        self.label(&format!("{}", self.timer.ceil().max(0.0)), 640.0, 368.0, GOLD, 15.0);
        let menu = if self.mode == Mode::Online { "ESC  MENU     TAB  CONTROLS" } else { "ESC  PAUSE     TAB  CONTROLS" };
        self.label(menu, 640.0, 583.0, DIM, 2.0);
    }

    /// How large the player wants the canvas in the window.
    pub fn zoom(&self) -> f64 {
        f64::from(self.prefs.scale) / 100.0
    }
}

/// The colors of a list of items with one kind of text each.
pub fn item_ink(item: Item) -> Ink {
    match item.kind() {
        shared::catalog::Kind::Weapon => WHITE,
        shared::catalog::Kind::Ability => ICE,
        shared::catalog::Kind::System => GOLD,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn older_keys_get_the_new_actions() {
        let old = |n: usize| default_keys().map(|row| row[..n].to_vec());
        assert_eq!(complete_keys(old(10)), Some(default_keys()));
        assert_eq!(complete_keys(old(11)), Some(default_keys()));
        let mut taken = old(11);
        taken[0][3] = "KeyS".into();
        assert_eq!(complete_keys(taken).unwrap()[0][11], "KeyZ");
        let mut twice = old(12);
        twice[1][0] = "KeyW".into();
        assert_eq!(complete_keys(twice), None);
    }
    #[test]
    fn mouse_buttons_are_keys_in_a_fight() {
        let mut ui = Ui::new();
        ui.capture = Some((0, 3));
        ui.mouse_down(2);
        assert_eq!(ui.binding(0, 3), "RMB");
        ui.screen = Screen::Fight;
        ui.mouse_down(2);
        assert_eq!(ui.read_keys(0), 1 << 3);
        ui.mouse_up(2);
        ui.pending.clear();
        assert_eq!(ui.read_keys(0), 0);
    }

    #[test]
    fn plays_the_same_number_of_steps_for_every_picture_of_a_steady_screen() {
        let mut ui = Ui::new();
        for (rate, steps) in [(60.0, 2), (59.94, 2), (120.0, 1), (240.0, 0)] {
            ui.accum = 0.0;
            let mut total = 0;
            for i in 0..6000 {
                // Browsers report times that are off by a fraction of a millisecond.
                let n = ui.steps(1.0 / rate + [0.0002, -0.0003, 0.0001][i % 3]);
                assert!(steps == 0 || n.abs_diff(steps) <= u32::from(rate == 59.94), "{n} steps at {rate}");
                total += n;
            }
            assert!((f64::from(total) - 6000.0 * 120.0 / rate).abs() < 2.0, "{total} steps at {rate}");
        }
    }
}
