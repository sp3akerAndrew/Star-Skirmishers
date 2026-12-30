//! Sounds, sparks and explosions.
use crate::app::Ui;
use crate::canvas::{rgb, Ink};
use crate::draw::*;
use crate::platform::random;
use crate::sound::Wave;
use shared::catalog::Item::*;
use shared::combat::{Cue, Event, Game, Pilot};
use shared::math::TAU;

pub struct Particle {
    x: f64,
    y: f64,
    vx: f64,
    vy: f64,
    r: f64,
    ink: Ink,
    left: f64,
}
/// An explosion, or the ring that a jumping ship leaves.
pub struct Burst {
    x: f64,
    y: f64,
    left: f64,
    mass: Option<f64>,
    barrier: bool,
}

/// What is left of a destroyed ship.
#[derive(Clone, Debug)]
pub struct Wreck {
    mass: f64,
    vx: f64,
    vy: f64,
    inks: Vec<Ink>,
    barrier: bool,
}
impl Wreck {
    pub fn of(s: &Pilot) -> Wreck {
        // The equipment colors the sparks.
        let mut inks = vec![GOLD, RED, PAPER, rgb(0xaa7955)];
        let power = (s.build.levels[S5] > 0).then_some(S5);
        for item in s.build.w.iter().chain(&s.build.a).copied().chain(power) {
            let ink = match item {
                W1 | W12 => ORANGE,
                W2 => GOLD,
                W11 => rgb(0xc780ff),
                W8 => rgb(0xff521b),
                W9 => RED,
                A11 | S5 => ICE,
                _ => continue,
            };
            inks.extend([ink, ink]);
        }
        Wreck { mass: s.cfg().m, vx: s.vx, vy: s.vy, inks, barrier: s.build.a.contains(&A11) }
    }
}
/// Something to see and hear.
#[derive(Clone, Debug)]
pub struct Effect {
    pub cue: Cue,
    pub x: f64,
    pub y: f64,
    /// Seconds left of the jump of the ship that caused it.
    pub jump: f64,
    pub wreck: Option<Wreck>,
}
impl Effect {
    pub fn of(e: &Event, g: &Game) -> Effect {
        let ship = e.ship.map(|i| &g.pilots[i]);
        Effect { cue: e.cue, x: e.x, y: e.y, jump: ship.map_or(0.0, |s| s.jump), wreck: ship.filter(|_| e.cue == Cue::Kill).map(Wreck::of) }
    }
}

