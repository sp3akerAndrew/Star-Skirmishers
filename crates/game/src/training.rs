//! The flight academy, and the short demonstrations in the design bay.
use crate::app::{Mode, Screen, Ui};
use crate::canvas::rgb;
use crate::draw::*;
use crate::modes::act;
use crate::platform;
use shared::catalog::{Item, Item::*};
use shared::combat::{Body, Cue, Game, Keys, Options, Shot, ShotKind};
use shared::cpu::autopilot;
use shared::fleet::{parse_items, Fleet};
use shared::math::{diff, dist, frame, H, PI, TAU, W};

const LESSONS: [(&str, &str); 8] = [
    ("FLIGHT", "Turn around and thrust to brake."),
    ("GUNNERY", "Use Twin Guns, then Fusion."),
    ("BATTERY", "Drain your battery and recharge it."),
    ("GRAVITY", "Clear a rock and skim the planet."),
    ("DEFENSE", "Turn your shields and zap a missile."),
    ("DESIGN", "Arm a ship with 1,000 credits."),
    ("HYPERJUMP", "Jump out and deploy a reserve."),
    ("FIRST DUEL", "Defeat a rookie pilot."),
];

#[derive(Clone, Debug, Default)]
pub struct Training {
    pub lesson: usize,
    pub stage: usize,
    pub passed: bool,
    pub failed: bool,
    /// The direction when the turn began, and when the next missile comes.
    heading: f64,
    next: f64,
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

impl Ui {
    pub fn academy_menu(&mut self) {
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
        self.training = Training { lesson: i, ..Training::default() };
        self.particles.clear();
        if i == 5 {
            self.game = None;
            self.fleets = vec![Fleet { cash: 1000, ..Fleet::new(2000, 1, false, None) }];
            return self.start_bay(0);
        }
        let mut left = outfit(if i == 4 { 1 } else { 2 }, match i {
            4 => "a16 s7 s7",
            7 => "w14 w2 s7 s4 s1",
            _ => "w14 w2",
        });
        let right = outfit(if i == 7 { 0 } else { 1 }, match i {
            4 => "w1",
            7 => "w2",
            _ => "w14",
        });
        if i == 6 {
            left.purchase(1, 2);
            left.change_level(1, W1, true);
            if let Some(b) = left.ships[0].as_mut() {
                b.name = "CADET".into();
            }
        }
        let opts = Options { planet: i == 3, moon: Some(false), rocks: 0, ..Options::default() };
        let mut g = Game::new(&[&left, &right], &[0, 0], 99, opts);
        self.fleets = vec![left, right];
        place(&mut g, 0, 900.0, 955.0, 0.0, (0.0, 0.0));
        let foe = [1170.0, 1170.0, 1170.0, 0.0, 1290.0, 1170.0, 1180.0, 1325.0][i];
        place(&mut g, 1, foe, 955.0, PI, (0.0, 0.0));
        g.ship_mut(1).dummy = !matches!(i, 6 | 7);
        match i {
            1 => g.ship_mut(1).hp = 24.0,
            3 => {
                // West of the planet, which is in the middle.
                place(&mut g, 0, W / 2.0 - 520.0, H / 2.0 - 160.0, 0.0, (0.0, 0.0));
                place(&mut g, 1, W / 2.0 + 50.0, H / 2.0 - 160.0, 0.0, (0.0, 0.0));
                g.bodies.push(Body { kind: 9, x: W / 2.0 - 340.0, y: H / 2.0 - 160.0, vx: 0.0, vy: 0.0, r: 17.0, hp: 24.0, g: 0.0 });
            }
            4 => g.ship_mut(0).invincible = true,
            7 => g.ship_mut(1).hp = 55.0,
            _ => {}
        }
        self.show_game(g);
        self.camera.z = 0.78;
        self.go(Screen::Fight);
    }
    pub fn pass_lesson(&mut self) {
        let i = self.training.lesson;
        if !self.completed.contains(&i) {
            self.completed.push(i);
        }
        platform::store("ss11-academy", &serde_json::json!(self.completed).to_string());
        self.training.passed = true;
        self.sound.beep(330.0, 670.0, 0.25, 0.06);
        self.go(Screen::Lesson);
    }
    pub fn lesson_view(&mut self) {
        let Training { lesson: i, passed, failed, .. } = self.training;
        let next = move |ui: &mut Ui| ui.start_lesson(i + 1);
        let retry = move |ui: &mut Ui| ui.start_lesson(i);
        let first = if passed {
            (if i == 7 { "GRADUATE" } else { "NEXT LESSON" }, act(next))
        } else if failed {
            ("RETRY", act(retry))
        } else {
            ("RESUME", act(move |ui| {
                let waits = ui.game.as_ref().is_some_and(|g| !g.need.is_empty());
                ui.go(if i == 5 { Screen::Bay } else if waits { Screen::Deploy } else { Screen::Fight });
            }))
        };
        let title = if passed { "LESSON COMPLETE" } else if failed { "TRY AGAIN" } else { "TRAINING PAUSED" };
        let sub = format!("{} / {} OF 8", LESSONS[i].0, i + 1);
        let actions = vec![first, ("RESTART LESSON", act(retry)), ("SKIP LESSON", act(next))];
        self.mode_menu(title, &sub, actions, Some(Screen::Academy));
    }

