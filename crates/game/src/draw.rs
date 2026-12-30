//! What a fight looks like, and the parts that all screens are made of.
use crate::app::{Mode, Screen, Ui};
use crate::canvas::{rgb, rgba, Align, Ink, GRAY, LOGO};
use crate::platform::random;
use crate::sound::Wave as Tone;
use shared::catalog::{hull, Item, Item::*, FACTIONS, HULL_ORDER, INTERCEPTOR, SHUTTLE, STATION};
use shared::combat::{forecast, Danger, Game, Paint, Pilot, ShotKind, MOON, PLANET};
use shared::math::{clamp, diff, dist, frame, wrap, H, PI, TAU, W};
use shared::sight::{damage_stage, flickers};
use std::collections::HashMap;

pub const WHITE: Ink = rgb(0xfff6dd);
pub const ICE: Ink = rgb(0xa6e4ff);
pub const RED: Ink = rgb(0xff603a);
pub const GOLD: Ink = rgb(0xffc54c);
pub const DARK: Ink = rgb(0x060b14);
pub const EDGE: Ink = rgb(0x415677);
pub const DIM: Ink = rgb(0xa0afc2);
pub const JADE: Ink = rgb(0x87f79e);
pub const PAPER: Ink = rgb(0xe6d8b9);
pub const ORANGE: Ink = rgb(0xffb452);
const PURE: Ink = rgb(0xffffff);

