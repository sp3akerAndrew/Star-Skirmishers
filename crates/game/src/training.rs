//! The flight academy, and the short demonstrations in the design bay.
use crate::app::{Mode, Screen, Ui};
use crate::bay::wrap_words;
use crate::canvas::{rgb, rgba, Ink};
use crate::draw::*;
use crate::modes::act;
use crate::platform;
use shared::catalog::{hull, list, Item, Item::*};
use shared::combat::{Body, Cue, Game, Keys, Options, Pilot, Shot, ShotKind};
use shared::cpu::autopilot;
use shared::fleet::{parse_items, Fleet, Ship};
use shared::math::{at, clamp, frame, DT, H, PI, W};

const LESSONS: [(&str, &str); 8] = [
    ("FLIGHT", "Fly five gates through the rocks."),
    ("GUNNERY", "Destroy three retired hulls."),
    ("BATTERY", "Time your shield between volleys."),
    ("GRAVITY", "Perform a gravity slingshot."),
    ("DEFENSE", "Rotate shields and stop a salvo."),
    ("DESIGN", "Fit a ship with 1,000 credits."),
    ("HYPERJUMP", "Jump out and deploy a reserve."),
    ("FIRST DUEL", "Defeat a rookie pilot."),
];
/// The title, the hull in the picture, and two paragraphs.
const BRIEFS: [(&str, u8, [&str; 2]); 8] = [
    ("Inertia", 2, [
        "Your engines push where the nose points. Turn with the engines off and you will keep drifting along your original course.",
        "Pass the five yellow gates in order. To slow down, face back along your trail and fire your engines. Stop inside the final gate.",
    ]),
    ("Live fire", 2, [
        "Every ship needs at least one weapon. Your shuttle has two. Twin Guns fire a quick stream of light rounds. Fusion hits harder and reaches farther.",
        "The range crew marked three empty Astrifer hulls with yellow tape. Fire the assigned gun at each hull. For the last target, choose either weapon.",
    ]),
    ("Power management", 2, [
        "Weapons and abilities draw from the same battery. The red bar on the right shows your charge. Stop firing and lower your shield to let the generator refill it.",
        "An Energy Shield costs power to start and keeps draining while raised. Test a long hold, then block three shots with short bursts.",
    ]),
    ("Gravity slingshot", 2, [
        "Gravity pulls you toward the planet. Skim past its edge to turn that pull into speed. A collision damages your hull. Heavier ships take a harder hit.",
        "Clear the rock blocking your approach. The range crew will line you up above the planet. Thrust past it, then coast through the exit gate.",
    ]),
    ("Layered defense", 1, [
        "Sector Shields protect separate sides of your ship. A hit costs one charge in that sector and still does half damage. Rotate to present a fresh sector.",
        "Point Defense zaps nearby objects in a single pulse. Intercept a missile, a shell, a small rock and a volley. Heavy rounds can take more than one pulse.",
    ]),
    ("Outfitting", 0, [
        "You have 1,000 credits. Choose a hull, install a weapon and raise it to level II. Add an ability, then check your design.",
        "Each hull has a 2,000 credit limit. Compare the NOW and NEXT columns. Heavy equipment can cost you speed and turning power. Sell a level or use UNDO to recover credits.",
    ]),
    ("Fleet preservation", 2, [
        "You can withdraw a damaged ship if you have a reserve. The ship keeps its damage. You can send it back into this skirmish later.",
        "Hold jump for 0.4 seconds to commit. Escape takes five seconds in all. You drift without control during the jump, so start before the next volley.",
    ]),
    ("Qualification", 0, [
        "Your first opponent is a rookie pilot. Both ships carry live ammunition. Close the distance, lead moving targets and leave time to recharge.",
        "You have Twin Guns and a Fusion Blaster. Destroy the rookie and survive the return fire. A last shot can still cost you the duel.",
    ]),
];
const DEBRIEFS: [&str; 8] = [
    "You steered through the course and used reverse thrust to stop.",
    "Three targets down. Heavy rounds give you the first shot at range.",
    "Three blocks. Lowering the shield between hits saved battery power.",
    "You turned a close pass into speed and cleared the exit gate.",
    "You protected two sectors and intercepted four different threats.",
    "Your ship is armed, upgraded and ready to launch.",
    "Your damaged ship is safe in reserve. The relief ship has control.",
    "Rookie defeated. Your ship survived the last volley.",
];
/// Where the course of the first lesson leads, and its rocks with their radius.
const GATES: [(f64, f64); 5] = [(1090.0, 955.0), (1290.0, 815.0), (1490.0, 976.0), (1380.0, 1150.0), (1130.0, 1140.0)];
const COURSE_ROCKS: [(f64, f64, f64); 7] = [
    (1160.0, 770.0, 29.0), (1230.0, 982.0, 33.0), (1420.0, 818.0, 30.0), (1545.0, 1100.0, 38.0), (1300.0, 1048.0, 21.0), (1065.0, 1050.0, 24.0),
    (950.0, 835.0, 23.0),
];
/// How far the exit of the slingshot reaches, and a pulse of point defense.
const EXIT: f64 = 99.0;
const PULSE: f64 = 120.0;
/// Shots of the lessons get numbers that no gun reaches.
const DRILL_SHOTS: u32 = 1 << 30;

#[derive(Clone, Debug, Default)]
pub struct Training {
    pub lesson: usize,
    pub stage: usize,
    pub passed: bool,
    pub failed: bool,
    /// This lesson was the last of the eight.
    graduated: bool,
    /// What the pilot did wrong or right, and until when it shows.
    feedback: &'static str,
    until: f64,
    /// When the lesson ends, after its last task is done.
    finish: Option<f64>,
    /// When the next target or threat comes.
    wait: Option<f64>,
    next: f64,
    wave: Option<Threat>,
    fired: u32,
    blocks: u32,
    /// The shield sector that took the first hit.
    first: Option<usize>,
    /// For how long the energy shield was up.
    held: f64,
    /// When the slingshot began, when it worked, and where it has to end.
    launched: Option<f64>,
    sling: f64,
    exit: Option<(f64, f64)>,
}
/// What flies toward the pilot in a defense drill.
#[derive(Clone, Debug)]
enum Threat {
    Rock,
    /// The serials of the shots, and whether point defense stopped them.
    Shots(Vec<(u32, bool)>),
}
/// How a step of a lesson ends it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Outcome {
    Passed,
    Failed,
    Deploy,
}
pub struct Demo {
    game: Game,
    item: Item,
    last: f64,
}

