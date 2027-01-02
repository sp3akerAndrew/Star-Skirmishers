//! How a ship falls apart: its hull breaks, then each of its items fails in its own way, and at last the core goes off.
//! Everything follows the time of the simulation, so a paused fight also pauses this.
use crate::app::Ui;
use crate::canvas::{rgb, Ink};
use crate::draw::*;
use shared::catalog::{Item, Item::*, Kind};
use shared::combat::Pilot;
use shared::math::{PI, TAU};

/// How an item fails.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Failure {
    Salvo, Ray, Sphere, Shock, Jet, Cloud, Shards, Arc, Implode, Spiral, Phase,
}
/// The kind of an item's failure, its color, and how many parts it has.
fn failure(item: Item) -> (Failure, Ink, u32) {
    use Failure::*;
    let (kind, color, n) = match item {
        W14 => (Salvo, 0xffe58a, 7),
        W6 => (Salvo, 0xff9d42, 4),
        W3 => (Ray, 0xfb655a, 3),
        W13 => (Ray, 0x5dfaff, 2),
        W2 => (Sphere, 0xffb43a, 1),
        W10 => (Sphere, 0x9d84ff, 2),
        W17 => (Shock, 0xffb65c, 1),
        W1 => (Jet, 0xff9830, 3),
        W12 => (Jet, 0xffc76a, 2),
        W11 => (Cloud, 0xcd79fc, 6),
        W4 => (Shards, 0x8bd1ff, 10),
        W9 => (Salvo, 0xff4c32, 3),
        W7 => (Shards, 0xfff393, 7),
        W8 => (Cloud, 0xff550d, 11),
        W15 => (Shards, 0xadbcd3, 5),
        A16 => (Arc, 0x91f6ff, 5),
        A11 => (Implode, 0x8ce1ff, 3),
        A7 => (Shock, 0x488bff, 2),
        A3 => (Spiral, 0xbc83ff, 6),
        A8 => (Arc, 0xddff6c, 3),
        A1 => (Phase, 0xada6db, 5),
        A12 => (Shock, 0xff4032, 3),
        A13 => (Jet, 0x93ddff, 4),
        _ => (Arc, 0xb5deff, 8),
    };
    (kind, rgb(color), n)
}

/// What is left of a destroyed ship.
#[derive(Clone, Debug)]
pub struct Wreck {
    pub mass: f64,
    pub vx: f64,
    pub vy: f64,
    /// The colors of its sparks.
    pub inks: Vec<Ink>,
    team: usize,
    hull: u8,
    size: (f64, f64),
    angle: f64,
    parts: Vec<Part>,
    scale: f64,
    /// How strong the last explosion is, when it begins after the loss, and when the ship was lost.
    weight: f64,
    end: f64,
    start: f64,
    finished: bool,
}
#[derive(Clone, Debug)]
struct Part {
    item: Item,
    at: f64,
    angle: f64,
    power: f64,
    heard: bool,
}
impl Wreck {
    /// Of an enemy online only the items that it has used are known, and none of their levels.
    pub fn of(s: &Pilot, time: f64) -> Wreck {
        let items: Vec<(Item, f64)> = s.gear().iter().map(|q| (q.id, f64::from(q.l))).collect();
        let systems: f64 = s.build.levels.iter().filter(|(i, _)| i.kind() == Kind::System).map(|(_, l)| f64::from(l)).sum();
        let total = systems + items.iter().map(|i| i.1).sum::<f64>();
        let count = items.len() as f64;
        let end = (0.45 + 0.128 * count + 0.036 * total).min(1.42);
        let mut inks = vec![GOLD, RED, PAPER, rgb(0xaa7955)];
        let power = (s.build.levels[S5] > 0).then_some(S5);
        for item in items.iter().map(|i| i.0).chain(power) {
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
        let part = |(j, (item, l)): (usize, (Item, f64))| {
            let j = j as f64;
            Part { item, at: 0.18 + j * (end - 0.28) / count, angle: s.angle + 2.4 * j, power: 1.0 + 0.14 * (l - 1.0), heard: false }
        };
        let cfg = s.cfg();
        Wreck {
            mass: cfg.m, vx: s.vx, vy: s.vy, inks, team: usize::from(s.team).min(1), hull: s.hull(), size: (cfg.w, cfg.h), angle: s.angle,
            parts: items.into_iter().enumerate().map(part).collect(), scale: (0.82 + cfg.m.sqrt() * 0.17 + systems * 0.056).min(2.2),
            weight: (1.0 + 0.05 * total).min(2.0), end, start: time, finished: false,
        }
    }
    pub fn over(&self, time: f64) -> bool {
        time - self.start >= self.end + 1.0
    }
}

impl Ui {
    /// A ragged fireball with a short white-hot start and a cooling rim. `t` goes from 0 to 1.
    fn blaze(&mut self, x: f64, y: f64, r: f64, t: f64) {
        if !(0.0..1.0).contains(&t) {
            return;
        }
        let (d, spin) = (r * (PI * t.sqrt()).sin(), x * 0.2 + y * 0.3);
        self.c.alpha((1.0 - t) * 2.2);
        let core = if t < 0.36 { WHITE } else if t < 0.6 { rgb(0xffdb6d) } else { rgb(0xff8e22) };
        for i in 0..13 {
            let k = f64::from(i);
            let (sin, cos) = (k * 2.4 + spin).sin_cos();
            let v = d * (0.55 + 0.26 * (k * 17.0 + spin + t * 6.0).sin());
            let size = d * (0.28 + 0.21 * (k * 21.0 + spin + t * 4.0).sin().powi(2));
            let (px, py) = (x + v * cos, y + v * sin);
            let rim = if t > 0.62 { 0x8c3629 } else if i % 3 > 0 { 0xff5819 } else { 0xc42a18 };
            self.rect(px - size / 2.0, py - size / 2.0, size, size, rgb(rim));
            if i % 2 > 0 {
                self.rect(px - size * 0.28, py - size * 0.28, size * 0.56, size * 0.56, if t > 0.55 { RED } else { GOLD });
            }
        }
        for i in -4..=4 {
            let k = f64::from(i);
            let w = d * (0.42 + 0.19 * (k * 0.6).cos() + 0.08 * (spin + k * 9.0 + t * 7.0).sin());
            self.rect(x - w, y + k * d * 0.14, w * 2.0, 1.0 + d * 0.16, rgb(if t < 0.5 { 0xffb11c } else { 0xf35718 }));
            if i32::abs(i) < 4 {
                self.rect(x - w * 0.65, y + k * d * 0.12, w * 1.3, 1.0 + d * 0.14, core);
            }
        }
    }
    fn glare(&mut self, t: f64, size: f64) {
        if !(0.0..=0.27).contains(&t) {
            return;
        }
        let v = 1.0 - t / 0.27;
        self.c.alpha(v * v);
        self.rect(-size * 2.1, -1.0, 4.2 * size, 2.0, rgb(0xff9f50));
        self.rect(-size * 1.4, -0.5, size * 2.8, 1.0, WHITE);
        self.star(0.0, 0.0, size * 0.7 * v, WHITE);
    }