pub fn side(i: usize) -> Ink {
    if i == 0 { rgb(0x7cdeff) } else { rgb(0xffab50) }
}
pub fn faction_ink(f: u8) -> Ink {
    let color = FACTIONS[f as usize % 4].color;
    rgb(u32::from_str_radix(&color[1..], 16).unwrap_or(0xffffff))
}
pub fn faction_name(f: u8) -> &'static str {
    FACTIONS[f as usize % 4].name
}
pub fn short_name(item: Item) -> &'static str {
    match item {
        W1 => "MISSILE", W2 => "FUSION", W3 => "AUTO LASER", W4 => "FRAG", W6 => "TURRET", W7 => "SCATTER", W8 => "FLAME", W9 => "MINES",
        W10 => "CHARGE", W11 => "PLASMA", W12 => "REAR", W13 => "BEAM", W14 => "TWINS", W15 => "RAM", A16 => "PT DEF", A1 => "CLOAK",
        A3 => "TRACTOR", A7 => "RING", A8 => "DISRUPT", A11 => "BARRIER",
        _ => "SYSTEM",
    }
}
/// In the lists, the longest name is a little shorter.
pub fn list_name(item: Item) -> &'static str {
    if item == W6 { "AUTOCANNON" } else { item.info().name }
}
/// Where the shield sectors of a hull begin and end, clockwise from its nose.
fn sector_bounds(hull: u8) -> &'static [f64] {
    match hull {
        INTERCEPTOR => &[0.0, PI, TAU],
        STATION => &[0.0, PI / 2.0, PI, 1.5 * PI, TAU],
        _ => &[0.0, 1.95, TAU - 1.95, TAU],
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Camera {
    pub x: f64,
    pub y: f64,
    pub z: f64,
    /// The next picture jumps to the ships instead of gliding there.
    pub fresh: bool,
}

/// What the pictures of a fight remember between frames.
#[derive(Default)]
pub struct Hazards {
    /// The latest forecast for each ship, and when it was made.
    pub known: HashMap<usize, (Option<Danger>, f64)>,
    latch: bool,
    chirp: f64,
}
struct Marker {
    x: f64,
    y: f64,
    moon: bool,
    level: u8,
    players: Vec<usize>,
    a: f64,
}

impl Ui {
    pub fn rect(&mut self, x: f64, y: f64, w: f64, h: f64, ink: Ink) {
        self.c.rect(x, y, w, h, ink);
    }
    /// Text that starts at `x`.
    pub fn txt(&mut self, t: &str, x: f64, y: f64, ink: Ink, size: f64) {
        self.c.text(&t.to_uppercase(), x, y, ink, size, Align::Left);
    }
    /// Text that ends at `x`.
    pub fn txt_right(&mut self, t: &str, x: f64, y: f64, ink: Ink, size: f64) {
        self.c.text(&t.to_uppercase(), x, y, ink, size, Align::Right);
    }
    pub fn label(&mut self, t: &str, x: f64, y: f64, ink: Ink, size: f64) {
        self.c.label(t, x, y, ink, size);
    }
    pub fn panel(&mut self, x: f64, y: f64, w: f64, h: f64, line: Ink, fill: Ink) {
        self.rect(x + 2.0, y, w - 4.0, h, line);
        self.rect(x, y + 2.0, w, h - 4.0, line);
        self.rect(x + 2.0, y + 1.0, w - 4.0, h - 2.0, fill);
        self.rect(x + 1.0, y + 2.0, w - 2.0, h - 4.0, fill);
    }
    pub fn star(&mut self, x: f64, y: f64, n: f64, ink: Ink) {
        self.rect(x - n, y, n * 2.0 + 1.0, 1.0, ink);
        self.rect(x, y - n, 1.0, n * 2.0 + 1.0, ink);
        self.rect(x, y, 1.0, 1.0, WHITE);
    }
    /// An area that reacts to a click. Later ones lie on top. Tells whether the pointer is over it.
    pub fn hot(&mut self, x: f64, y: f64, w: f64, h: f64, act: impl FnOnce(&mut Ui) + 'static) -> bool {
        self.targets.push(crate::app::Target { area: [x, y, w, h], act: Box::new(act) });
        let (mx, my) = self.mouse;
        mx >= x && mx < x + w && my >= y && my < y + h
    }
    pub fn button(&mut self, t: &str, [x, y, w, h]: [f64; 4], ink: Ink, size: f64, act: impl FnOnce(&mut Ui) + 'static) {
        self.button_if(true, t, [x, y, w, h], ink, size, act);
    }
    /// A button that is gray and does nothing unless `on`.
    pub fn button_if(&mut self, on: bool, t: &str, [x, y, w, h]: [f64; 4], ink: Ink, size: f64, act: impl FnOnce(&mut Ui) + 'static) {
        let base = if !on { rgb(0x283340) } else if self.hot(x, y, w, h, act) { rgb(0xfff6de) } else { ink };
        let d = (h / 6.0).floor().min(7.0);
        self.rect(x + 4.0, y + h - 3.0, w - 8.0, 6.0, rgb(0x020306));
        self.rect(x + d, y, w - 2.0 * d, h, base);
        self.rect(x, y + d, w, h - 2.0 * d, base);
        for i in 0..d as i32 {
            let i = f64::from(i);
            self.rect(x + d - i, y + i, w - 2.0 * d + 2.0 * i, h - i * 2.0, base);
        }
        self.rect(x + d, y, w - 2.0 * d, 2.0, rgba(0xffffff73));
        self.rect(x + d, y + h - 4.0, w - 2.0 * d, 4.0, rgba(0x00000045));
        self.rect(x, y + d, 3.0, h - 2.0 * d, rgba(0xffffff4c));
        self.rect(x + w - 3.0, y + d, 3.0, h - 2.0 * d, rgba(0x00000036));
        let (tx, ty, color) = (x + w / 2.0, y + ((h - size * 7.0) / 2.0).floor() - 1.0, if on { rgb(0x070c15) } else { DIM });
        if size > 2.0 {
            self.c.bold(t, tx, ty, color, size);
        } else {
            self.label(t, tx, ty, color, size);
        }
    }

    /// The stars behind everything, on a surface of 640 by 360.
    fn field(&mut self, x: f64, y: f64, t: f64) {
        self.rect(0.0, 0.0, 640.0, 360.0, rgb(0x020414));
        for k in 0..self.dots.len() {
            let [u, v, i] = self.dots[k];
            let a = wrap(u - x * (0.015 + i * 0.025), 640.0);
            let b = wrap(v - y * (0.015 + i * 0.025), 360.0);
            let j = i + (t * 2.0 + u).sin() * 0.045;
            if j > 1.014 {
                let (x, y) = (self.c.settle(a), self.c.settle(b));
                self.c.save();
                self.c.translate(x, y);
                self.star(0.0, 0.0, 1.0, rgb(0x4265a2));
                self.c.restore();
            } else {
                let ink = if j > 0.975 { WHITE } else if j > 0.91 { rgb(0x85b8e4) } else if j > 0.59 { rgb(0x2d4877) } else { rgb(0x101b34) };
                self.c.speck(a, b, 1.0, ink);
            }
        }
    }
    pub fn deep_space(&mut self) {
        self.c.save();
        self.c.scale(2.0);
        self.field(self.clock * 35.0, self.clock * -9.0, self.clock);
        self.c.restore();
        let stops = [(0.0, rgba(0x16475275)), (0.5, rgba(0x211e3b50)), (1.0, rgba(0x00000a50))];
        self.c.shade([0.0, 0.0, 1280.0, 720.0], 24, |x, y| {
            crate::canvas::gradient(((dist(x - 895.0, y - 685.0) - 15.0) / 860.0).clamp(0.0, 1.0), &stops)
        });
    }
    pub fn shade_title(&mut self, title: &str, subtitle: &str) {
        self.deep_space();
        self.panel(38.0, 35.0, 1204.0, 650.0, rgb(0x748596), rgba(0x060b14df));
        self.c.bold(title, 640.0, 75.0, WHITE, 4.0);
        self.label(subtitle, 640.0, 127.0, DIM, 2.0);
        self.rect(97.0, 167.0, 1086.0, 1.0, EDGE);
    }
    pub fn logo(&mut self, id: u8, x: f64, y: f64, k: f64) {
        if id >= 2 {
            let ink = faction_ink(id);
            self.c.save();
            self.c.translate(x + 158.0 * k, y + 12.0 * k);
            self.c.scale(k);
            self.c.title(faction_name(id), 0.0, 0.0, [ink; 7], 6.0, Align::Center, 1.0, 1.0);
            self.rect(-133.0, 49.0, 266.0, 2.0, ink);
            self.c.restore();
        } else {
            let picture = LOGO + id as usize;
            let (w, h) = self.c.size(picture);
            self.c.picture(picture, None, [x, y, w * k, h * k]);
        }
    }

    fn ship_sprite(&mut self, f: u8, id: u8, [x, y, w, h]: [f64; 4], turn: f64, gray: bool) {
        let place = HULL_ORDER.iter().position(|o| *o == id).unwrap_or(0);
        let picture = 17 + 4 * place + f as usize % 4;
        let ((iw, ih), shape) = (self.c.size(picture), hull(id));
        self.c.sprite(if gray { GRAY + picture } else { picture }, x, y, w * iw / shape.w, h * ih / shape.h, turn);
    }
    pub fn hull_art(&mut self, id: u8, f: u8, x: f64, y: f64, size: f64) {
        let shape = hull(id);
        let k = size / shape.w.max(shape.h);
        self.ship_sprite(f, id, [x, y, shape.w * k, shape.h * k], 0.0, false);
    }

    pub fn team_name(&self, i: usize) -> &'static str {
        faction_name(self.faction[i.min(1)])
    }
    pub fn pilot_name(&self, i: usize) -> &'static str {
        match (self.mode == Mode::Online, i) {
            (true, 0) => "YOU",
            (true, _) => "FOE",
            (false, 0) => "P1",
            _ if self.solo => "CPU",
            _ => "P2",
        }
    }
    pub fn full_name(&self, i: usize) -> String {
        if self.mode == Mode::Online { self.online.names[i.min(1)].clone() } else { self.pilot_name(i).into() }
    }

    pub fn home(&mut self) {
        self.deep_space();
        self.c.sprite(PLANET as usize, 1194.0, 852.0, 1110.0, 1108.0, -0.08);
        let stops = [(0.0, rgba(0x02031100)), (0.42, rgba(0x02021760)), (1.0, rgba(0x01010aea))];
        // The shadow runs along a line from one point to the other.
        let ((ax, ay), (bx, by)) = ((822.0, 353.0), (1090.0, 758.0));
        let length = (bx - ax) * (bx - ax) + (by - ay) * (by - ay);
        self.c.shade([0.0, 280.0, 1280.0, 440.0], 32, |x, y| {
            crate::canvas::gradient((((x - ax) * (bx - ax) + (y - ay) * (by - ay)) / length).clamp(0.0, 1.0), &stops)
        });
        for i in 0..4u8 {
            let x = f64::from(i) * 273.0;
            self.c.title(faction_name(i), 143.0 + x, 32.0, [faction_ink(i); 7], 3.0, Align::Center, 0.8, 1.0);
            if i < 3 {
                self.rect(280.0 + x, 33.0, 2.0, 19.0, EDGE);
            }
        }
        self.rect(47.0, 76.0, 1170.0, 2.0, rgb(0x324768));
        let chrome = [0xedffff, 0xcee6f5, 0xb7ddff, 0x6ba9d6, 0xfef9da, 0xf3b458, 0xe77332].map(rgb);
        self.c.title("STAR", 61.0, 113.0, [WHITE; 7], 8.0, Align::Left, 2.0, 2.0);
        self.c.title("SKIRMISHERS", 46.0, 194.0, [rgb(0x582e27); 7], 12.0, Align::Left, 3.0, 2.0);
        self.c.title("SKIRMISHERS", 46.0, 187.0, chrome, 12.0, Align::Left, 3.0, 2.0);
        for i in 0..2u8 {
            let second = i == 1;
            self.c.save();
            let y = if second { 239.0 } else { 412.0 } + (self.clock * 0.86 + 3.0 * f64::from(i)).sin() * 5.0;
            self.c.translate(if second { 1028.0 } else { 738.0 }, y);
            self.c.rotate(if second { 4.21 } else { 1.05 });
            for k in 1..46 {
                let k = f64::from(k);
                let a = 1.0 - k / 46.0;
                self.c.alpha(a * a);
                let w = (5.0 + (k * 2.0 + self.clock * 25.0).cos()) * a;
                self.rect(-w * 3.0, 62.0 + k * 3.0, 6.0 * w, 4.0, if second { RED } else { rgb(0x177aff) });
                self.rect(-w, 62.0 + k * 3.0, 2.0 * w, 4.0, if second { GOLD } else { ICE });
                if k < 19.0 {
                    self.rect(-2.0, 62.0 + k * 3.0, 5.0, 3.0, WHITE);
                }
            }
            self.c.alpha(1.0);
            self.ship_sprite(i, INTERCEPTOR, [0.0, 0.0, 55.0, 145.0], 0.0, false);
            self.c.restore();
        }
        let menu = [
            ("ONLINE DUEL", Screen::Online), ("LOCAL PLAY", Screen::Local), ("OTHER GAME MODES", Screen::Modes),
            ("TUTORIAL", Screen::Academy), ("SETTINGS", Screen::Settings),
        ];
        for (i, (name, to)) in menu.into_iter().enumerate() {
            let ink = if i < 2 { ICE } else { PAPER };
            self.button(name, [53.0, 318.0 + i as f64 * 70.0, 449.0, 55.0], ink, 3.0, move |ui| {
                if to == Screen::Online { ui.open_online() } else { ui.go(to) }
            });
        }
        self.feedback_menu();
        self.rect(0.0, 680.0, 1280.0, 40.0, rgb(0x030612));
        self.rect(30.0, 680.0, 1220.0, 2.0, PAPER);
        self.txt("2264", 39.0, 693.0, PAPER, 2.0);
        self.txt_right("V 1.11 RUST", 1240.0, 693.0, PAPER, 2.0);
        if self.hot(515.0, 683.0, 250.0, 37.0, Ui::mute) {
            self.rect(539.0, 689.0, 202.0, 24.0, EDGE);
        }
        let sound = if self.sound.on { "M / SOUND ON" } else { "M / SOUND OFF" };
        self.label(sound, 640.0, 694.0, DIM, 2.0);
    }

    fn look_at(&mut self, g: &Game, seconds: f64) {
        if g.opts.practice {
            let s = g.ship(0);
            self.camera = Camera { x: s.x, y: s.y, z: 0.5, fresh: false };
            return;
        }
        let mut public = g.ships().filter(|q| q.in_play() && (!q.hidden() || self.solo && q.team == 0));
        let Some(a) = public.next() else { return };
        let b = public.next().unwrap_or(a);
        let d = frame(a.at(), b.at());
        let cam = &mut self.camera;
        let scale = 1.12f64.min(430.0 / (d.x.abs() + 70.0)).min(268.0 / (d.y.abs() + 64.0));
        let ease = 1.0 - (-seconds * 6.0).exp();
        cam.z = scale.min(cam.z + (scale - cam.z) * ease);
        let lag = if std::mem::take(&mut cam.fresh) { 0.0 } else { 1.0 - ease };
        // Bound camera lag during a wrap or reveal so both visible hulls stay in frame.
        let follow = |now: f64, mid: f64, size: f64, margin: f64| wrap(mid + clamp(diff(now - mid, size) * lag, -margin, margin), size);
        cam.x = follow(cam.x, a.x + d.x / 2.0, W, 236.0 / cam.z - d.x.abs() / 2.0);
        cam.y = follow(cam.y, a.y + d.y / 2.0, H, 146.0 / cam.z - d.y.abs() / 2.0);
    }
    pub fn point(&self, x: f64, y: f64) -> (f64, f64) {
        let c = &self.camera;
        (crate::canvas::round(270.0 + diff(x - c.x, W) * c.z), crate::canvas::round(180.0 + diff(y - c.y, H) * c.z))
    }

    /// Like `point`, but what is drawn until the next `restore` moves in steps of the screen's own pixels. Only the whole
    /// thing moves by that fraction, so its parts keep their places.
    pub fn moving(&mut self, x: f64, y: f64) -> (f64, f64) {
        let c = &self.camera;
        let (ex, ey) = (270.0 + diff(x - c.x, W) * c.z, 180.0 + diff(y - c.y, H) * c.z);
        let (px, py) = self.point(x, y);
        self.c.save();
        self.c.translate(self.c.settle(ex) - px, self.c.settle(ey) - py);
        (px, py)
    }

    fn pilot_art(&mut self, s: &Pilot, time: f64) {
        if s.exited {
            return;
        }
        let at = self.moving(s.x, s.y);
        self.pilot_art_at(s, at, time);
        self.c.restore();
    }
    fn pilot_art_at(&mut self, s: &Pilot, (x, y): (f64, f64), time: f64) {
        let team = usize::from(s.team).min(1);
        let fac = self.faction[team];
        let (z, h, w) = (self.camera.z, s.cfg().h * self.camera.z, s.cfg().w * self.camera.z);
        if s.hidden() {
            let own = self.solo && s.team == 0;
            if own || flickers(s, time) {
                self.c.save();
                self.c.alpha(if own { 0.62 } else { 0.18 });
                self.ship_sprite(fac, s.hull(), [x, y, w, h], s.angle + PI / 2.0, own);
                self.c.restore();
            }
            return;
        }
        // From 0 to 4, at 76, 51, 26 and 11 percent.
        let damage = damage_stage(s);
        // A short double wake follows the actual drift, even if the pilot turns to fire.
        if s.wake > 0.0 {
            let v = dist(s.vx, s.vy);
            let v = if v == 0.0 { 1.0 } else { v };
            let (dx, dy) = (s.vx / v, s.vy / v);
            for j in 1..=18 {
                let k = (f64::from(j) + (time * 32.0) % 1.0) / 19.0;
                let d = (s.cfg().h.min(s.cfg().w) * 0.31 + v * 0.32 * k) * z;
                self.c.alpha((s.wake * 3.0).min(1.0) * (1.0 - k));
                for wing in [-1.0, 1.0] {
                    let spread = wing * (2.0 + 4.0 * (1.0 - k)) * z;
                    let ink = if j < 6 { WHITE } else if fac > 0 { rgb(0xffac45) } else { rgb(0x7ae4ff) };
                    self.rect(x - dx * d + dy * spread, y - dy * d - dx * spread, 2.0, 2.0, ink);
                }
            }
            self.c.alpha(1.0);
        }
        if s.burn > 0.0 {
            self.star(x + 3.0, y, 4.0, RED);
        }
        if s.dummy {
            self.c.circle(x, y, 12.0, ORANGE);
            self.c.circle(x, y, 6.0, ICE);
            self.star(x, y, 3.0, RED);
            return;
        }
        if s.jump != 0.0 {
            for i in 0..6 {
                let (a, r) = (time * 4.0 + f64::from(i) * PI / 3.0, 20.0 + s.jump * 3.0);
                self.star(x + r * a.sin(), y + r * a.cos(), 3.0, ICE);
            }
            self.c.circle(x, y, 8.0 + 6.0 * s.jump, ICE);
            self.label(&format!("{:.1}", s.jump), x, y - h / 2.0 - 12.0, WHITE, 1.0);
        }
        if s.shield > 0 || s.guard > 0.0 {
            self.c.circle(x, y, w.max(h) * 0.61 + 2.0, if s.guard > 0.0 { GOLD } else { ICE });
        }
        if damage >= 3 {
            for j in 0..5 {
                let k = (time * 1.5 + f64::from(j) * 0.2) % 1.0;
                self.c.alpha(1.0 - k);
                let ink = if damage >= 4 && k < 0.35 { RED } else { rgb(0x767480) };
                self.rect(x - s.vx * 0.18 * k - 2.0 * (7.0 * k).sin(), y - s.vy * 0.18 * k - 10.0 * k, 4.0, 4.0, ink);
            }
        }
        self.c.alpha(1.0);
        self.c.save();
        self.c.translate(x, y);
        self.c.rotate(s.angle + PI / 2.0);
        self.hull_with_gear(s, fac, team, damage, time, w, h);
        self.c.restore();
        if self.screen == Screen::Fight && self.mode != Mode::Academy {
            let mark = self.pilot_name(team);
            let y0 = clamp(y - w.max(h) * 0.56 - 16.0, 2.0, 345.0);
            let x0 = clamp(x, 13.0, 526.0);
            let width = mark.len() as f64 * 6.0 + 5.0;
            self.rect(x0 - width / 2.0, y0, width, 11.0, rgba(0x010518ce));
            self.label(mark, x0, y0 + 2.0, side(team), 1.0);
            self.rect(x0 - 2.0, y0 + 11.0, 5.0, 1.0, side(team));
            self.rect(x0, y0 + 12.0, 1.0, 1.0, side(team));
        }
        let bounds = sector_bounds(s.hull());
        for i in 0..s.sectors() {
            let power = s.lit[i] * 4.0;
            if power <= 0.0 {
                continue;
            }
            self.c.alpha(power * if s.armor[i] < 2.0 { 0.65 + 0.34 * (time * 89.0).sin() } else { 1.0 });
            let (sr, cr) = (s.angle + PI / 2.0).sin_cos();
            let mut a = bounds[i];
            while a <= bounds[i + 1] {
                let (u, v) = ((w / 2.0 + 5.0) * a.sin(), -(h / 2.0 + 4.0) * a.cos());
                let (px, py) = (x + u * cr - v * sr, y + v * cr + u * sr);
                self.rect(px - 1.0, py - 1.0, 3.0, 3.0, rgb(0x1761ee));
                self.rect(px, py, 1.0, 1.0, rgb(0xb4fdff));
                a += 0.022;
            }
            self.c.alpha(1.0);
        }
    }
    /// The ship itself, around its own center and pointing up.
    #[allow(clippy::too_many_arguments)]
    fn hull_with_gear(&mut self, s: &Pilot, fac: u8, team: usize, damage: u8, time: f64, w: f64, h: f64) {
        let (z, trim) = (self.camera.z, faction_ink(fac));
        if s.ram > 0.0 {
            let reach = s.item(W15).map_or(0.0, |q| q.r) * z * (s.ram * 9.0).min(1.0);
            self.rect(-4.0, -reach, 8.0, reach, rgb(0x4e5c6f));
            self.rect(-2.0, -reach, 3.0, reach, rgb(0xcedae2));
            for u in [-5.0, 4.0] {
                self.rect(u, -reach * 0.76, 2.0, reach * 0.68, rgb(0x879bb1));
            }
            self.rect(-9.0, -reach - 3.0, 18.0, 6.0, rgb(0x7b8c98));
            self.rect(-9.0, -reach - 4.0, 18.0, 2.0, WHITE);
            self.rect(-4.0, -reach, 8.0, 2.0, GOLD);
        }
        if s.charge > 0.0 {
            let full = s.charge >= 1.0;
            self.c.disc(0.0, -h / 2.0, 3.0 + 9.0 * z * s.charge, if full { rgb(0x238cff) } else { rgb(0xed6724) });
            self.c.disc(0.0, -h / 2.0, 2.0 + 6.0 * z * s.charge, if full { PURE } else { GOLD });
        }
        let engine = s.build.levels[S1];
        if s.thrust && s.jump == 0.0 {
            let ports: &[f64] = match (s.hull(), fac) {
                (INTERCEPTOR, _) if engine == 4 => &[-6.0, -2.0, 2.0, 6.0],
                (INTERCEPTOR | STATION, _) => &[-3.0, 3.0],
                (_, 0) => &[-9.0, 9.0],
                (_, 1) => &[-15.0, 0.0, 15.0],
                (_, 2) => &[-18.0, 18.0],
                _ => &[-21.0, 21.0],
            };
            let back = match (s.hull(), fac) {
                (INTERCEPTOR, 3) => 0.35,
                (SHUTTLE, 2) => 0.31,
                _ => 0.414,
            };
            for port in ports {
                let (d, b) = (port * z, h * back);
                let l = (12.0 + 4.0 * f64::from(engine) + random() * 9.0) * z;
                self.rect(d - 2.0 * z, b, 4.0 * z, l * 0.8, trim);
                self.rect(d - z, b, (2.0 * z).max(1.0), l, side(team));
                self.rect(d - z, b + z, 2.0 * z, l * 0.6, WHITE);
            }
        }
        self.ship_sprite(fac, s.hull(), [0.0, 0.0, w, h], 0.0, false);
        if s.build.w.contains(&W6) {
            self.c.save();
            self.c.rotate(s.turret - s.angle - PI / 2.0);
            self.c.scale(z.max(0.65));
            let recoil = if s.cool[W6 as usize] > 0.15 { 2.0 } else { 0.0 };
            for (r, ink) in [(6.0, 0x263341), (5.0, 0x8392a1), (4.0, 0x384759)] {
                self.c.disc(0.0, 0.0, r, rgb(ink));
            }
            self.rect(-3.0, -3.0, 8.0, 2.0, trim);
            self.rect(-3.0, 2.0, 8.0, 2.0, trim);
            self.rect(1.0 - recoil, -1.0, 13.0, 3.0, rgb(0x84919c));
            self.rect(2.0 - recoil, -1.0, 11.0, 1.0, WHITE);
            self.rect(6.0 - recoil, -2.0, 3.0, 5.0, rgb(0x536378));
            self.rect(12.0 - recoil, -2.0, 3.0, 5.0, trim);
            self.c.restore();
        }
        if s.flash > 0.0 {
            self.c.alpha(0.6);
            self.rect(-2.0, -2.0, 5.0, 5.0, WHITE);
            self.c.alpha(1.0);
        }
        for i in 0..[0, 1, 3, 5, 7][damage as usize] {
            let u = if i % 2 == 1 { 1.0 } else { -1.0 } * w * 0.11;
            let v = f64::from((i * 7) % 15 - 5) * z;
            self.rect(u, v, 3.0, 3.0, rgb(0x342a30));
            if damage >= 2 && (time * 34.0 + f64::from(i)).sin() > 0.4 {
                self.rect(u, v, 2.0, 2.0, if i % 2 == 1 { GOLD } else { RED });
            }
        }
    }

    pub fn battle(&mut self, g: &Game, sec: f64) {
        self.look_at(g, sec);
        self.field(self.camera.x, self.camera.y, g.time);
        self.c.save();
        self.c.clip(0.0, 0.0, 540.0, 360.0);
        if self.rumble > 0.0 && self.prefs.shake {
            let (a, b) = (self.clock * 143.0, self.clock * 138.0);
            self.c.translate(crate::canvas::round(a.sin() * self.rumble * 8.0), crate::canvas::round(b.cos() * self.rumble * 8.0));
        }
        self.sky_art(g);
        self.paint_world(g, false);
        self.burst_art(sec);
        self.c.restore();
        self.cockpit(g);
        if g.time < 1.0 && g.after.is_none() && self.screen == Screen::Fight && self.mode != Mode::Academy {
            self.label("ENGAGE", 270.0, 14.0, WHITE, 2.0);
        }
        self.hazard_marks(g);
        if let Some(after) = g.after {
            for (i, q) in g.losses.iter().filter(|o| g.time - o.at <= 3.01).enumerate() {
                let team = q.team as usize;
                let text = format!("{} {} {} LOST", self.pilot_name(team), self.team_name(team), hull(q.hull).name);
                let y = 20.0 + i as f64 * 13.0;
                self.rect(165.0, y - 2.0, 210.0, 11.0, rgba(0x050910db));
                self.label(&text, 270.0, y, side(team), 1.0);
            }
            self.label(&format!("{:.1}", f64::from(after) / 120.0), 270.0, 49.0, GOLD, 1.0);
        }
        if g.opts.practice {
            if g.ship(0).hp <= 0.0 {
                self.label(if g.opts.respawn { "REBUILDING" } else { "ESC TO REFIT" }, 270.0, 164.0, GOLD, 2.0);
            }
            for s in g.ships().skip(1).filter(|s| s.hp > 0.0 && !s.hidden()) {
                let (x, y) = self.point(s.x, s.y);
                if !(6.0..=534.0).contains(&x) || !(6.0..=354.0).contains(&y) {
                    self.rect(clamp(x, 4.0, 532.0), clamp(y, 4.0, 352.0), 3.0, 3.0, if s.dummy { ORANGE } else { RED });
                }
            }
        }
    }

    pub fn paint_world(&mut self, g: &Game, mini: bool) {
        let z = self.camera.z;
        for b in &g.bodies {
            let (x, y) = self.moving(b.x, b.y);
            let d = b.r * z * 2.0;
            let picture = if b.kind == PLANET && g.theme > 0 { 12 + g.theme } else { b.kind };
            let (squeeze, turn) = if b.heavy() { (1.0, 0.0) } else { (0.83, b.x / 200.0 + g.time * 0.13) };
            self.c.sprite(picture as usize, x, y, d, d * squeeze, turn);
            self.c.restore();
        }
        for p in &g.shots {
            let (x, y) = self.moving(p.x, p.y);
            self.c.translate(x, y);
            self.c.rotate(p.vy.atan2(p.vx));
            self.shot_art(g, p, z);
            self.c.restore();
        }
        for l in &g.lines {
            let (x, y) = self.moving(l.x, l.y);
            self.c.translate(x, y);
            self.c.rotate(l.a);
            if let Some(spread) = l.spread {
                let (reach, phase) = (l.d * z, g.time - l.left);
                for i in 0..67 {
                    let i = f64::from(i);
                    let f = wrap(i * 0.618034 + phase * 2.85 + 1.0, 1.0);
                    let a = spread * (i * 8.3 + phase * 15.0).sin() * (0.68 + 0.31 * (i * 2.67).cos());
                    let w = crate::canvas::round(z * (10.0 - 8.0 * f) * (1.0 + 0.34 * (phase * 38.0 + i).cos())).max(1.0);
                    self.c.alpha((0.92 - 0.65 * f) * l.left / 0.025);
                    let ink = if f < 0.27 { 0xfff6a1 } else if f < 0.58 { 0xffd23a } else if f < 0.8 { 0xff7717 } else { 0xff3714 };
                    self.rect(reach * f * a.cos(), reach * f * a.sin() - w / 2.0, w * 1.6, w, rgb(ink));
                }
            } else {
                self.c.alpha(l.left / 0.075);
                let ink = match l.paint {
                    Paint::Red => 0xfc5a54,
                    Paint::Cyan => 0x64faff,
                    Paint::Zap => 0xd0feff,
                    Paint::Shock => 0xa9faff,
                    Paint::Violet => 0x8f79ee,
                };
                self.rect(0.0, -l.width / 2.0, l.d * z, l.width, rgb(ink));
            }
            self.c.restore();
        }
        for w in g.waves.iter().filter(|w| w.r > 0.0) {
            let ((x, y), r) = (self.moving(w.x, w.y), w.r * z);
            if w.visual {
                self.c.circle(x, y, r, RED);
            } else {
                self.c.ring(x, y, r, (z * 12.0).max(2.0), rgba(0x307cee77));
                self.c.ring(x, y, r, 2.0, ICE);
            }
            self.c.restore();
        }
        for s in g.ships().filter(|s| s.hp > 0.0) {
            self.pilot_art(s, g.time);
        }
        if !mini {
            self.particle_art();
        }
    }

    fn shot_art(&mut self, g: &Game, p: &shared::combat::Shot, z: f64) {
        let owner = usize::from(p.owner).min(1);
        match p.id {
            ShotKind::Item(W9) => {
                self.c.disc(0.0, 0.0, 5.0, rgb(0x424b57));
                self.rect(-3.0, -3.0, 7.0, 7.0, rgb(0x9da9b3));
                let trim = faction_ink(self.faction[owner]);
                for k in [-5.0, 4.0] {
                    self.rect(k, -2.0, 2.0, 5.0, trim);
                }
                self.rect(-2.0, -2.0, 5.0, 5.0, DARK);
                self.rect(-1.0, -1.0, 3.0, 3.0, if (p.age * 9.0).sin() > 0.0 { RED } else { rgb(0xa42b2b) });
            }
            ShotKind::Item(W11) => {
                let r = (z * (6.0 + 13.0 * (1.0 - p.age / p.life).max(0.0))).max(3.0);
                let inks = if p.faded { [0x7c48bf66, 0x673394ff, 0xac73dbff].map(rgba) } else { [rgba(0xc258ff77), rgb(0xba57ff), WHITE] };
                for (k, ink) in [1.0, 0.72, 0.38].into_iter().zip(inks) {
                    self.c.disc(0.0, 0.0, r * k, ink);
                }
            }
            ShotKind::Item(A8) => {
                for j in 0..14 {
                    let k = f64::from(j);
                    let ink = if j % 3 != 0 { rgb(0x32fbff) } else { WHITE };
                    self.rect(5.0 - k, (k * 1.5 + self.clock * 36.0).sin() * 2.0, 2.0, 2.0, ink);
                }
            }
            ShotKind::Item(W10 | W4) => {
                let shell = p.is(W4);
                self.c.disc(0.0, 0.0, (p.r * z).max(3.0), if shell { ICE } else if p.full { rgb(0x238cff) } else { GOLD });
                self.c.disc(0.0, 0.0, (p.r * z * 0.55).max(1.0), if p.faded { rgb(0x9450bf) } else { WHITE });
                if shell && g.ships().any(|s| s.team != p.owner && !s.hidden() && frame(s.at(), p.at()).d < 85.0) {
                    self.c.circle(0.0, 0.0, 8.0, WHITE);
                }
            }
            ShotKind::Item(W1 | W12) => {
                let aft = p.is(W12);
                let tip = if aft { ORANGE } else { RED };
                self.c.scale(z.max(0.42));
                self.rect(-23.0 - random() * 3.0, -1.0, 21.0, 2.0, if aft { GOLD } else { rgb(0x3aaaff) });
                self.rect(-10.0, 0.0, 7.0, 1.0, WHITE);
                self.rect(-6.0, -2.0, 3.0, 5.0, tip);
                self.rect(-5.0, -1.0, 10.0, 3.0, rgb(0x687886));
                self.rect(-5.0, -1.0, 10.0, 2.0, if aft { rgb(0xaebac7) } else { WHITE });
                self.rect(3.0, -1.0, 2.0, 3.0, tip);
                self.rect(5.0, -1.0, 2.0, 3.0, WHITE);
                self.rect(7.0, 0.0, 2.0, 1.0, WHITE);
            }
            ShotKind::Item(W2) => {
                let r = (p.r * z).max(3.0);
                self.rect(-r * 3.0, -1.0, r * 3.0, 3.0, RED);
                self.rect(-2.0 * r, -2.0, r * 2.0, 4.0, GOLD);
                let mut j = -r;
                while j <= r {
                    let w = (r * r - j * j).sqrt();
                    self.rect(-w, j, 2.0 * w, 1.0, rgb(0xff7626));
                    j += 1.0;
                }
                self.rect(-r * 0.78, -r * 0.78, 1.56 * r, 1.56 * r, GOLD);
                self.rect(-r * 0.5, -r * 0.5, r, r, WHITE);
            }
            ShotKind::Item(W14) => {
                self.rect(-2.0, 0.0, 3.0, 1.0, side(owner));
                self.rect(0.0, 0.0, 1.0, 1.0, WHITE);
            }
            _ => {
                self.rect(-4.0, 0.0, 6.0, 2.0, side(owner));
                self.rect(0.0, 0.0, 3.0, 2.0, WHITE);
            }
        }
    }

    /// Marks at the edge of the view that point to a planet or moon nearby.
    /// Forecasts are kept between looks, but never while the ship is concealed.
    fn hazard_marks(&mut self, g: &Game) {
        let mut marks: Vec<Marker> = Vec::new();
        for &i in &g.active {
            let s = &g.pilots[i];
            let secret = if self.solo { s.team > 0 } else { s.hidden() };
            if !s.in_play() || secret {
                self.hazards.known.remove(&i);
                continue;
            }
            let known = self.hazards.known.get(&i).copied().filter(|(_, at)| (0.0..0.075).contains(&(g.time - at)));
            let (danger, at) = known.unwrap_or_else(|| (forecast(s, &g.bodies, g.moon_spin, g.opts.classic), g.time));
            self.hazards.known.insert(i, (danger, at));
            let (sx, sy) = self.point(s.x, s.y);
            for b in g.bodies.iter().filter(|b| b.heavy()) {
                let (moon, r) = (b.kind == MOON, frame(s.at(), b.at()));
                let (x, y) = (sx + r.x * self.camera.z, sy + r.y * self.camera.z);
                let eta = danger.filter(|d| d.kind == b.kind).map_or(f64::INFINITY, |d| d.time - (g.time - at));
                let level = if eta <= 1.0 { 3 } else if eta <= 2.5 { 2 } else { 1 };
                let visible = (0.0..=540.0).contains(&x) && (0.0..=360.0).contains(&y);
                if level == 1 && (r.d > if moon { 350.0 } else { 650.0 } || visible) {
                    continue;
                }
                let (v, u) = r.a.sin_cos();
                let solid = |v: f64| if v == 0.0 { 0.00001 } else { v };
                let across = (if u >= 0.0 { 519.0 } else { 21.0 } - clamp(sx, 21.0, 519.0)) / solid(u);
                let down = (if v >= 0.0 { 344.0 } else { 16.0 } - clamp(sy, 16.0, 344.0)) / solid(v);
                let len = across.min(down);
                let (x, y) = (clamp(sx + len * u, 21.0, 519.0), clamp(sy + len * v, 16.0, 344.0));
                let team = s.team as usize;
                if let Some(near) = marks.iter_mut().find(|m| m.moon == moon && dist(m.x - x, m.y - y) < 36.0) {
                    near.players.push(team);
                    near.level = near.level.max(level);
                } else {
                    marks.push(Marker { x, y, moon, level, players: vec![team], a: r.a });
                }
            }
        }
        if marks.iter().any(|m| m.level == 3) {
            if !self.hazards.latch && g.time >= self.hazards.chirp {
                self.sound.tone(970.0, 540.0, 0.14, 0.065, Tone::Sine);
                self.hazards.chirp = g.time + 1.2;
            }
            self.hazards.latch = true;
        } else {
            self.hazards.latch = false;
        }
        marks.sort_by_key(|m| std::cmp::Reverse(m.level));
        let mut placed: Vec<(f64, f64)> = Vec::new();
        for Marker { mut x, mut y, moon, level, players, a } in marks {
            let (bottom, right) = (y > 180.0, x > 270.0);
            for _ in 0..4 {
                if !placed.iter().any(|(px, py)| (x - px).abs() < 43.0 && (y - py).abs() < 32.0) {
                    break;
                }
                if y == 16.0 || y == 344.0 {
                    x += if right { -44.0 } else { 44.0 };
                } else {
                    y += if bottom { -33.0 } else { 33.0 };
                }
            }
            placed.push((x, y));
            let ink = rgb([0xffe575, 0xff942e, 0xff4242][level as usize - 1]);
            self.c.save();
            self.c.translate(crate::canvas::round(x), crate::canvas::round(y));
            if level > 1 {
                self.c.alpha(0.72 + 0.28 * (self.clock * if level == 3 { 17.0 } else { 6.0 }).cos());
            }
            self.rect(-19.0, -14.0, 39.0, 29.0, rgba(0x020817db));
            self.c.save();
            self.c.rotate(a);
            for j in 0..5 {
                let j = f64::from(j);
                self.rect(10.0 + j, -4.0 + j, 1.0, 9.0 - j * 2.0, ink);
            }
            self.c.restore();
            self.c.disc(0.0, -3.0, if moon { 4.0 } else { 6.0 }, ink);
            if moon {
                self.c.disc(2.0, -5.0, 3.0, DARK);
            } else {
                self.rect(-8.0, -4.0, 17.0, 2.0, DARK);
                self.rect(-8.0, -3.0, 17.0, 1.0, ink);
            }
            self.c.alpha(1.0);
            for (j, &i) in players.iter().enumerate() {
                let x = if players.len() < 2 { 0.0 } else if j > 0 { 8.0 } else { -8.0 };
                self.label(self.pilot_name(i), x, 6.0, side(i), 1.0);
            }
            self.c.restore();
        }
    }

    pub fn shield_dial(&mut self, s: &Pilot, x: f64, y: f64, r: f64) {
        let bounds = sector_bounds(s.hull());
        for j in 0..s.sectors() {
            let n = s.armor[j];
            let ink = if n <= 0.0 { rgb(0x475460) } else if n <= 1.0 { RED } else if n < s.cfg().shield { GOLD } else { rgb(0x4dc9ff) };
            let mut a = bounds[j] + 0.09;
            while a < bounds[j + 1] - 0.08 {
                self.rect(x + r * a.sin(), y - r * a.cos(), 2.0, 2.0, ink);
                a += 0.04;
            }
        }
        self.hull_art(s.hull(), self.faction[usize::from(s.team).min(1)], x + 1.0, y + 1.0, r * 1.36);
    }

    fn sky_art(&mut self, g: &Game) {
        if !self.prefs.stars || g.sky == 0 {
            return;
        }
        let ink = rgb([0x4376d2, 0xdb4833, 0xffc67b, 0x7ca8d6][g.sky as usize - 1]);
        self.c.save();
        self.c.alpha(0.012);
        for j in 1..14 {
            self.c.disc(411.0, 75.0, f64::from(j) * 14.0, ink);
        }
        if g.sky == 3 {
            self.c.alpha(0.18);
            self.c.disc(411.0, 75.0, 9.0, ink);
        } else {
            for i in 0..520 {
                let k = f64::from(i);
                let r = k * 0.24;
                self.c.alpha(0.09 + 0.15 * k.sin().powi(2));
                let q = if g.sky == 1 { 5.0 * r / 125.0 + f64::from(i % 2) * PI + k.sin() * 0.36 } else { k * 0.71 };
                self.rect(410.0 + q.cos() * r, 76.0 + q.sin() * r * 0.3 - r * q.cos() * 0.4, 1.0, 1.0, ink);
            }
        }
        self.c.restore();
    }

    fn meter(&mut self, name: &str, y: f64, max: f64, now: f64, ink: Ink) {
        self.c.text(name, 548.0, y, WHITE, 1.0, Align::Left);
        let hp = name == "HP";
        for j in 0..(max / 4.0).ceil() as i32 {
            let x = 571 + j + if hp { 0 } else { j / 4 };
            let (top, h) = if hp { (2.0, 4.0) } else { (0.0, 7.0) };
            self.rect(x.into(), y + top, 1.0, h, if f64::from(j * 4) < now { ink } else { rgb(0x364457) });
        }
    }

    fn cockpit(&mut self, g: &Game) {
        self.rect(540.0, 0.0, 100.0, 360.0, rgb(0x070c16));
        self.rect(540.0, 0.0, 1.0, 360.0, EDGE);
        let range = g.opts.practice;
        let title = match (range, self.mode) {
            (true, _) => "SANDBOX".into(),
            (_, Mode::Academy) => "ACADEMY".into(),
            _ => format!("SKIRMISH {}/{}", self.record.len() + 1, self.rounds),
        };
        self.label(&title, 590.0, 9.0, PAPER, 1.0);
        let score = self.standing().score;
        for i in 0..if range { 1 } else { 2 } {
            let s = g.ship(i);
            let (y, ink) = (23.0 + i as f64 * 149.0, side(i));
            self.panel(545.0, y, 91.0, if range { 294.0 } else { 145.0 }, ink, rgb(0x0c1624));
            self.txt(&format!("{} {}", self.pilot_name(i), self.team_name(i)), 549.0, y + 6.0, ink, 1.0);
            if !range {
                self.txt_right(&score[i].to_string(), 632.0, y + 6.0, WHITE, 1.0);
            }
            if i > 0 && self.solo {
                if s.hidden() {
                    self.label("SIGNAL LOST", 590.0, y + 75.0, DIM, 1.0);
                } else {
                    self.hull_art(s.hull(), self.faction[1], 591.0, y + 67.0, 57.0);
                    self.label(s.build.title(), 590.0, y + 113.0, ink, 1.0);
                }
                continue;
            }
            self.meter("HP", y + 18.0, s.cfg().hp, s.hp, rgb(0x65ed71));
            self.meter("BAT", y + 28.0, s.cfg().bat, s.energy, rgb(0xff493a));
            self.shield_dial(s, 562.0, y + 54.0, 13.0);
            let count = match s.item(W9) {
                Some(q) => format!("FREE {}", q.n.saturating_sub(g.shots.iter().filter(|p| p.owner as usize == i && p.is(W9) && !p.dead).count())),
                None => format!("{} KILLS", s.build.kills),
            };
            self.txt(&count, 582.0, y + 43.0, GOLD, 1.0);
            let status = if s.hp <= 0.0 {
                "LOST".into()
            } else if s.jump > 0.0 {
                "IN JUMP".into()
            } else if s.cloak > 0.0 {
                "CLOAK".into()
            } else if s.shield > 0 {
                "BARRIER".into()
            } else if s.charge >= 1.0 {
                "CHARGED".into()
            } else if s.rest > 0.0 {
                "FIRING".into()
            } else if g.reserves(i).next().is_some() {
                format!("JUMP {}", cut(&self.binding(i, 9), 3))
            } else {
                "READY".to_string()
            };
            self.txt(&status, 582.0, y + 56.0, ICE, 1.0);
            for (j, q) in s.gear().iter().enumerate() {
                let row = y + 71.0 + 9.0 * j as f64;
                let ink = if s.cool[q.id as usize] > 0.0 || s.energy < q.e { rgb(0x858ca1) } else if q.id.is_weapon() { WHITE } else { ICE };
                self.txt(cut(&self.binding(i, q.key as usize), 4), 549.0, row, GOLD, 1.0);
                self.txt_right(cut(short_name(q.id), 10), 632.0, row, ink, 1.0);
            }
            self.label(s.build.title(), 590.0, y + if range { 258.0 } else { 135.0 }, ink, 1.0);
            if range {
                self.label(&format!("KILLS {}", g.destroyed), 590.0, 295.0, GOLD, 1.0);
                self.label("ESC  REFIT", 590.0, 306.0, ICE, 1.0);
            }
        }
        self.label(if self.mode == Mode::Online { "MENU" } else { "PAUSE" }, 590.0, 330.0, DIM, 1.0);
    }
}

pub fn cut(s: &str, n: usize) -> &str {
    s.char_indices().nth(n).map_or(s, |(i, _)| &s[..i])
}
/// A number with at most this many decimals, and no zeros at its end.
pub fn number(v: f64, decimals: i32) -> String {
    let k = 10f64.powi(decimals);
    // Exact halves go up. Most numbers that look like one, such as 2.6125, are really a little more or less.
    let half = (v * k).fract() == 0.5 && (v * 2f64.powi(decimals + 1)).fract() == 0.0;
    let v = if half { (v * k).ceil() / k } else { format!("{v:.*}", decimals as usize).parse().unwrap_or(v) };
    if v == 0.0 { "0".into() } else { v.to_string() }
}
pub fn new_dots() -> Vec<[f64; 3]> {
    (0..590).map(|_| [random() * 640.0, random() * 360.0, random()]).collect()
}