    /// One step of the lesson. Tells if it ends.
    pub fn train_step(&mut self, g: &mut Game, mut input: Keys) -> Option<Outcome> {
        let u = &mut self.training;
        let i = u.lesson;
        let mut foe = if i == 7 { autopilot(g, 1, 0) } else { 0 };
        match i {
            1 => input = set(input, if u.stage == 0 { 4 } else { 3 }, false),
            3 if u.stage == 0 => input = set(input, 0, false),
            4 => {
                if g.shots.is_empty() && g.time >= u.next {
                    let (from, a) = (g.ship(1).at(), frame(g.ship(1).at(), g.ship(0).at()).a);
                    let mut p = Shot::new(ShotKind::Item(W1), 1, from.x, from.y, 175.0 * a.cos(), 175.0 * a.sin());
                    (p.r, p.l, p.max, p.hp, p.dmg, p.life, p.remaining) = (5.0, 1, 1.0, 1.0, 7.0, 5.0, 780.0);
                    g.shots.push(p);
                    u.next = g.time + 2.7;
                }
                input = set(input, 0, false);
            }
            6 => foe = set(0, 3, g.time > 1.6 && g.time % 1.7 < 0.03),
            _ => {}
        }
        g.step(&[input, foe]);
        let (s, t) = (g.ship(0).clone(), g.ship(1).clone());
        let v = dist(s.vx, s.vy);
        let passed = match i {
            0 => {
                if u.stage == 0 && v > 120.0 {
                    u.stage = 1;
                    u.heading = s.angle;
                }
                if u.stage == 1 && diff(s.angle - u.heading, TAU).abs() > 2.5 {
                    u.stage = 2;
                }
                u.stage == 2 && v < 65.0 && input & 1 != 0
            }
            1 if t.hp <= 0.0 => {
                if u.stage > 0 {
                    return Some(Outcome::Passed);
                }
                u.stage = 1;
                (g.after, g.done) = (None, false);
                g.losses.clear();
                g.shots.clear();
                g.ship_mut(0).energy = 100.0;
                let t = g.ship_mut(1);
                (t.hp, t.down) = (25.0, false);
                place(g, 0, 900.0, 955.0, 0.0, (0.0, 0.0));
                place(g, 1, 1170.0, 955.0, PI, (0.0, 0.0));
                return None;
            }
            2 => {
                if s.energy < 25.0 {
                    u.stage = 1;
                }
                u.stage > 0 && s.energy >= 75.0
            }
            3 => {
                if u.stage == 0 && g.bodies.iter().all(Body::heavy) {
                    u.stage = 1;
                    place(g, 0, W / 2.0 - 370.0, H / 2.0 - 190.0, 0.0, (160.0, 0.0));
                }
                s.wake > 0.0
            }
            4 => {
                let hit = s.armor[..s.sectors()].iter().filter(|v| **v < 4.0).count();
                if u.stage == 0 && hit > 0 {
                    u.stage = 1;
                }
                if u.stage == 1 && hit > 1 {
                    u.stage = 2;
                }
                u.stage == 2 && g.events.iter().any(|e| e.cue == Cue::Detonate && e.item == Some(ShotKind::Item(W1)))
            }
            6 if g.need.contains(&0) && s.hp > 0.0 => return Some(Outcome::Deploy),
            7 => t.hp <= 0.0 && s.hp > 0.0,
            _ => false,
        };
        if passed {
            return Some(Outcome::Passed);
        }
        (g.done || s.hp <= 0.0).then_some(Outcome::Failed)
    }
    pub fn training_help(&mut self) {
        let Training { lesson: i, stage, .. } = self.training;
        let k = |j| self.binding(0, j);
        let text = match (i, stage) {
            (0, 0) => format!("{} THRUST TO ACCELERATE", k(0)),
            (0, 1) => format!("{} OR {} TURN TO FACE BACKWARD", k(1), k(2)),
            (0, _) => format!("{} BRAKE BY THRUSTING AGAINST DRIFT", k(0)),
            (1, 0) => format!("{} FIRE TWIN GUNS AT THE DRONE", k(3)),
            (1, _) => format!("{} NOW USE FUSION", k(4)),
            (2, 0) => format!("{} HOLD TO EMPTY THE RED BATTERY", k(3)),
            (2, _) => "RELEASE FIRE AND RECHARGE TO 75".into(),
            (3, 0) => format!("{} BREAK THE ROCK WITH FUSION", k(4)),
            (3, _) => format!("{} THRUST EAST NEAR THE PLANET / LOOK FOR A WAKE", k(0)),
            (4, 0) => "LET A MISSILE HIT YOUR FRONT SHIELD".into(),
            (4, 1) => format!("{} OR {} TURN A FRESH SECTOR TOWARD THE NEXT SHOT", k(1), k(2)),
            (4, _) => format!("{} ZAP THE NEXT MISSILE WHEN CLOSE", k(7)),
            (6, _) => format!("HOLD {} FOR 0.4 S / DRIFT FOR THE REST OF THE 5 S JUMP", k(9)),
            _ => format!("{} TWIN GUNS / {} FUSION / DEFEAT THE ROOKIE", k(3), k(4)),
        };
        self.panel(105.0, 18.0, 874.0, 62.0, EDGE, crate::canvas::rgba(0x051326eb));
        self.label(&format!("ACADEMY 0{} / {}", i + 1, LESSONS[i].0), 542.0, 27.0, GOLD, 2.0);
        self.label(&text, 542.0, 55.0, WHITE, 2.0);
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
        A14 => "Start at low power. Stay clear while recharging.",
        A16 => "Zap a missile or a small rock. Beams get through.",
        A1 => "III loses the timer. IV also removes the flicker.",
        A3 => "Pull a light ship closer or spoil its flyby.",
        A7 => "Break rocks. Weaken plasma or stop a fading shot.",
        A8 => "Disable abilities and force a turn for six seconds.",
        A11 => "Hold just before impact. Release to recover energy.",
        _ => "",
    }
}