pub fn completed() -> Vec<usize> {
    platform::load("ss11-academy").and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default()
}

fn outfit(hull: u8, items: &str) -> Fleet {
    let mut f = Fleet { cash: 9999, ..Fleet::new(9999, 6, false, None) };
    f.purchase(0, hull);
    for item in parse_items(items) {
        f.change_level(0, item, true);
    }
    f
}
fn place(g: &mut Game, i: usize, x: f64, y: f64, angle: f64, (vx, vy): (f64, f64)) {
    let s = g.ship_mut(i);
    (s.x, s.y, s.angle, s.vx, s.vy) = (x, y, angle, vx, vy);
    (s.steer_time, s.assist, s.wake) = (0.0, 0.0, 0.0);
    (s.locked, s.approach) = (false, false);
}
fn set(keys: Keys, k: u8, on: bool) -> Keys {
    keys & !(1 << k) | Keys::from(on) << k
}
fn rock(x: f64, y: f64, r: f64, kind: u8) -> Body {
    Body { kind, x, y, vx: 0.0, vy: 0.0, r, hp: 24.0, g: 0.0 }
}
/// The next of the three empty hulls of the gunnery range.
fn range_target(g: &mut Game, n: usize) {
    let (id, gun, away, hp) = [(0, "w14", 290.0, 23.0), (2, "w2", 475.0, 29.0), (1, "w14 w2", 365.0, 50.0)][n];
    if let Some(b) = outfit(id, gun).ship(0) {
        *g.ship_mut(1) = Pilot { dummy: true, hp, ..Pilot::new(b, 1, 0) };
    }
    place(g, 1, 900.0 + away, 955.0, PI, (0.0, 0.0));
    g.shots.clear();
    g.losses.clear();
    (g.after, g.done, g.winner) = (None, false, None);
    let s = g.ship_mut(0);
    s.energy = s.cfg().bat;
}
fn gate_radius(stage: usize) -> f64 {
    if stage == 4 { 65.0 } else { 45.0 }
}
/// Above the planet, which is in the middle.
fn line_up(g: &mut Game) {
    place(g, 0, W / 2.0 - 370.0, H / 2.0 - 190.0, 0.0, (0.0, 0.0));
}
fn drill_rock(b: &Body) -> bool {
    b.kind == 8 && b.r == 13.0
}
/// How fast a ship flies right now.
pub fn pace(s: &Pilot) -> f64 {
    s.vx.hypot(s.vy)
}
fn full(s: &Pilot) -> bool {
    s.energy >= s.cfg().bat - 1e-6
}

impl Training {
    fn say(&mut self, text: &'static str, until: f64) {
        (self.feedback, self.until) = (text, until);
    }
    fn send_wave(&mut self, g: &mut Game) {
        let (s, t) = (g.ship(0).at(), g.ship(1).at());
        let n = if self.lesson == 2 { 0 } else { self.stage };
        if n == 4 {
            g.bodies.push(Body { vx: -112.0, ..rock(s.x + 330.0, s.y, 13.0, 8) });
            self.wave = Some(Threat::Rock);
            return;
        }
        let (id, hp, r) = match n {
            3 => (W6, 1.0, 3.0),
            5 => (W7, 1.0, 3.0),
            _ => (W1, 2.0, 5.0),
        };
        let v = if n < 2 { 148.0 } else { 135.0 };
        let mut shots = Vec::new();
        for y in if n == 5 { &[-32.0, 0.0, 32.0][..] } else { &[0.0] } {
            self.fired += 1;
            let serial = DRILL_SHOTS + self.fired;
            g.shots.push(Shot {
                serial, slot: Some(0), r, hp, max: hp, dmg: 7.0, life: 6.0, remaining: 780.0,
                ..Shot::new(ShotKind::Item(id), 1, t.x - 28.0, t.y + y, -v, -y * v / 352.0)
            });
            shots.push((serial, false));
        }
        self.wave = Some(Threat::Shots(shots));
    }
    /// Sends the next threat, or judges how the pilot met the last one.
    fn defend(&mut self, g: &mut Game) {
        if self.wave.is_none() && g.time >= self.next {
            self.feedback = "";
            self.send_wave(g);
        }
        let (gone, stopped) = match &mut self.wave {
            None => return,
            Some(Threat::Rock) => (false, false),
            Some(Threat::Shots(shots)) => {
                shots.iter_mut().filter(|s| g.zapped.contains(&s.0)).for_each(|s| s.1 = true);
                (shots.iter().all(|s| !g.shots.iter().any(|p| p.serial == s.0 && !p.dead)), shots.iter().all(|s| s.1))
            }
        };
        let now = g.time;
        if self.lesson == 2 {
            if g.events.iter().any(|e| e.cue == Cue::Barrier && e.item == Some(ShotKind::Item(W1))) {
                self.blocks += 1;
                self.feedback = "BLOCKED   /   LOWER YOUR SHIELD TO RECHARGE";
            } else if gone {
                self.feedback = "HIT   /   RAISE YOUR SHIELD JUST BEFORE IMPACT";
            } else {
                return;
            }
            if self.blocks >= 3 {
                self.finish = Some(now + 1.15);
            }
            self.next = now + 2.65;
        } else {
            let hurt = |g: &Game, but: Option<usize>| {
                let s = g.ship(0);
                s.armor[..s.sectors()].iter().enumerate().position(|(k, v)| Some(k) != but && *v < 4.0)
            };
            if self.stage == 4 {
                match g.bodies.iter().position(drill_rock) {
                    None => self.stage = 5,
                    Some(i) if g.bodies[i].vx >= 0.0 || g.bodies[i].x < g.ship(0).x + 32.0 => {
                        g.bodies.remove(i);
                        let angle = g.ship(0).angle;
                        place(g, 0, 900.0, 955.0, angle, (0.0, 0.0));
                        self.feedback = "TOO LATE   /   PULSE AS THE ROCK ENTERS THE RING";
                    }
                    Some(_) => return,
                }
            } else if !gone {
                return;
            } else if self.stage == 0 {
                self.stage = 1;
                self.first = hurt(g, None);
            } else if self.stage == 1 {
                if hurt(g, self.first).is_some() {
                    self.stage = 2;
                } else {
                    self.feedback = "SAME SIDE HIT   /   TURN ANOTHER QUARTER TURN";
                    if let Some(k) = self.first {
                        g.ship_mut(0).armor[k] = 3.0;
                    }
                }
            } else if stopped {
                self.stage += 1;
            } else {
                self.feedback = "TRY AGAIN   /   PULSE WHEN THE ROUNDS ENTER THE RING";
            }
            if self.stage == 6 {
                self.finish = Some(now + 2.4);
            }
            self.next = now + 1.55;
        }
        self.wave = None;
        self.until = now + 1.4;
    }
    /// The keys that work at this point of the lesson.
    fn allowed(&self) -> Keys {
        let keys: &[u8] = match (self.lesson, self.stage) {
            (0, _) | (3, 1..) | (6, 1..) => &[0, 1, 2],
            (1, 0) | (2, 0) => &[3],
            (1, 1) | (3, 0) => &[4],
            (1, _) => &[3, 4],
            (2, 1 | 4) | (4, 0) => &[],
            (2, _) | (4, 2..) => &[7],
            (4, _) => &[1, 2],
            (6, _) => &[0, 1, 2, 9],
            _ => return Keys::MAX,
        };
        keys.iter().fold(0, |all, k| all | 1 << k)
    }
    /// The center of the view, seen from the pilot, and its zoom. The duels have the usual one.
    pub fn view(&self) -> Option<(f64, f64)> {
        match self.lesson {
            0 => Some((0.0, 0.51)),
            1 => Some((238.0, 0.84)),
            2 | 4 => Some((155.0, 0.96)),
            3 => Some((0.0, 0.425)),
            _ => None,
        }
    }
    /// The other ship is only there because a fight needs two.
    pub fn alone(&self) -> bool {
        matches!(self.lesson, 0 | 3)
    }
    /// The other ship is an empty hull.
    pub fn retired(&self) -> bool {
        self.lesson == 1
    }
}