    /// The wreck around the place where the ship was lost, which is the origin.
    pub fn wreck_art(&mut self, w: &mut Wreck, time: f64) {
        let (age, z) = (time - w.start, self.camera.z);
        let r = 31.0 * z * w.scale;
        if age < 0.55 {
            for j in (0..7).map(f64::from) {
                self.blaze(r * 0.5 * (4.0 * j).cos(), r * 0.42 * (4.0 * j).sin(), r * 0.68, (age - 0.035 * j) / 0.29);
            }
            self.glare(age, r);
        }
        if age < 1.45 {
            self.hull_pieces(w, age, r);
        }
        let quiet = 0.78 / (w.parts.len() as f64 / 3.0).max(1.0).sqrt();
        for q in &mut w.parts {
            let u = (age - q.at) / 0.47;
            if !(0.0..1.0).contains(&u) {
                continue;
            }
            if !q.heard {
                q.heard = true;
                self.sound.sample(&format!("loss{}", q.item.id()), quiet, 1.0 / q.power);
            }
            let (d, (sin, cos)) = ((0.32 + 0.6 * u) * r, q.angle.sin_cos());
            self.c.save();
            self.c.translate(d * cos, d * sin);
            self.c.rotate(q.angle);
            self.item_failure(q.item, u, 24.0 * z * q.power);
            self.c.restore();
        }
        if age >= w.end {
            if !w.finished {
                w.finished = true;
                self.sound.sample("core", 0.76 * w.weight, 1.18 / w.weight);
                if self.prefs.shake {
                    self.rumble = self.rumble.max(0.085 * w.weight);
                }
            }
            self.core_blast(age - w.end, r * w.weight);
        }
    }
    /// The hull breaks into its four quarters.
    fn hull_pieces(&mut self, w: &Wreck, age: f64, r: f64) {
        let (z, fac) = (self.camera.z, self.faction[w.team]);
        for i in 0..4 {
            let (k, odd) = (f64::from(i), i % 2 == 1);
            let (sin, cos) = (w.angle + PI * 0.25 + k * PI / 2.0).sin_cos();
            let away = r * age * if odd { 1.5 } else { 1.1 };
            self.c.save();
            self.c.alpha((1.45 - age).min(0.89));
            self.c.translate(away * cos, away * sin);
            self.c.rotate(w.angle + PI / 2.0 + age * if odd { -1.0 } else { 1.0 } * (1.0 + k * 0.5));
            self.hull_quarter(fac, w.hull, [w.size.0 * z, w.size.1 * z], i == 0 || i == 3, i >= 2);
            self.c.restore();
        }
    }
    fn item_failure(&mut self, item: Item, u: f64, h: f64) {
        let ((kind, ink, n), z) = (failure(item), self.camera.z);
        let rad = h * (0.23 + u);
        self.c.alpha(1.0 - u * u);
        for i in 0..n {
            let k = f64::from(i);
            self.c.rotate(TAU / f64::from(n));
            match kind {
                Failure::Salvo => {
                    let size = h * if n == 3 { 0.73 } else { 0.42 };
                    self.blaze(h * (0.5 + f64::from(i % 2) * 0.4), 0.0, size, (u - k * 0.5 / f64::from(n)) * 2.0);
                }
                Failure::Jet => {
                    for j in (0..8).map(f64::from) {
                        self.rect(rad * (1.0 + j * 0.2), (3.0 * j).sin() * 2.0, 4.0, 3.0, if j < 4.0 { WHITE } else { ink });
                    }
                }
                Failure::Shock => self.c.circle(0.0, 0.0, rad * (2.6 - 0.35 * k), ink),
                Failure::Implode => self.c.circle(0.0, 0.0, h * (1.0 - u) * (2.0 - k * 0.13), ink),
                Failure::Ray => {
                    self.c.rotate(0.52 * u);
                    self.rect(0.0, -1.0, rad * 2.0, 2.0, ink);
                    self.rect(0.0, 0.0, rad * 1.6, 1.0, WHITE);
                }
                Failure::Shards => self.rect(rad * (1.3 + f64::from(i % 3) * 0.43), 0.0, (z * 7.0).max(2.0), 2.0, ink),
                Failure::Sphere => {
                    self.c.circle(0.0, 0.0, rad * 1.45, ink);
                    self.c.disc(0.0, 0.0, h * (1.0 - u), ink);
                    self.star(0.0, 0.0, h * (1.0 - u) * 0.9, WHITE);
                }
                Failure::Arc => {
                    let mut from = (0.0, 0.0);
                    for j in (1..=6).map(f64::from) {
                        let to = (rad * j * 0.4, h * 0.29 * (22.0 * j + k + (u * 14.0).floor()).sin());
                        self.c.line(from, to, ink);
                        from = to;
                    }
                }
                Failure::Phase if ((u * 12.0 + k) as u32).is_multiple_of(3) => self.rect(-rad, k * 2.0, 2.0 * rad, 2.0, ink),
                Failure::Phase => {}
                Failure::Spiral => {
                    for j in (1..=6).map(f64::from) {
                        let (sin, cos) = (u * 7.0 + j * 0.19).sin_cos();
                        let d = j * h * (1.0 - u) * 0.31;
                        self.rect(d * cos, d * sin, 2.0, 2.0, ink);
                    }
                }
                Failure::Cloud => {
                    let x = rad * (1.0 + 0.47 * (k * 6.7).sin());
                    self.c.disc(x, 0.0, h * 0.46 * (1.0 - u), if i % 3 > 0 { ink } else { WHITE });
                }
            }
        }
    }
    /// The last explosion, `t` seconds after its start.
    fn core_blast(&mut self, t: f64, r: f64) {
        let fade = (1.0 - t).max(0.0);
        self.c.save();
        self.c.alpha(fade * fade);
        self.c.circle(0.0, 0.0, r * (0.65 + t * 2.6), GOLD);
        for j in 0..32 {
            let k = f64::from(j);
            self.c.rotate(TAU / 32.0);
            let reach = r * (0.35 + t * (1.5 + (13.0 * k).sin()));
            self.rect(reach, 0.0, (r * fade * 0.23).max(2.0), 1.0 + f64::from(j % 2), if j % 3 > 0 { ORANGE } else { WHITE });
        }
        self.blaze(0.0, 0.0, r * 0.84, t / 0.88);
        for j in (0..9).map(f64::from) {
            let (sin, cos) = (j * 2.4).sin_cos();
            self.blaze(cos * r * 0.56, sin * r * 0.56, r * 0.45, (t - j * 0.035) / 0.57);
        }
        self.glare(t, r);
        self.c.alpha(fade.powf(1.3));
        for i in 0..46 {
            let k = f64::from(i);
            let ((sin, cos), v) = ((k * 2.4).sin_cos(), r * (0.48 + 0.28 * (45.0 * k).sin() + 1.38 * t));
            self.rect(cos * v, sin * v, f64::from(i % 3 + 1), 2.0, if i % 4 > 0 { GOLD } else { WHITE });
        }
        self.c.restore();
    }
}
