//! Sounds, sparks and explosions.
use crate::app::Ui;
use crate::canvas::Ink;
use crate::draw::*;
use crate::platform::random;
use crate::sound::Wave;
use crate::wreck::Wreck;
use shared::catalog::Item::{self, *};
use shared::combat::{Cue, Event, Game, ShotKind};
use shared::math::{PI, TAU};

pub struct Particle {
    x: f64,
    y: f64,
    vx: f64,
    vy: f64,
    r: f64,
    ink: Ink,
    left: f64,
}
/// An explosion, a hit, or the ring that a jumping ship leaves.
pub struct Burst {
    x: f64,
    y: f64,
    left: f64,
    kind: Kind,
}
enum Kind {
    Ring,
    /// How large the flash of a shot is.
    Impact(f64),
    Wreck(Box<Wreck>),
}

/// Something to see and hear.
#[derive(Clone, Debug)]
pub struct Effect {
    pub cue: Cue,
    pub x: f64,
    pub y: f64,
    /// Seconds left of the jump of the ship that caused it.
    pub jump: f64,
    /// The item or shot it is about, and how far that was charged.
    pub item: Option<ShotKind>,
    pub charge: Option<f64>,
    pub wreck: Option<Wreck>,
}
impl Effect {
    pub fn of(e: &Event, g: &Game) -> Effect {
        let ship = e.ship.map(|i| &g.pilots[i]);
        Effect { cue: e.cue, x: e.x, y: e.y, jump: ship.map_or(0.0, |s| s.jump), item: e.item, charge: e.charge, wreck: ship.filter(|_| e.cue == Cue::Kill).map(|s| Wreck::of(s, g.time)) }
    }
}

/// How long the flash of a shot lasts, in seconds.
const FLASH: f64 = 0.38;

/// Weapons with a sound of their own for a hit.
fn hit_sound(item: Option<ShotKind>) -> Option<&'static str> {
    const NAMES: [(Item, &str); 18] = [
        (W1, "w1hit"), (W2, "w2hit"), (W3, "w3hit"), (W4, "w4hit"), (W6, "w6hit"), (W7, "w7hit"), (W8, "w8hit"), (W9, "w9hit"), (W10, "w10hit"),
        (W11, "w11hit"), (W12, "w12hit"), (W13, "w13hit"), (W14, "w14hit"), (W15, "w15hit"), (W17, "w17hit"), (A3, "a3hit"), (A7, "a7hit"), (A16, "a16hit"),
    ];
    match item? {
        ShotKind::Shard => Some("shardhit"),
        ShotKind::Item(item) => NAMES.iter().find(|n| n.0 == item).map(|n| n.1),
    }
}