/// What the design still lacks.
pub fn design_goal(b: Option<&Ship>) -> Option<&'static str> {
    let Some(b) = b else { return Some("Choose a hull. Each ship can cost up to 2,000 CR.") };
    if b.w.is_empty() {
        Some("Choose a weapon on the left. Select Install or press Enter.")
    } else if b.w.iter().all(|id| b.levels[*id] < 2) {
        Some("Upgrade your installed weapon to level II.")
    } else if b.a.is_empty() {
        Some("Open Abilities. Install one ability for your ship.")
    } else {
        None
    }
}

impl Ui {
    pub fn academy_menu(&mut self) {
        self.mode = Mode::Academy;
        self.shade_title("2264 FLIGHT ACADEMY", "SELECT ANY LESSON / ESC FOR TRAINING OPTIONS / TAB FOR KEYS");
        for (i, (title, sub)) in LESSONS.into_iter().enumerate() {
            let (x, y) = (86.0 + 568.0 * (i % 2) as f64, 191.0 + (i / 2) as f64 * 98.0);
            let over = self.hot(x, y, 537.0, 84.0, move |ui| ui.start_lesson(i));
            self.panel(x, y, 537.0, 84.0, if over { WHITE } else { EDGE }, rgb(if over { 0x214365 } else { 0x101d2f }));
            let done = self.completed.contains(&i);
            self.txt(&format!("0{}  {title}", i + 1), x + 18.0, y + 15.0, if done { JADE } else { ICE }, 3.0);
            if done {
                self.txt("PASS", x + 460.0, y + 18.0, JADE, 2.0);
            }
            self.txt(sub, x + 20.0, y + 51.0, PAPER, 2.0);
        }
        self.button("BACK", [228.0, 604.0, 300.0, 47.0], PAPER, 2.0, |ui| ui.go(Screen::Home));
        self.button("FLIGHT GUIDE", [718.0, 604.0, 331.0, 47.0], ICE, 2.0, |ui| ui.go(Screen::Guide));
    }