impl Ui {
    pub fn effects(&mut self, list: Vec<Effect>) {
        for e in list {
            self.effect(e);
        }
    }
    fn effect(&mut self, e: Effect) {
        let (sparks, ink): (_, fn(usize) -> Ink) = match e.cue {
            Cue::Shatter => (24, |j| if j % 2 == 1 { GOLD } else { RED }),
            Cue::Shield => (7, |_| ICE),
            _ => (7, |j| if j % 2 == 1 { GOLD } else { RED }),
        };
        let s = &self.sound;
        match e.cue {
            Cue::Aftermath => return,
            Cue::Charged => return s.tone(410.0, 1160.0, 0.22, 0.045, Wave::Sine),
            Cue::Warp => {
                s.tone(70.0, 480.0, if e.jump > 1.0 { 4.6 } else { 0.58 }, 0.07, Wave::Sine);
                s.noise(2100.0, 0.54, 0.13, 0.0, 75.0);
                if e.jump > 0.0 && e.jump < 1.0 {
                    self.bursts.push(Burst { x: e.x, y: e.y, left: 1.0, mass: None, barrier: false });
                }
                return;
            }
            Cue::Twins => {
                s.noise(5600.0, 0.057, 0.18, 0.0, 400.0);
                return s.noise(1330.0, 0.08, 0.1, 0.015, 130.0);
            }
            Cue::Plasma => {
                s.tone(790.0, 103.0, 0.62, 0.07, Wave::Saw);
                s.tone(398.0, 740.0, 0.21, 0.03, Wave::Sine);
                return s.noise(1410.0, 0.3, 0.08, 0.0, 75.0);
            }
            Cue::Rocket => {
                s.noise(4700.0, 0.12, 0.29, 0.0, 75.0);
                s.noise(2300.0, 1.02, 0.19, 0.06, 420.0);
                return s.beep(110.0, 48.0, 0.44, 0.044);
            }
            Cue::Assist => return s.tone(101.0, 480.0, 0.64, 0.05, Wave::Sine),
            Cue::Pop => {
                s.noise(4400.0, 0.115, 0.17, 0.0, 75.0);
                return s.beep(131.0, 37.0, 0.085, 0.047);
            }
            Cue::Boom => {
                s.noise(1600.0, 0.47, 0.34, 0.0, 75.0);
                return s.beep(165.0, 33.0, 0.37, 0.095);
            }
            Cue::Hum => {
                s.noise(860.0, 0.19, 0.07, 0.0, 75.0);
                return s.beep(140.0, 98.0, 0.18, 0.028);
            }
            Cue::Kill => return self.explode(&e),
            Cue::Shield => {
                s.noise(560.0, 0.33, 0.35, 0.0, 75.0);
                s.beep(133.0, 47.0, 0.14, 0.09);
            }
            Cue::Crack => s.noise(7600.0, 0.38, 0.39, 0.0, 75.0),
            Cue::Spark => s.noise(2700.0, 0.1, 0.076, 0.0, 75.0),
            Cue::Hit | Cue::Shatter => {
                s.noise(3600.0, 0.25, 0.2, 0.0, 75.0);
                s.noise(760.0, 0.26, 0.24, 0.04, 75.0);
            }
        }
        for j in 0..sparks {
            let (a, v) = (random() * TAU, random() * 87.0);
            self.particles.push(Particle { x: e.x, y: e.y, vx: v * a.cos(), vy: v * a.sin(), r: 2.0, ink: ink(j), left: 0.08 + random() * 0.26 });
        }
    }
    fn explode(&mut self, e: &Effect) {
        let Some(w) = &e.wreck else { return };
        let s = &self.sound;
        s.noise(7200.0, 0.21, 0.44, 0.0, 75.0);
        s.tone(142.0, 32.0, 0.85, 0.28, Wave::Sine);
        s.noise(830.0, 1.2, 0.83, 0.02, 75.0);
        s.noise(330.0, 2.24, 0.9, 0.13, 75.0);
        s.noise(1800.0, 0.68, 0.29, 0.18, 75.0);
        s.noise(630.0, 1.15, 0.22, 0.37, 75.0);
        self.rumble = if self.prefs.shake { 0.32 } else { 0.0 };
        self.bursts.push(Burst { x: e.x, y: e.y, left: 1.4, mass: Some(w.mass), barrier: w.barrier });
        for j in 0..(80.0 * w.mass).round() as usize {
            let (a, v) = (random() * TAU, random() * 160.0);
            self.particles.push(Particle {
                x: e.x, y: e.y, vx: a.cos() * v + w.vx * 0.32, vy: a.sin() * v + w.vy * 0.32, r: 1.0 + random() * w.mass * 1.8,
                ink: w.inks[j % w.inks.len()], left: 0.16 + random() * 1.2,
            });
        }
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
    pub fn burst_art(&mut self, sec: f64) {
        self.rumble = (self.rumble - sec).max(0.0);
        let z = self.camera.z;
        let mut bursts = std::mem::take(&mut self.bursts);
        bursts.retain_mut(|b| {
            b.left -= sec;
            b.left > 0.0
        });
        for b in &bursts {
            let (x, y) = self.moving(b.x, b.y);
            self.c.alpha(b.left * 2.0);
            if let Some(m) = b.mass {
                let (r, u) = ((25.0 + 10.0 * m) * z, 1.4 - b.left);
                for j in 0..7 {
                    let j = f64::from(j);
                    let k = u - 0.05 * j;
                    if k <= 0.0 || k > 0.66 {
                        continue;
                    }
                    let (px, py) = (x + r * (j * 4.0).sin() * j / 4.0, y + r * (j * 4.0).cos() * j / 4.0);
                    let d = (0.04 + (k * 4.7).sin()) * r * if j > 0.0 { 0.6 } else { 1.0 };
                    self.c.disc(px, py, d, RED);
                    self.c.disc(px, py, d * 0.75, GOLD);
                    self.c.disc(px, py, d * 0.45, WHITE);
                }
                if b.barrier {
                    self.c.circle(x, y, r * b.left * 1.8, ICE);
                }
            } else {
                self.c.circle(x, y, b.left * 45.0, ICE);
                self.star(x, y, 12.0 * b.left, WHITE);
            }
            self.c.restore();
        }
        self.bursts = bursts;
    }
}