impl Ui {
    pub fn effects(&mut self, list: Vec<Effect>) {
        for e in list {
            self.effect(e);
        }
    }
    fn effect(&mut self, e: Effect) {
        match e.cue {
            Cue::Aftermath => {}
            // The tractor beam sounds again and again while it pulls, and its end is silent.
            Cue::Fire if e.item == Some(ShotKind::Item(A3)) => self.sound.sample("a3", 0.68, 1.0),
            Cue::Release if e.item == Some(ShotKind::Item(A3)) => {}
            Cue::Reload => self.sound.sample("reload", 1.0, 1.0),
            Cue::Denied => self.sound.sample("denied", 1.0, 1.0),
            Cue::Fire | Cue::Windup | Cue::Full | Cue::Charged | Cue::Release | Cue::Disrupt | Cue::Uncloak => {
                let name = match (e.cue, e.item) {
                    (Cue::Fire, Some(ShotKind::Item(item))) => item.id(),
                    (Cue::Windup, _) => "windup",
                    (Cue::Full, _) => "full",
                    (Cue::Charged, _) => "charged",
                    (Cue::Release, _) => "release",
                    (Cue::Disrupt, _) => "disrupt",
                    _ => "uncloak",
                };
                let (level, pitch) = e.charge.map_or((1.0, 1.0), |c| (0.44 + 0.56 * c, if e.cue == Cue::Full { 1.0 } else { 1.24 - 0.28 * c }));
                self.sound.sample(name, level, pitch);
                if e.cue == Cue::Fire && e.item == Some(ShotKind::Item(W17)) && self.prefs.shake {
                    self.rumble = self.rumble.max(0.16);
                }
            }
            Cue::Scuttle => self.sound.sample("w17hit", 0.82, 0.71),
            Cue::Warp => {
                self.sound.tone(70.0, 480.0, if e.jump > 1.0 { 4.6 } else { 0.58 }, 0.07, Wave::Sine);
                self.sound.noise(2100.0, 0.54, 0.13, 0.0, 75.0);
                if e.jump > 0.0 && e.jump < 1.0 {
                    self.bursts.push(Burst { x: e.x, y: e.y, left: 1.0, kind: Kind::Ring });
                }
            }
            Cue::Assist => self.sound.noise(670.0, 0.58, 0.27, 0.0, 1670.0),
            Cue::Detonate | Cue::Blast => self.impact(&e),
            Cue::Kill => self.explode(e),
            Cue::Shield | Cue::Barrier | Cue::Crack | Cue::Shatter | Cue::Spark | Cue::Hit => {
                match (e.cue, e.charge) {
                    (Cue::Shield, _) => self.sound.sample("sector", 0.68, 1.0),
                    (Cue::Barrier, _) => self.sound.sample("barrier", 0.68, 1.0),
                    (Cue::Crack, _) => self.sound.sample("break", 0.75, 1.0),
                    (Cue::Shatter, _) => self.sound.sample("rock", 1.0, 1.0),
                    (Cue::Spark, _) => self.sound.sample("w14hit", 0.48, 1.0),
                    (_, Some(c)) => self.sound.sample("w10hit", 0.42 + 0.58 * c, 1.22 - 0.27 * c),
                    _ => self.sound.sample(hit_sound(e.item).unwrap_or("crash"), 1.0, 1.0),
                }
                let blue = matches!(e.cue, Cue::Shield | Cue::Barrier);
                for j in 0..if e.cue == Cue::Shatter { 24 } else { 7 } {
                    let (a, v) = (random() * TAU, random() * 87.0);
                    let ink = if blue { ICE } else if j % 2 == 1 { GOLD } else { RED };
                    self.particles.push(Particle { x: e.x, y: e.y, vx: v * a.cos(), vy: v * a.sin(), r: 2.0, ink, left: 0.08 + random() * 0.26 });
                }
            }
        }
    }
    /// A shot that goes off. A `Blast` is one whose sound the hit already makes.
    fn impact(&mut self, e: &Effect) {
        let big = matches!(e.item, Some(ShotKind::Item(W17 | W9 | W1 | W10 | W12)));
        if e.cue == Cue::Detonate {
            self.sound.sample(hit_sound(e.item).unwrap_or("rock"), 0.89 * (0.42 + 0.58 * e.charge.unwrap_or(1.0)), 1.0);
        }
        let size = if big { 19.0 } else if e.item == Some(ShotKind::Item(W4)) { 12.0 } else { 9.0 };
        self.bursts.push(Burst { x: e.x, y: e.y, left: FLASH, kind: Kind::Impact(size) });
        for j in 0..if big { 17 } else { 9 } {
            let (a, v) = (random() * TAU, 32.0 + random() * 119.0);
            let ink = if j % 4 == 0 { WHITE } else if j % 2 == 1 { GOLD } else { ORANGE };
            let (r, left) = (random() * 1.5 + 1.0, 0.08 + random() * 0.3);
            self.particles.push(Particle { x: e.x, y: e.y, vx: v * a.cos(), vy: v * a.sin(), r, ink, left });
        }
    }
    fn explode(&mut self, e: Effect) {
        let Some(w) = e.wreck else { return };
        self.sound.sample("wreck", 1.08, (1.19 - w.mass * 0.14).clamp(0.78, 1.1));
        self.rumble = if self.prefs.shake { 0.32 } else { 0.0 };
        for j in 0..(44.0 * w.mass).round() as usize {
            let (a, v) = (random() * TAU, random() * 160.0);
            self.particles.push(Particle {
                x: e.x, y: e.y, vx: a.cos() * v + w.vx * 0.32, vy: a.sin() * v + w.vy * 0.32, r: 0.8 + random() * w.mass.min(2.6),
                ink: w.inks[j % w.inks.len()], left: 0.16 + random() * 1.2,
            });
        }
        self.bursts.push(Burst { x: e.x, y: e.y, left: 1.0, kind: Kind::Wreck(Box::new(w)) });
    }

    pub fn move_particles(&mut self, sec: f64) {
        self.particles.retain_mut(|p| {
            p.x += p.vx * sec;
            p.y += p.vy * sec;
            p.left -= sec;
            p.left > 0.0
        });
    }
    pub fn particle_art(&mut self) {
        for i in 0..self.particles.len() {
            let Particle { x, y, r, ink, left, .. } = self.particles[i];
            let (x, y) = self.moving(x, y);
            self.c.alpha(left * 5.0);
            self.rect(x, y, r, r, ink);
            self.c.restore();
        }
        self.c.alpha(1.0);
    }
    pub fn burst_art(&mut self, sec: f64, time: f64) {
        self.rumble = (self.rumble - sec).max(0.0);
        let z = self.camera.z;
        let mut bursts = std::mem::take(&mut self.bursts);
        bursts.retain_mut(|b| {
            if let Kind::Wreck(w) = &b.kind {
                return !w.over(time);
            }
            b.left -= sec;
            b.left > 0.0
        });
        for b in &mut bursts {
            let (x, y) = self.moving(b.x, b.y);
            self.c.alpha(b.left * 2.0);
            match &mut b.kind {
                Kind::Impact(size) => {
                    let (t, r) = (1.0 - b.left / FLASH, *size * z.max(0.43));
                    self.c.circle(x, y, r * (0.4 + t), if t < 0.55 { GOLD } else { ORANGE });
                    self.c.disc(x, y, r * 0.92 * (PI * t.sqrt()).sin().max(0.0), RED);
                    if t < 0.6 {
                        self.c.disc(x, y, r * (1.0 - t / 0.6), if t < 0.18 { WHITE } else { GOLD });
                    }
                }
                Kind::Wreck(w) => {
                    self.c.translate(x, y);
                    self.wreck_art(w, time);
                }
                Kind::Ring => {
                    self.c.circle(x, y, b.left * 45.0, ICE);
                    self.star(x, y, 12.0 * b.left, WHITE);
                }
            }
            self.c.restore();
        }
        self.bursts = bursts;
    }
}