    fn start_lesson(&mut self, i: usize) {
        if i >= LESSONS.len() {
            return self.go(Screen::Academy);
        }
        self.mode = Mode::Academy;
        self.solo = true;
        self.record.clear();
        self.faction = [0, 1];
        self.bay.dock = 0;
        self.rounds = 1;
        self.bay.modal = None;
        self.training = Training { lesson: i, next: 1.2, ..Training::default() };
        self.particles.clear();
        self.bursts.clear();
        self.rumble = 0.0;
        self.go(Screen::Brief);
    }
    pub fn brief_view(&mut self) {
        let i = self.training.lesson;
        let (title, id, paragraphs) = BRIEFS[i];
        self.shade_title(&format!("FLIGHT ACADEMY   /   0{}", i + 1), &format!("2264     /     CADET BRIEFING     /     {}", LESSONS[i].0));
        self.panel(93.0, 204.0, 249.0, 312.0, EDGE, rgb(0x0a1524));
        self.hull_art(id, 0, 217.0, 342.0, 148.0);
        self.label(hull(id).name, 217.0, 460.0, ICE, 2.0);
        self.txt(title, 389.0, 218.0, GOLD, 3.0);
        let mut y = 282.0;
        for text in paragraphs {
            for line in wrap_words(text, 64) {
                self.txt(&line, 389.0, y, WHITE, 2.0);
                y += 25.0;
            }
            y += 21.0;
        }
        self.button("BEGIN   /   ENTER", [388.0, 570.0, 510.0, 61.0], ICE, 3.0, Ui::begin_lesson);
        self.button("BACK", [929.0, 570.0, 233.0, 61.0], PAPER, 2.0, |ui| ui.go(Screen::Academy));
    }
    pub fn begin_lesson(&mut self) {
        let i = self.training.lesson;
        if i == 5 {
            self.game = None;
            self.fleets = vec![Fleet { cash: 1000, ..Fleet::new(2000, 1, false, None) }];
            return self.start_bay(0);
        }
        let items = ["w14", "w14 w2", "w14 a11", "w14 w2", "a16 s7 s7", "", "w14", "w14 w2 s7 s4 s1"][i];
        let mut left = outfit(if i == 4 { 1 } else { 2 }, items);
        let right = if i == 7 { outfit(0, "w2") } else { outfit(1, "w14") };
        if i == 6 {
            left.purchase(1, 2);
            left.change_level(1, W1, true);
            for (ship, name) in left.ships.iter_mut().flatten().zip(["CADET", "RELIEF"]) {
                ship.name = name.into();
            }
        }
        let opts = Options { planet: i == 3, moon: Some(false), rocks: 0, ..Options::default() };
        let mut g = Game::new(&[&left, &right], &[0, 0], 99, opts);
        self.fleets = vec![left, right];
        place(&mut g, 0, 900.0, 955.0, 0.0, (0.0, 0.0));
        let foe = [1280.0, 1280.0, 1280.0, 1280.0, 1280.0, 0.0, 1320.0, 1675.0][i];
        place(&mut g, 1, foe, 955.0, PI, (0.0, 0.0));
        g.ship_mut(1).dummy = i < 6;
        match i {
            0 => g.bodies.extend(COURSE_ROCKS.map(|(x, y, r)| rock(x, y, r, 8))),
            1 => {
                self.faction[1] = 0;
                range_target(&mut g, 0);
            }
            2 | 4 => {
                (0..2).for_each(|k| g.ship_mut(k).invincible = true);
                self.training.next = 1.3;
            }
            3 => g.bodies.push(rock(W / 2.0 - 330.0, H / 2.0 - 160.0, 22.0, 9)),
            6 => g.ship_mut(0).hp = 36.0,
            _ => g.ship_mut(1).hp = 55.0,
        }
        self.show_game(g);
        self.camera.z = 0.78;
        self.go(Screen::Fight);
    }
    pub fn pass_lesson(&mut self) {
        let i = self.training.lesson;
        let new = !self.completed.contains(&i);
        self.training.graduated = new && self.completed.len() == LESSONS.len() - 1;
        if new {
            self.completed.push(i);
        }
        platform::store("ss11-academy", &serde_json::json!(self.completed).to_string());
        self.training.passed = true;
        self.sound.beep(330.0, 670.0, 0.25, 0.06);
        self.go(Screen::Lesson);
    }
    pub fn next_lesson(&mut self) {
        let Training { lesson, graduated, .. } = self.training;
        if graduated { self.go(Screen::Academy) } else { self.start_lesson(lesson + 1) }
    }
    pub fn lesson_view(&mut self) {
        let Training { lesson: i, passed, failed, graduated, .. } = self.training;
        let wings = passed && (graduated || i == 7 && self.completed.len() == LESSONS.len());
        let retry = move |ui: &mut Ui| ui.start_lesson(i);
        let first = if passed {
            (if wings { "GRADUATE" } else if i == 7 { "ACADEMY" } else { "NEXT LESSON" }, act(Ui::next_lesson))
        } else if failed {
            ("RETRY", act(retry))
        } else {
            ("RESUME", act(move |ui| {
                let waits = ui.game.as_ref().is_some_and(|g| !g.need.is_empty());
                ui.go(if i == 5 { Screen::Bay } else if waits { Screen::Deploy } else { Screen::Fight });
            }))
        };
        let title = if wings {
            "FLIGHT WINGS EARNED"
        } else if passed {
            "LESSON COMPLETE"
        } else if failed {
            "TRY AGAIN"
        } else {
            "TRAINING PAUSED"
        };
        let sub = if passed {
            DEBRIEFS[i].to_uppercase()
        } else if failed {
            format!("HULL LOST / {}", LESSONS[i].0)
        } else {
            format!("{} / {} OF 8", LESSONS[i].0, i + 1)
        };
        let mut actions = vec![first, ("RESTART LESSON", act(retry))];
        if !passed {
            actions.push(("SKIP LESSON", act(move |ui| ui.start_lesson(i + 1))));
        }
        self.mode_menu(title, &sub, actions, Some(Screen::Academy));
        if wings {
            for sign in [-1.0, 1.0] {
                for j in (0..4).map(f64::from) {
                    self.rect(640.0 + sign * (49.0 + j * 12.0) - 5.0, 555.0 - j * 7.0, 10.0, 13.0, GOLD);
                }
            }
            for y in -16..=16 {
                let (y, w) = (f64::from(y), f64::from((12 - i32::abs(y)).max(1)));
                self.rect(640.0 - w, 548.0 + y, w * 2.0, 1.0, GOLD);
                if w > 4.0 {
                    self.rect(643.0 - w, 548.0 + y, (w - 3.0) * 2.0, 1.0, rgb(0xaa6e28));
                }
            }
            self.star(640.0, 548.0, 10.0, WHITE);
            self.label("CLASS OF 2264", 640.0, 578.0, GOLD, 2.0);
        }
    }

    /// One step of the lesson. Tells if it ends.
    pub fn train_step(&mut self, g: &mut Game, input: Keys) -> Option<Outcome> {
        let u = &mut self.training;
        let (i, now) = (u.lesson, g.time);
        let mut foe = if i == 7 && g.ship(1).hp > 0.0 { autopilot(g, 1, 0) } else { 0 };
        let mut input = input & u.allowed();
        match (i, u.stage) {
            (6, 0) => foe = set(0, 3, now > 2.0 && now % 1.55 < 0.04),
            (3, 0) => place(g, 0, W / 2.0 - 520.0, H / 2.0 - 160.0, 0.0, (0.0, 0.0)),
            (3, 1) => match u.launched {
                // Nothing moves until the pilot thrusts.
                None if input & 1 == 0 => return None,
                None => {
                    u.launched = Some(now);
                    let s = g.ship_mut(0);
                    (s.angle, s.vx) = (0.0, 160.0);
                }
                Some(start) if now - start > 7.0 => {
                    u.launched = None;
                    line_up(g);
                    u.say("MISSED THE PASS   /   THRUST STRAIGHT AHEAD TO TRY AGAIN", now + 3.0);
                    return None;
                }
                _ => {}
            },
            (2, 3) if input & 1 << 7 != 0 => u.held += DT,
            (1 | 7, _) if g.ship(1).hp <= 0.0 => input = 0,
            _ => {}
        }
        g.step(&[input, foe]);
        let (s, now) = (g.ship(0).clone(), g.time);
        if s.hp <= 0.0 {
            return (g.done || !g.need.is_empty()).then_some(Outcome::Failed);
        }
        if let Some(end) = u.finish {
            return (now >= end).then_some(Outcome::Passed);
        }
        match i {
            0 => {
                let (x, y) = GATES[u.stage];
                if frame(s.at(), at(x, y)).d < gate_radius(u.stage) && (u.stage < 4 || pace(&s) < 47.0) {
                    self.sound.beep(490.0, 710.0, 0.11, 0.04);
                    if u.stage == 4 {
                        u.finish = Some(now + 1.3);
                    } else {
                        u.stage += 1;
                    }
                }
            }
            1 if g.ship(1).hp <= 0.0 => {
                if now >= *u.wait.get_or_insert(now + 2.6) {
                    if u.stage == 2 {
                        return Some(Outcome::Passed);
                    }
                    u.wait = None;
                    u.stage += 1;
                    range_target(g, u.stage);
                }
            }
            2 => match u.stage {
                0 if s.energy < s.cfg().bat * 0.5 => u.stage = 1,
                1 if full(&s) => u.stage = 2,
                2 if s.shield > 0 => (u.stage, u.held) = (3, 0.0),
                3 if s.shield == 0 => u.stage = if u.held < 0.45 { 2 } else { 4 },
                4 if full(&s) => (u.stage, u.next) = (5, now + 1.0),
                5 => u.defend(g),
                _ => {}
            },
            3 => match (u.stage, u.exit) {
                (0, _) if g.bodies.iter().all(Body::heavy) => {
                    u.stage = 1;
                    line_up(g);
                }
                (1, _) if s.wake > 0.0 => {
                    let (sin, cos) = s.vy.atan2(s.vx).sin_cos();
                    (u.until, u.stage, u.sling) = (0.0, 2, now);
                    u.exit = Some((s.x + 520.0 * cos, s.y + 520.0 * sin));
                }
                (2, Some((x, y))) if frame(s.at(), at(x, y)).d < EXIT => u.finish = Some(now + 1.45),
                (2, _) if now - u.sling > 9.0 => {
                    (u.exit, u.stage, u.launched) = (None, 1, None);
                    line_up(g);
                    u.say("LINE UP AGAIN   /   COAST AFTER THE SLINGSHOT", now + 3.0);
                }
                _ => {}
            },
            4 => u.defend(g),
            6 if u.stage == 0 && g.need.contains(&0) => return Some(Outcome::Deploy),
            6 if u.stage > 0 && input & 1 != 0 && pace(&s) > 80.0 => u.finish = Some(now + 1.35),
            7 if g.done && g.winner == Some(0) => return Some(Outcome::Passed),
            _ => {}
        }
        None
    }

    /// A gate of the course. Out of view, an arrow at the edge points to the next one.
    fn course_ring(&mut self, (px, py): (f64, f64), r: f64, name: &str, active: bool) {
        let (x, y) = self.point(px, py);
        let (ink, ex, ey): (Ink, _, _) = (if active { GOLD } else { rgb(0x688298) }, clamp(x, 21.0, 518.0), clamp(y, 73.0, 338.0));
        if (ex, ey) != (x, y) {
            if active {
                self.c.save();
                self.c.translate(ex, ey);
                self.c.rotate((y - ey).atan2(x - ex));
                for j in (-6..=6).map(f64::from) {
                    self.rect(5.0 - j.abs(), j, 3.0, 1.0, ink);
                }
                self.c.restore();
            }
            return;
        }
        self.c.dashes(x, y, r * self.camera.z, if active { 2.0 } else { 1.0 }, ink);
        self.label(name, x, y - 4.0, ink, 1.0);
    }
    /// What the range adds to the view of the fight.
    pub fn range_marks(&mut self, g: &Game) {
        let Training { lesson, stage, exit, .. } = self.training;
        let s = g.ship(0);
        let ((x, y), v) = (self.point(s.x, s.y), pace(s));
        let speed = format!("SPEED {}", v.round());
        match lesson {
            0 => {
                for (i, gate) in GATES.into_iter().enumerate().skip(stage) {
                    self.course_ring(gate, gate_radius(i), &(i + 1).to_string(), i == stage);
                }
                for j in (1..9).map(f64::from) {
                    self.rect(x - j * s.vx * 0.044, y - j * s.vy * 0.044, 2.0, 2.0, ICE);
                }
                self.label(&speed, x, y + 31.0, if v < 47.0 { JADE } else { PAPER }, 1.0);
            }
            3 => {
                if let Some(exit) = exit {
                    self.course_ring(exit, EXIT, "EXIT", true);
                }
                self.label(&speed, x, y + 26.0, ICE, 1.0);
            }
            4 if stage >= 2 => {
                let near = |p| frame(s.at(), p).d <= PULSE;
                let ready = match &self.training.wave {
                    None => false,
                    Some(Threat::Rock) => g.bodies.iter().any(|b| drill_rock(b) && near(b.at())),
                    Some(Threat::Shots(all)) => g.shots.iter().any(|p| !p.dead && near(p.at()) && all.iter().any(|s| s.0 == p.serial)),
                };
                self.c.dashes(x, y, PULSE * self.camera.z, 1.0, if ready { JADE } else { ICE });
                if ready {
                    self.label("ZAP", x, y - 41.0, JADE, 2.0);
                }
            }
            _ => {}
        }
    }
    fn hint(&self, s: &Pilot) -> String {
        let [thrust, left, right, gun, fusion, ability, jump] = [0, 1, 2, 3, 4, 7, 9].map(|k| self.binding(0, k));
        let u = &self.training;
        match (u.lesson, u.stage) {
            (0, 0) => format!("Thrust with {thrust} to gate 1. Lift off the throttle and watch your drift."),
            (0, 1) => format!("Turn with {left} and {right}. Thrust toward gate 2 to bend your path."),
            (0, 2) => "Your blue trail shows drift. Aim ahead of the next gate and thrust.".into(),
            (0, 3) => "Pass gate 4. To brake, point back along the blue trail and thrust.".into(),
            (0, _) => "Brake inside gate 5. Get your speed below 47 inside the ring.".into(),
            (1, 0) => format!("Target 1 / {gun} fires Twin Guns. Hold for a stream of light rounds."),
            (1, 1) => format!("Target 2 / Tap {fusion} for a heavy Fusion shot. Watch the impact."),
            (1, _) => format!("Target 3 / Choose Twin Guns {gun} or Fusion {fusion} to finish the station."),
            (2, 0) => format!("Fire Twin Guns with {gun}. Watch the red battery bar fall to half."),
            (2, 1) => "Guns safe. Watch your generator recharge the same bar your shield uses.".into(),
            (2, 2) => format!("Hold {ability} to power the Energy Shield. Watch its continuous drain."),
            (2, 3) if u.held >= 0.45 => format!("Keeping it up drains power. Release {ability} to recharge."),
            (2, 3) => format!("Hold {ability} a little longer. Watch the red bar shrink."),
            (2, 4) => "Let your battery refill. Next, raise the shield just before impact.".into(),
            (2, _) => format!("Block three missiles. Hold {ability} just before each hit, then release."),
            (3, 0) => format!("Fire Fusion with {fusion} to clear the rock. Gravity pulls toward the planet."),
            (3, 1) => format!("Hold {thrust} and skim above the planet. Avoid its surface."),
            (3, _) => "Slingshot! Release thrust. Carry your extra speed through the exit.".into(),
            (4, 0) => "Let the missile hit. Watch a blue sector on your shield dial lose a charge.".into(),
            (4, 1) => format!("Turn with {left} or {right} to face the next missile with a fresh sector."),
            (4, 2) => format!("Missile / Tap {ability} once when the missile enters the blue ring."),
            (4, 3) => format!("Autocannon / Tap {ability} to intercept a lighter shell."),
            (4, 4) => format!("Asteroid / Tap {ability} to break the small rock inside the ring."),
            (4, 5) => format!("Scatter / One pulse hits four targets. Tap {ability} as all three enter."),
            (4, _) => "Heavy projectiles may require multiple pulses.".into(),
            (6, 0) if s.jump > 0.0 => "Jump committed. You are still vulnerable until the ship vanishes.".into(),
            (6, 0) => format!("Hull damaged. Hold {jump} for 0.4 seconds to withdraw before you are hit."),
            (6, _) => format!("Relief ship deployed. Thrust with {thrust} to take command."),
            _ => format!("Close in with {thrust}. Fire Twin Guns {gun} or lead the target with Fusion {fusion}."),
        }
    }
    pub fn training_help(&mut self) {
        let Some((s, now, after)) = self.game.as_ref().map(|g| (g.ship(0).clone(), g.time, g.after.is_some())) else { return };
        let u = &self.training;
        let (i, stage) = (u.lesson, u.stage);
        let title = match i {
            0 => format!("FLIGHT   /   GATE {} OF 5", stage + 1),
            2 => format!("BATTERY   /   {}%   /   {} OF 3 BLOCKS", (100.0 * s.energy / s.cfg().bat).round(), u.blocks),
            _ => LESSONS[i].0.into(),
        };
        let text = if u.finish.is_some() {
            if i == 4 { "Four threats cleared. Heavy rounds may take more than one pulse.".into() } else { DEBRIEFS[i].into() }
        } else if i == 7 && after {
            if s.hp > 0.0 { "Target down. Stay clear of any last shots.".into() } else { "Hull lost. Watch for the final impact.".into() }
        } else if i == 1 && u.wait.is_some() {
            "Direct hit. Watch the hull break apart.".into()
        } else if u.until > now && !u.feedback.is_empty() {
            u.feedback.into()
        } else {
            self.hint(&s)
        };
        self.panel(28.0, 16.0, 1024.0, 69.0, EDGE, rgba(0x061120ef));
        self.label(&format!("ACADEMY 0{}   /   {title}", i + 1), 540.0, 28.0, GOLD, 2.0);
        self.label(&text.to_uppercase(), 540.0, 55.0, WHITE, if text.len() > 83 { 1.0 } else { 2.0 });
        if i == 2 {
            self.glow_box(1090.0, 96.0, 183.0, 26.0);
        } else if i == 4 && stage < 2 {
            self.glow_box(1089.0, 122.0, 78.0, 68.0);
        }
    }
    /// A frame that draws the eye to what the lesson is about.
    pub fn glow_box(&mut self, x: f64, y: f64, w: f64, h: f64) {
        self.c.save();
        self.c.alpha(0.57 + 0.43 * (self.clock * 3.8).sin().powi(2));
        for (x, y, w, h) in [(x - 1.5, y - 1.5, w + 3.0, 3.0), (x - 1.5, y + h - 1.5, w + 3.0, 3.0), (x - 1.5, y + 1.5, 3.0, h - 3.0), (x + w - 1.5, y + 1.5, 3.0, h - 3.0)] {
            self.c.fine(x, y, w, h, GOLD);
        }
        for a in [x, x + w - 9.0] {
            for b in [y, y + h] {
                self.rect(a, b - 2.0, 9.0, 4.0, WHITE);
            }
        }
        self.c.restore();
    }
    /// Shows in the design bay where the next step of the lesson is.
    pub fn design_hints(&mut self, b: Option<&Ship>, tab: usize, pick: Item) {
        let Some(b) = b else { return self.glow_box(966.0, 297.0, 236.0, 61.0) };
        if design_goal(Some(b)).is_none() {
            return self.glow_box(1040.0, 626.0, 221.0, 63.0);
        }
        let aim = usize::from(b.w.iter().any(|id| b.levels[*id] >= 2));
        if tab != aim {
            return self.glow_box(377.0 + 211.0 * aim as f64, 9.0, 205.0, 47.0);
        }
        let first = b.w.first().filter(|_| aim == 0).and_then(|id| list(0).iter().position(|i| i == id));
        match first {
            Some(row) => self.glow_box(10.0, 122.0 + 32.0 * row as f64, 354.0, 31.0),
            None => self.glow_box(8.0, 119.0, 357.0, 32.0 * list(aim).len() as f64 + 3.0),
        }
        if first.is_none() || b.w.contains(&pick) {
            self.glow_box(385.0, 515.0, if b.levels[pick] > 0 { 296.0 } else { 496.0 }, 54.0);
        }
    }

    /// A looping fight that shows what an item does.
    pub fn show_demo(&mut self, item: Item, [x, y, w, h]: [f64; 4]) {
        // It starts with the item, and never plays more than a little of a fight for one picture.
        if self.demo.as_ref().is_none_or(|d| d.item != item) {
            self.demo_start = self.clock;
        }
        let time = self.clock - self.demo_start;
        let now = match item {
            A14 => time * 3.0 % 13.0,
            W10 => time * 2.25 % 8.6,
            _ => time % 3.8,
        };
        let mut demo = self.demo.take().filter(|d| d.item == item && now >= d.last).unwrap_or_else(|| {
            let opts = Options { planet: false, rocks: 0, ..Options::default() };
            let mut g = Game::new(&[&outfit(0, item.id()), &outfit(2, "w1")], &[0, 0], 337, opts);
            let far = match item {
                W15 => 90.0,
                W8 => 100.0,
                W3 => 296.0,
                W7 => 182.0,
                A7 => 150.0,
                W9 => 165.0,
                A12 => 142.0,
                _ => 305.0,
            };
            let push = if item == W15 { 65.0 } else { 0.0 };
            let drift = match item {
                W9 => (-60.0, 0.0),
                W3 => (-74.0, 22.0),
                W11 => (0.0, 41.0),
                _ => (0.0, 0.0),
            };
            place(&mut g, 0, 100.0, 400.0, if matches!(item, W12 | W9) { PI } else { 0.0 }, (push, 0.0));
            place(&mut g, 1, 100.0 + far, 400.0, PI, drift);
            g.ship_mut(0).invincible = true;
            g.ship_mut(1).invincible = true;
            Demo { game: g, item, last: 0.0 }
        });
        demo.last = now;
        let g = &mut demo.game;
        for _ in 0..48 {
            if g.time >= now || g.done || !g.need.is_empty() {
                break;
            }
            let t = g.time;
            let on = t > 0.3 && match item {
                W10 => t < 7.35,
                W4 => t < 0.42 || t > 0.95 && t < 1.03,
                A16 => t > 0.85 && t < 1.25,
                W9 => t < 0.5,
                A12 => [0.35, 0.85, 1.35].iter().any(|at| (t - at).abs() < 0.025),
                _ => t < 2.55,
            };
            let foe = matches!(item, A16 | A11 | A7) && t > 0.42 && t < 0.6;
            let mut keys = set(0, if item.is_weapon() { 3 } else { 7 }, on);
            if item == A13 {
                keys = set(set(set(keys, 1, t < 0.75), 2, (0.75..1.6).contains(&t)), 11, t > 1.65 && t < 2.2);
            }
            g.step(&[keys, set(0, 3, foe)]);
            g.events.clear();
        }
        self.panel(x, y, w, h, EDGE, rgb(0x01050e));
        self.c.save();
        self.c.clip(x + 2.0, y + 2.0, w - 4.0, h - 4.0);
        self.c.translate(x + w / 2.0, y + h / 2.0);
        self.c.scale(w / 425.0);
        self.c.translate(-270.0, -180.0);
        let old = std::mem::replace(&mut self.camera, Camera::at(250.0, 400.0, 1.0));
        self.paint_world(&demo.game, true);
        self.camera = old;
        self.c.restore();
        if item == A14 {
            let s = demo.game.ship(0);
            let (share, lock, boost) = (s.energy / s.cfg().bat, s.lock_ticks, s.boost_ticks);
            self.rect(x + 7.0, y + h - 13.0, w - 14.0, 6.0, rgb(0x2e3649));
            self.rect(x + 7.0, y + h - 13.0, (w - 14.0) * share, 6.0, if boost > 0 { JADE } else { RED });
            let text = if lock > 0 { format!("EMPTY {}S", lock.div_ceil(120)) } else if boost > 0 { "REGEN +25%".into() } else { "BATTERY".into() };
            self.label(&text, x + w / 2.0, y + 6.0, if boost > 0 { JADE } else { WHITE }, if w > 200.0 { 2.0 } else { 1.0 });
        }
        self.demo = Some(demo);
    }
}

pub fn tactic(item: Item) -> &'static str {
    match item {
        W1 => "Lead the target until guidance unlocks at level 3.",
        W2 => "Outrange Twin Guns. Fusion burns through light fire.",
        W3 => "Firing still costs energy beyond laser range.",
        W4 => "Tap again near a target to detonate the shell.",
        W6 => "Circle an opponent while the gun tracks independently.",
        W7 => "Shoot point blank to land more pellets.",
        W8 => "Follow a slow target through a turn to keep it burning.",
        W9 => "Drop mines astern. At zero, replace the oldest.",
        W10 => "Orange to violet at half. Blue means full charge.",
        W11 => "Force slow ships to turn. Old plasma deals half damage.",
        W12 => "Punish a pursuer. Turn back when it breaks away.",
        W13 => "Keep your nose on the target. There is no flight delay.",
        W14 => "Use short bursts to strip directional shields.",
        W15 => "Drive straight in. A slow jab does little damage.",
        W17 => "Aim into your drift to brake. Repeat to reverse.",
        A12 => "Tap three times to detonate. Jump to disarm.",
        A13 => "Hold and steer to strafe. Use reverse to brake.",
        A14 => "Activate at full power. Evade during lockout.",
        A16 => "Zap a missile or a small rock. Beams get through.",
        A1 => "III loses the timer. IV also removes the flicker.",
        A3 => "Pull a light ship closer or spoil its flyby.",
        A7 => "Break rocks. Weaken plasma or stop a fading shot.",
        A8 => "Disable abilities and force a turn for six seconds.",
        A11 => "Hold just before impact. Release to recover energy.",
        _ => "",
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use shared::math::{diff, TAU};

    /// Plays a lesson with a pilot that sees the fight and its state, until it ends. The keys are those of the first player.
    fn fly(ui: &mut Ui, seconds: f64, mut pilot: impl FnMut(&mut Game, &Training) -> Keys) {
        for _ in 0..(seconds * 60.0) as u32 {
            if ui.screen != Screen::Fight {
                break;
            }
            let keys = ui.game.as_mut().map_or(0, |g| pilot(g, &ui.training));
            ui.keys = (0..ui.bindings[0].len()).filter(|k| keys >> k & 1 != 0).map(|k| ui.bindings[0][k].clone()).collect();
            ui.tick(1.0 / 60.0);
            let time = ui.game.as_ref().map_or(0.0, |g| g.time);
            ui.burst_art(1.0 / 60.0, time);
        }
    }
    fn open(i: usize) -> Ui {
        let mut ui = Ui::new();
        ui.completed.clear();
        ui.start_lesson(i);
        assert_eq!(ui.screen, Screen::Brief);
        ui.key_down("Enter", false);
        ui
    }
    fn turn(s: &Pilot, angle: f64) -> Keys {
        let d = diff(angle - s.angle, TAU);
        if d > 0.06 { 1 << 2 } else if d < -0.06 { 1 << 1 } else { 0 }
    }
    /// On for one picture in `n`, because most keys only count when pressed anew.
    fn tap(g: &Game, k: u8, n: u32) -> Keys {
        Keys::from((g.time * 60.0).round() as u32 % n == 0) << k
    }
    fn near(g: &Game, d: f64) -> bool {
        g.shots.iter().any(|p| p.owner == 1 && !p.dead && frame(g.ship(0).at(), p.at()).d < d) || g.bodies.iter().any(|b| drill_rock(b) && frame(g.ship(0).at(), b.at()).d < d)
    }

    #[test]
    fn the_course_can_be_flown() {
        let mut ui = open(0);
        fly(&mut ui, 120.0, |g, u| {
            let (s, (x, y)) = (g.ship(0), GATES[u.stage]);
            let way = frame(s.at(), at(x, y));
            // The speed that is wanted minus the one there is.
            let v = (way.d * 0.7).min(70.0);
            let (dx, dy) = (v * way.a.cos() - s.vx, v * way.a.sin() - s.vy);
            let angle = dy.atan2(dx);
            turn(s, angle) | Keys::from(dx.hypot(dy) > 6.0 && diff(angle - s.angle, TAU).abs() < 0.3)
        });
        assert!(ui.training.passed, "{:?}", ui.training);
    }
    #[test]
    fn three_hulls_can_be_destroyed() {
        let mut ui = open(1);
        // A shot of the wrong gun does not leave.
        fly(&mut ui, 1.0, |_, _| 1 << 4);
        assert!(ui.game.as_ref().unwrap().shots.is_empty());
        fly(&mut ui, 60.0, |g, u| if u.stage == 1 { tap(g, 4, 30) } else { 1 << 3 });
        assert!(ui.training.passed, "{:?}", ui.training);
    }
    #[test]
    fn three_missiles_can_be_blocked() {
        let mut ui = open(2);
        fly(&mut ui, 120.0, |g, u| match u.stage {
            0 => 1 << 3,
            5 => Keys::from(near(g, 60.0)) << 7,
            _ => Keys::from(u.stage < 3 || u.held < 0.6) << 7,
        });
        assert!(ui.training.passed && ui.training.blocks == 3, "{:?}", ui.training);
    }
    #[test]
    fn the_slingshot_reaches_its_exit() {
        let mut ui = open(3);
        fly(&mut ui, 60.0, |g, u| if u.stage == 0 { tap(g, 4, 30) } else { Keys::from(u.stage == 1) });
        assert!(ui.training.passed, "{:?}", ui.training);
    }
    #[test]
    fn four_threats_can_be_stopped() {
        let mut ui = open(4);
        fly(&mut ui, 120.0, |g, u| match u.stage {
            0 => 0,
            1 => turn(g.ship(0), PI * 0.6),
            _ => if near(g, 105.0) { tap(g, 7, 12) } else { 0 },
        });
        assert!(ui.training.passed, "{:?}", ui.training);
    }
    #[test]
    fn threats_that_hit_come_again() {
        let mut ui = open(4);
        fly(&mut ui, 30.0, |g, u| if u.stage == 1 { turn(g.ship(0), PI * 0.6) } else { 0 });
        assert!(ui.screen == Screen::Fight && ui.training.stage == 2, "{:?}", ui.training);
    }
    #[test]
    fn the_design_needs_a_better_weapon_and_an_ability() {
        let mut ui = open(5);
        assert_eq!(ui.screen, Screen::Bay);
        assert!(design_goal(ui.fleets[0].ship(0)).unwrap().starts_with("Choose a hull"));
        ui.fleets[0].purchase(0, 2);
        for (item, goal) in [(W14, "Choose a weapon"), (W14, "Upgrade"), (A16, "Open Abilities")] {
            assert!(design_goal(ui.fleets[0].ship(0)).unwrap().starts_with(goal));
            assert!(ui.fleets[0].change_level(0, item, true));
        }
        assert_eq!(design_goal(ui.fleets[0].ship(0)), None);
    }
    #[test]
    fn a_damaged_ship_escapes_and_relief_takes_over() {
        let mut ui = open(6);
        fly(&mut ui, 30.0, |_, _| 1 << 9);
        assert_eq!(ui.screen, Screen::Deploy);
        ui.key_down("Enter", false);
        assert_eq!(ui.screen, Screen::Fight);
        assert_eq!(ui.game.as_ref().unwrap().ship(0).build.name, "RELIEF");
        fly(&mut ui, 30.0, |_, _| 1);
        assert!(ui.training.passed, "{:?}", ui.training);
    }
    #[test]
    fn staying_in_the_line_of_fire_fails() {
        let mut ui = open(6);
        fly(&mut ui, 120.0, |_, _| 0);
        assert!(ui.screen == Screen::Lesson && ui.training.failed, "{:?}", ui.training);
    }
    #[test]
    fn the_rookie_can_be_beaten_and_the_last_lesson_gives_wings() {
        let mut ui = open(7);
        ui.completed = (0..7).collect();
        fly(&mut ui, 180.0, |g, _| autopilot(g, 0, 2));
        assert!(ui.training.passed && ui.training.graduated, "{:?}", ui.training);
        ui.key_down("Enter", false);
        assert_eq!(ui.screen, Screen::Academy);
    }
}
