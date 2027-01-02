//! What a fight looks like, and the parts that all screens are made of.
use crate::app::{Mode, Screen, Ui};
use crate::training::pace;
use crate::canvas::{rgb, rgba, Align, Ink, GRAY, LOGO, NAMES};
use crate::platform::random;
use crate::sound::Wave as Tone;
use shared::catalog::{hull, Item, Item::*, FACTIONS, HULL_ORDER, INTERCEPTOR, STATION};
use shared::combat::{forecast, Danger, Game, Line, Paint, Pilot, ShotKind, MOON, PLANET};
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
        W10 => "CHARGE", W11 => "PLASMA", W12 => "REAR", W13 => "BEAM", W14 => "TWINS", W15 => "RAM", W17 => "HOWITZER", A16 => "PT DEF", A1 => "CLOAK",
        A3 => "TRACTOR", A7 => "REPULSOR", A8 => "DISRUPT", A11 => "BARRIER", A12 => "DETONATE", A13 => "OMNI", A14 => "SUPERCHG",
        _ => "SYSTEM",
    }
}
/// In the lists, the longest names are a little shorter.
pub fn list_name(item: Item) -> &'static str {
    match item {
        W6 => "AUTOCANNON",
        A14 => "SUPERCHARGE",
        _ => item.info().name,
    }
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
    /// The slower ship, which the view follows on each axis while the ships are far apart: 0 or 1.
    pub anchor: [Option<u8>; 2],
}
impl Camera {
    pub fn at(x: f64, y: f64, z: f64) -> Camera {
        Camera { x, y, z, fresh: false, anchor: [None; 2] }
    }
}

/// The color of a charge from 0 to 1.
fn charge_ink(u: f64) -> Ink {
    rgb(if u >= 1.0 { 0x238cff } else if u >= 0.5 { 0xd37aff } else { 0xff831f })
}

type Ports = &'static [(f64, f64)];
/// Where flames leave a hull, in pixels of its picture: at the back, on the left edge (the right one mirrors it) and at
/// the front. In the order of the pictures 17 to 28.
const NOZZLES: [[Ports; 3]; 12] = [
    [&[(6.0, 58.0), (9.0, 58.0), (12.0, 58.0)], &[(2.0, 18.0), (1.0, 38.0)], &[(7.0, 0.0), (11.0, 0.0)]],
    [&[(7.5, 58.0), (14.5, 58.0)], &[(6.0, 18.0), (1.0, 43.0)], &[(8.0, 8.0), (14.0, 8.0)]],
    [&[(9.0, 58.0), (13.0, 58.0)], &[(1.0, 22.0), (4.0, 41.0)], &[(6.0, 3.0), (16.0, 3.0)]],
    [&[(8.0, 52.0), (14.0, 52.0)], &[(2.0, 25.0), (0.0, 44.0)], &[(9.0, 5.0), (13.0, 5.0)]],
    [&[(26.5, 37.0), (37.5, 37.0)], &[(5.0, 22.0), (0.0, 28.0)], &[(24.0, 12.0), (40.0, 12.0)]],
    [&[(20.0, 38.0), (32.0, 38.0), (44.0, 38.0)], &[(3.0, 24.0), (0.0, 30.0)], &[(25.0, 15.0), (39.0, 15.0)]],
    [&[(14.0, 34.0), (50.0, 34.0)], &[(1.0, 19.0), (5.0, 25.0)], &[(19.0, 13.0), (45.0, 13.0)]],
    [&[(7.0, 37.0), (49.0, 37.0)], &[(0.0, 20.0), (1.0, 28.0)], &[(6.0, 7.0), (50.0, 7.0)]],
    [&[(20.0, 50.0), (25.0, 50.0), (30.0, 50.0)], &[(1.0, 19.0), (0.0, 31.0)], &[(13.0, 4.0), (37.0, 4.0)]],
    [&[(20.0, 50.0), (25.0, 50.0), (30.0, 50.0)], &[(0.0, 18.0), (0.0, 31.0)], &[(14.0, 3.0), (36.0, 3.0)]],
    [&[(22.0, 50.0), (28.0, 50.0)], &[(1.0, 18.0), (0.0, 30.0)], &[(14.0, 13.0), (36.0, 13.0)]],
    [&[(21.0, 42.0), (27.0, 42.0)], &[(3.0, 12.0), (2.0, 34.0)], &[(11.0, 2.0), (37.0, 2.0)]],
];

/// The crests of the third and fourth faction.
const CRESTS: [[&str; 11]; 2] = [
    [".....x.....", "....xxx....", "....xxx....", ".xx..x..xx.", "x..x.x.x..x", "x...xxx...x", ".....x.....", "...xxxxx...", "....xxx....", ".....x.....", ".....x....."],
    [".....x.....", "....x.x....", "...x...x...", "..x.....x..", ".x.......x.", "xxxxxxxxxxx", ".x...x...x.", "..x..x..x..", "...x.x.x...", "....xxx....", ".....x....."],
];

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
    /// The sign of a faction around a place, `k` times its size.
    pub fn insignia(&mut self, id: u8, x: f64, y: f64, k: f64) {
        match id {
            0 => self.c.picture(LOGO, Some([3.0, 0.0, 103.0, 64.0]), [x - 13.0 * k, y - 8.0 * k, 26.0 * k, 16.0 * k]),
            1 => self.c.picture(LOGO + 1, Some([10.0, 2.0, 123.0, 57.0]), [x - 13.0 * k, y - 6.0 * k, 26.0 * k, 12.0 * k]),
            _ => {
                let ink = faction_ink(id);
                for (j, row) in CRESTS[usize::from(id) % 2].iter().enumerate() {
                    for (i, _) in row.bytes().enumerate().filter(|(_, c)| *c == b'x') {
                        self.rect(x + (i as f64 - 5.0) * k, y + (j as f64 - 5.0) * k, k, k, ink);
                    }
                }
            }
        }
    }
    pub fn logo(&mut self, id: u8, x: f64, y: f64, k: f64) {
        let round = crate::canvas::round;
        if id >= 2 {
            // The dots of the crest are whole pixels at every size.
            let step = round(5.0 * k).max(1.0);
            let height = 11.0 * step;
            let (left, top) = (round(x + (60.0 * k - height) * 0.5), round(y + (65.0 * k - height) * 0.5));
            self.insignia(id, left + 5.0 * step, top + 5.0 * step, step);
            self.c.picture(NAMES + usize::from(id) - 2, None, [round(x + 72.0 * k), round(y), round(244.0 * k), round(64.0 * k)]);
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
    /// A quarter of an empty hull, around the center of the whole one.
    pub fn hull_quarter(&mut self, f: u8, id: u8, [w, h]: [f64; 2], left: bool, top: bool) {
        let picture = GRAY + 17 + 4 * HULL_ORDER.iter().position(|o| *o == id).unwrap_or(0) + f as usize % 4;
        let ((iw, ih), shape) = (self.c.size(picture), hull(id));
        let (w, h) = (w * iw / shape.w / 2.0, h * ih / shape.h / 2.0);
        let part = [if left { 0.0 } else { iw / 2.0 }, if top { 0.0 } else { ih / 2.0 }, iw / 2.0, ih / 2.0];
        self.c.picture(picture, Some(part), [if left { -w } else { 0.0 }, if top { -h } else { 0.0 }, w, h]);
    }
    pub fn hull_art(&mut self, id: u8, f: u8, x: f64, y: f64, size: f64) {
        self.hull_picture(id, f, x, y, size, false);
    }
    pub fn hull_picture(&mut self, id: u8, f: u8, x: f64, y: f64, size: f64, gray: bool) {
        let shape = hull(id);
        let k = size / shape.w.max(shape.h);
        self.ship_sprite(f, id, [x, y, shape.w * k, shape.h * k], 0.0, gray);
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
        self.txt_right("V 1.131 RUST", 1240.0, 693.0, PAPER, 2.0);
        if self.hot(515.0, 683.0, 250.0, 37.0, Ui::mute) {
            self.rect(539.0, 689.0, 202.0, 24.0, EDGE);
        }
        let sound = if self.sound.on { "M / SOUND ON" } else { "M / SOUND OFF" };
        self.label(sound, 640.0, 694.0, DIM, 2.0);
    }

    /// Moves the view. Close to each other, both ships stay around its middle. Far apart, it follows one of them on each
    /// axis, so that nothing jumps when the shortest way between them changes to the other side of the map.
    fn look_at(&mut self, g: &Game, seconds: f64) {
        let reset = std::mem::take(&mut self.camera.fresh);
        let cam = &mut self.camera;
        if let Some((ahead, zoom)) = self.training.view().filter(|_| self.mode == Mode::Academy) {
            let s = g.ship(0);
            (cam.x, cam.y, cam.z) = (s.x + ahead, s.y, zoom);
            return;
        }
        if g.opts.practice {
            // The view itself never wraps around the map, because the stars behind it would jump.
            let s = g.ship(0);
            cam.x = if reset { s.x } else { cam.x + diff(s.x - cam.x, W) };
            cam.y = if reset { s.y } else { cam.y + diff(s.y - cam.y, H) };
            cam.z = 0.5;
            return;
        }
        let ease = |rate: f64| 1.0 - (-seconds * rate).exp();
        let solo = self.solo;
        let mut visible = g.ships().filter(|q| q.in_play() && (!q.hidden() || solo && q.team == 0) || q.down && g.after.is_some());
        let (first, second) = (visible.next(), visible.next());
        let obscured = second.is_none() && g.ships().all(Pilot::in_play);
        let cloaked = 0.3 * 3000.0 / W;
        let Some(a) = first else {
            if obscured {
                cam.z += (cloaked - cam.z) * ease(4.0);
            }
            return;
        };
        let b = second.unwrap_or(a);
        let (mut target, mut limit) = (if obscured { cloaked } else { 1.12 }, 1.12f64);
        for axis in 0..2 {
            let across = axis == 0;
            let (size, span, pad, screen) = if across { (W, 430.0, 70.0, 540.0) } else { (H, 268.0, 64.0, 360.0) };
            let of = |s: &Pilot| if across { (s.x, s.vx) } else { (s.y, s.vy) };
            let ((pa, va), (pb, vb)) = (of(a), of(b));
            let now = if across { &mut cam.x } else { &mut cam.y };
            let anchor = &mut cam.anchor[axis];
            let sep = diff(pb - pa, size);
            let (distance, ratio) = (sep.abs(), sep.abs() / size);
            // The slower ship stays the one to follow until they are close again.
            if reset || ratio <= 0.2 {
                *anchor = None;
            }
            if ratio > 0.2 && anchor.is_none() {
                *anchor = Some(u8::from(va.abs() > vb.abs()));
            }
            let u = clamp((ratio - 0.2) / 0.27, 0.0, 1.0);
            let weight = u * u * (3.0 - 2.0 * u);
            let offset = sep * (1.0 - weight) / 2.0;
            let focus = if *anchor == Some(1) { pb - offset } else { pa + offset };
            let lag = diff(*now - focus, size);
            *now = if reset { focus } else { *now - lag * ease(8.0) };
            // Goes over to the zoom that shows the whole axis without a sudden stop.
            let (fit, wide) = (span / (distance * (1.0 + weight) + pad), screen / size);
            let blend = 0f64.max(0.045 - (fit - wide).abs());
            target = target.min(fit.max(wide) + blend * blend / 0.18);
            let far = diff(pa - *now, size).abs().max(diff(pb - *now, size).abs());
            limit = limit.min((screen / 2.0 - 18.0 * (1.0 - weight)) / far.max(1.0));
        }
        let rate = if target < cam.z { 8.0 } else { 4.1 };
        cam.z = if reset { target } else { limit.min(cam.z + (target - cam.z) * ease(rate)) };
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
        if s.exited || s.team > 0 && self.mode == Mode::Academy && self.training.alone() {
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
        if !(-45.0..=585.0).contains(&x) || !(-45.0..=405.0).contains(&y) {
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
        if s.dummy && self.mode != Mode::Academy {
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
        if s.spin > 0.0 {
            for j in 0..3 {
                let (a, d) = (time * 7.0 + f64::from(j) * TAU / 3.0, 6.0 + w.max(h) * 0.5);
                self.star(x + a.cos() * d, y + a.sin() * d, 2.0, ICE);
            }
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
        self.hull_with_gear(s, fac, damage, time, w, h);
        self.c.restore();
        let inside = (0.0..=540.0).contains(&x) && (0.0..=360.0).contains(&y);
        if inside && self.screen == Screen::Fight && self.mode != Mode::Academy {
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
    fn hull_with_gear(&mut self, s: &Pilot, fac: u8, damage: u8, time: f64, w: f64, h: f64) {
        let (z, trim) = (self.camera.z, faction_ink(fac));
        if s.ram > 0.0 {
            let reach = s.item(W15).map_or(0.0, |q| q.r) * z * (s.ram * 9.0).min(1.0);
            self.c.save();
            self.c.stretch(0.68 * z, 1.0);
            self.rect(-4.0, -reach, 8.0, reach, rgb(0x4e5c6f));
            self.rect(-2.0, -reach, 3.0, reach, rgb(0xcedae2));
            for u in [-5.0, 4.0] {
                self.rect(u, -reach * 0.76, 2.0, reach * 0.68, rgb(0x879bb1));
            }
            self.rect(-9.0, -reach - 3.0, 18.0, 6.0, rgb(0x7b8c98));
            self.rect(-9.0, -reach - 4.0, 18.0, 2.0, WHITE);
            self.rect(-4.0, -reach, 8.0, 2.0, GOLD);
            self.c.restore();
        }
        if s.charge > 0.0 {
            let core = if s.charge >= 1.0 { PURE } else if s.charge >= 0.5 { rgb(0xffe5ff) } else { GOLD };
            self.c.disc(0.0, -h / 2.0, 3.0 + 9.0 * z * s.charge, charge_ink(s.charge));
            self.c.disc(0.0, -h / 2.0, 2.0 + 6.0 * z * s.charge, core);
        }
        self.jet_art(s, fac, time);
        let retired = s.team > 0 && self.mode == Mode::Academy && self.training.retired();
        self.ship_sprite(fac, s.hull(), [0.0, 0.0, w, h], 0.0, retired);
        if retired {
            self.hazard_bands(s);
        }
        if fac == 3 && s.hull() == STATION && z < 0.65 {
            let b = -crate::canvas::round(24.0 * z);
            self.rect(-1.0, b, 2.0, 2.0, rgb(0xfff4ff));
            self.rect(-2.0, b + 2.0, 4.0, 1.0, rgb(0xd87bff));
        }
        if s.build.w.contains(&W6) {
            self.c.save();
            self.c.rotate(s.turret - s.angle - PI / 2.0);
            self.c.scale(z);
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

    /// Soot, bare mounts and two yellow bands on an empty hull of the gunnery range.
    fn hazard_bands(&mut self, s: &Pilot) {
        let (half, tall) = ([10.0, 20.0, 24.0][usize::from(s.hull()).min(2)], s.cfg().h);
        self.c.save();
        self.c.scale(self.camera.z);
        for j in 0..9 {
            let k = f64::from(j);
            let (u, v) = ((k * 1.8).sin() * half * 0.51, (k * 4.1).cos() * tall * 0.28);
            self.rect(u, v, 4.0, 4.0, rgb(0x222a34));
            self.rect(u, v, 2.0, 2.0, rgb(0x080e16));
            if j % 3 == 0 {
                self.rect(u, v + 3.0, 1.0, 1.0, ORANGE);
            }
        }
        for sign in [-1.0, 1.0] {
            self.c.save();
            self.c.translate(0.0, sign * tall * 0.14);
            self.c.rotate(sign * 0.19);
            self.rect(-half, -2.0, 2.0 * half, 5.0, rgb(0x171414));
            let mut j = -half;
            while j < half - 2.0 {
                (0..4).map(f64::from).for_each(|k| self.rect(j + 2.0 - k * 0.6, k - 2.0, 3.0, 1.0, GOLD));
                j += 6.0;
            }
            self.c.restore();
        }
        self.c.restore();
    }

    /// The flames of the engines, and the small jets of the omni thrusters.
    fn jet_art(&mut self, s: &Pilot, fac: u8, time: f64) {
        let omni = s.build.levels[A13];
        let flying = s.thrust && s.jump == 0.0;
        if !flying && omni == 0 {
            return;
        }
        let place = 4 * HULL_ORDER.iter().position(|o| *o == s.hull()).unwrap_or(0) + usize::from(fac) % 4;
        let [aft, edges, nose] = NOZZLES[place];
        let ((w, h), z) = (self.c.size(17 + place), self.camera.z);
        let outer = rgb([0x64baff, 0xff602d, 0x9beb3d, 0xbc69ff][usize::from(fac) % 4]);
        let middle = if fac == 1 { rgb(0xffbd3c) } else { faction_ink(fac) };
        let boost = if s.omni && omni == 4 { 1.35 } else { 1.0 };
        let engine = 15.0 + 2.8 * f64::from(s.build.levels[S1]);
        let mut jet = |(x, y): (f64, f64), turn: f64, power: bool, small: bool| {
            let c = &mut self.c;
            c.save();
            c.translate((x - w / 2.0) * z, (y - h / 2.0) * z);
            c.rotate(turn);
            let width = (z * if small { 3.0 } else if s.hull() == INTERCEPTOR { 2.4 } else { 4.0 }).max(0.86);
            if small && z > 0.39 {
                c.fine(-width * 0.68, -2.0 * z, width * 1.36, 2.8 * z, rgb(0x45546b));
                c.fine(-width * 0.42, -z, width * 0.84, 1.4 * z, outer);
            }
            if power {
                let flicker = 2.0 * (time * 41.0 + x).sin() + (79.0 * time + y).sin();
                let length = (z * if small { 0.68 } else { 1.0 } * (engine + flicker) * boost).max(2.2);
                for (size, reach, ink) in [(1.0, 1.0, outer), (0.72, 0.72, middle), (0.46, 0.42, rgb(0xfffde6))] {
                    let d = (width * size).max(0.6);
                    c.fine(-d / 2.0, -0.9, d, length * reach * 0.63 + 1.0, ink);
                    c.fine(-d * 0.29, length * reach * 0.6, d * 0.58, length * reach * 0.4, ink);
                }
            }
            c.restore();
        };
        if flying {
            aft.iter().for_each(|p| jet(*p, 0.0, true, false));
        }
        if omni > 0 {
            nose.iter().for_each(|p| jet(*p, PI, s.drive < 0, true));
            for &(x, y) in edges {
                jet((x, y), PI / 2.0, s.strafe > 0, true);
                jet((w - x, y), -PI / 2.0, s.strafe < 0, true);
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
        if self.mode == Mode::Academy {
            self.range_marks(g);
        }
        self.burst_art(sec, g.time);
        self.c.restore();
        self.cockpit(g);
        if g.time < 1.0 && g.after.is_none() && self.screen == Screen::Fight && self.mode != Mode::Academy {
            self.label("ENGAGE", 270.0, 14.0, WHITE, 2.0);
        }
        self.hazard_marks(g);
        if g.after.is_some() && self.mode != Mode::Academy {
            for (i, q) in g.losses.iter().filter(|o| g.time - o.at <= 3.01).enumerate() {
                let team = q.team as usize;
                let text = format!("{} {} {} LOST", self.pilot_name(team), self.team_name(team), hull(q.hull).name);
                let y = 20.0 + i as f64 * 13.0;
                self.rect(165.0, y - 2.0, 210.0, 11.0, rgba(0x050910db));
                self.label(&text, 270.0, y, side(team), 1.0);
            }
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
            // Most shots of a long fight are out of view.
            let (x, y) = self.point(p.x, p.y);
            if !(-60.0..=600.0).contains(&x) || !(-60.0..=420.0).contains(&y) {
                continue;
            }
            let (x, y) = self.moving(p.x, p.y);
            self.c.translate(x, y);
            self.c.rotate(p.vy.atan2(p.vx));
            self.shot_art(g, p, z);
            self.c.restore();
        }
        for l in g.lines.iter().filter(|l| l.paint == Paint::Violet) {
            self.vortex(g, l);
        }
        for l in g.lines.iter().filter(|l| l.paint != Paint::Violet) {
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
            if w.item == Some(A12) {
                self.fireball(x, y, r, w.r / w.max, w.max * z);
            } else if w.visual {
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

    /// The pull of a tractor beam: six broken spirals whose bright ends travel toward the ship that pulls.
    fn vortex(&mut self, g: &Game, l: &Line) {
        let s = g.ship(usize::from(l.owner).min(1));
        if s.hp <= 0.0 {
            return;
        }
        let (z, reach) = (self.camera.z, l.d * self.camera.z);
        let long = s.cfg().h * z;
        let (end, phase) = ((long * 0.36).min(reach * 0.44), g.time / 0.6);
        let (x, y) = if s.hidden() { self.moving(l.x, l.y) } else { self.moving(s.x, s.y) };
        self.c.translate(x, y);
        self.c.rotate(l.a);
        let count = ((reach - end) / 2.0).round().max(4.0);
        for j in (0..6).map(f64::from) {
            for k in 0..=count as u32 {
                let t = f64::from(k) / count;
                let p = wrap(5.0 * t - phase + j * 0.21, 1.0);
                if p > 0.4 {
                    continue;
                }
                let a = t * 8.0 - PI * phase + j * PI / 3.0;
                let h = long.min(reach * 0.5) * (0.39 - 0.32 * t);
                let size = (z * if p < 0.09 { 3.7 } else { 2.55 }).round().max(1.0);
                self.c.alpha((0.22 + 1.18 * t) * (1.0 - p * 1.48) * (0.8 + 0.2 * a.sin()));
                let ink = rgb(if t > 0.87 { 0xe4d6ff } else if t > 0.64 { 0xbc9bff } else { 0x8f79ee });
                self.rect(reach - (reach - end) * t - size / 2.0, h * a.cos() - size / 2.0, size + 1.0, size, ink);
            }
        }
        self.c.restore();
    }

    /// The front of a self-destruct, with tongues of fire and sparks.
    fn fireball(&mut self, x: f64, y: f64, r: f64, progress: f64, most: f64) {
        let (z, fade) = (self.camera.z, 1.0 - progress);
        self.c.save();
        self.c.alpha(fade.max(0.0).powf(0.45));
        self.c.ring(x, y, r, (z * 11.0 * fade).max(2.0), rgb(0xff281a));
        self.c.ring(x, y, r * 0.98, (2.0 * z).max(1.0), rgb(0xffb142));
        for i in 0..94 {
            let k = f64::from(i);
            let seed = (47.0 * k + 1.0).sin().powi(2);
            let (d, reach, thick) = (r * (0.74 + 0.24 * seed), (0.05 + seed * 0.26) * r, (z * fade * (3.0 + seed * 7.0)).max(1.0));
            self.c.save();
            self.c.translate(x, y);
            self.c.rotate(k * TAU / 94.0);
            self.rect(d - reach, -thick / 2.0, reach, thick, rgb(if i % 3 != 0 { 0xe54115 } else { 0xff7514 }));
            self.rect(d - reach * 0.6, -thick * 0.27, reach * 0.6, (thick * 0.54).max(1.0), rgb(if i % 4 != 0 { 0xffae24 } else { 0xffed92 }));
            if i % 3 == 0 {
                self.rect(d + 4.0 * z, -1.0, (reach * 0.14).max(1.0), 1.0, rgb(0xfff1a1));
            }
            self.c.restore();
        }
        if progress < 0.47 {
            self.c.disc(x, y, (0.47 - progress) * most * 0.6, rgb(0xfff7cc));
        }
        self.c.restore();
    }

    fn shot_art(&mut self, g: &Game, p: &shared::combat::Shot, z: f64) {
        let owner = usize::from(p.owner).min(1);
        match p.id {
            ShotKind::Item(W9) => {
                self.c.scale((z * 0.87).max(0.41));
                let rim = rgb([0x71d6ff, 0xff4235, 0x92eb43, 0xc876ff][usize::from(self.faction[owner]) % 4]);
                let chase = p.mine.is_some_and(|m| m.chase);
                let lit = (p.age * if chase { 24.0 } else { 8.0 }).sin() > 0.0;
                for _ in 0..4 {
                    self.rect(-2.0, -8.0, 4.0, 5.0, rim);
                    self.rect(-1.0, -8.0, 2.0, 2.0, WHITE);
                    self.c.rotate(PI / 2.0);
                }
                self.c.disc(0.0, 0.0, 6.0, rim);
                self.c.disc(0.0, 0.0, 4.0, rgb(0x102333));
                self.rect(-2.0, -2.0, 4.0, 4.0, rgb(if lit { 0xff2821 } else { 0x7b1315 }));
                if lit {
                    self.rect(-1.0, -1.0, 2.0, 2.0, rgb(0xff8277));
                }
                if chase {
                    self.rect(-10.0, -1.0, if lit { 6.0 } else { 4.0 }, 2.0, GOLD);
                }
            }
            ShotKind::Item(W17) => {
                self.c.scale(z.max(0.35));
                self.rect(-32.0, -1.0, 29.0, 2.0, rgb(0xff6b2a));
                self.rect(-19.0, -1.0, 18.0, 2.0, GOLD);
                self.rect(-6.0, -3.0, 10.0, 6.0, rgb(0xb36936));
                self.rect(-4.0, -2.0, 11.0, 4.0, rgb(0xffe394));
                self.rect(2.0, -1.0, 7.0, 2.0, WHITE);
            }
            ShotKind::Item(W7) => {
                let r = (p.r * z).max(1.35);
                self.c.fine(-r * 2.6, -0.5, 2.0 * r, 1.0, side(owner));
                self.c.disc(0.0, 0.0, r, side(owner));
                self.c.disc(0.0, 0.0, (r * 0.6).max(0.8), WHITE);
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
                self.c.disc(0.0, 0.0, (p.r * z).max(if shell { 1.2 } else { 3.0 }), if shell { ICE } else { charge_ink(p.charge.unwrap_or(0.0)) });
                self.c.disc(0.0, 0.0, (p.r * z * 0.55).max(1.0), if p.faded { rgb(0x9450bf) } else { WHITE });
                if shell && g.ships().any(|s| s.team != p.owner && !s.hidden() && frame(s.at(), p.at()).d < 85.0) {
                    self.c.circle(0.0, 0.0, (7.0 * z).max(2.0), WHITE);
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

    /// The HP with a mark for every ten. A lost part stays white for a moment.
    fn health(&mut self, s: &Pilot, y: f64, time: f64) {
        let most = s.cfg().hp;
        let part = clamp(s.hp / most, 0.0, 1.0);
        let ink = if s.break_flash > 0.0 {
            GOLD
        } else if s.block_flash > 0.0 {
            rgb(0x51bdff)
        } else if part < 0.15 {
            RED
        } else if part < 0.3 {
            ORANGE
        } else {
            rgb(0x65ed71)
        };
        let hurt = s.major_flash > 0.0;
        self.c.text("HP", 548.0, y, if hurt { RED } else { WHITE }, 1.0, Align::Left);
        let trail = 0f64.max(s.trail_until - time);
        let ghost = s.hp + 0f64.max(s.trail_hp - s.hp) * 1f64.min(trail / 0.48);
        if hurt && (s.major_flash * 38.0).sin() > 0.0 {
            self.rect(569.0, y - 1.0, 65.0, 9.0, WHITE);
        }
        // How many of the 62 columns are full up to a value.
        let columns = |v: f64| (v * 62.0 / most).ceil().clamp(0.0, 62.0);
        let (full, white) = (columns(s.hp), columns(ghost));
        self.rect(571.0, y, 62.0, 7.0, rgb(0x354153));
        self.rect(571.0, y, white.max(full), 7.0, WHITE);
        self.rect(571.0, y, full, 7.0, ink);
        let ten = |j: i32| (f64::from(j) * most / 62.0 / 10.0).floor();
        for j in (1..62).filter(|j| ten(*j) != ten(j - 1)) {
            self.rect(f64::from(571 + j), y, 1.0, 4.0, DARK);
        }
    }
    fn battery(&mut self, s: &Pilot, y: f64) {
        self.c.text("BAT", 548.0, y, WHITE, 1.0, Align::Left);
        for j in 0..(s.cfg().bat / 4.0).ceil() as i32 {
            let ink = if f64::from(j * 4) < s.energy { 0xff493a } else { 0x364457 };
            self.rect(f64::from(571 + j + j / 4), y, 1.0, 7.0, rgb(ink));
        }
    }
    fn mine_meter(&mut self, most: usize, laid: usize, y: f64) {
        let left = most.saturating_sub(laid);
        let ink = if left == 0 { RED } else if left <= 2 { GOLD } else { JADE };
        self.rect(547.0, y, 87.0, 18.0, rgb(0x060e19));
        self.txt("MINES LEFT", 549.0, y + 2.0, WHITE, 1.0);
        self.txt_right(&left.to_string(), 632.0, y + 2.0, ink, 2.0);
        for j in 0..most {
            let (x, end) = (j * 60 / most, (j + 1) * 60 / most);
            self.rect((549 + x) as f64, y + 12.0, (end - x) as f64 - 1.0, 4.0, if j < left { ink } else { rgb(0x354153) });
        }
    }
    /// One row of the cockpit for each item: its key and its name, or what it does at the moment.
    fn gear_row(&mut self, s: &Pilot, i: usize, q: &shared::catalog::Spec, laid: usize, y: f64) {
        let ability = !q.id.is_weapon();
        let jammed = s.spin > 0.0 && ability;
        let key = self.binding(i, q.key as usize);
        self.txt(if jammed { "OFF" } else { cut(&key, 4) }, 549.0, y, GOLD, 1.0);
        let seconds = |ticks: u32| ticks.div_ceil(120);
        let mut ink = if jammed {
            RED
        } else if s.cool[q.id as usize] > 0.0 || s.energy < q.e {
            rgb(0x858ca1)
        } else if ability {
            ICE
        } else {
            WHITE
        };
        let name = match q.id {
            A12 => {
                self.txt("SD", 578.0, y, if s.armed > 0 { RED } else { ICE }, 1.0);
                for n in 0..3u8 {
                    let x = 600.0 + f64::from(n) * 12.0;
                    self.rect(x - 1.0, y - 1.0, 10.0, 9.0, rgb(0x1c324b));
                    self.rect(x, y, 8.0, 7.0, rgb(if n < s.armed { 0xff3326 } else { 0x5bfb80 }));
                    self.rect(x + 1.0, y + 1.0, 4.0, 1.0, WHITE);
                }
                return;
            }
            // A replacement ship with a smaller launcher can take over more mines than it can lay.
            W9 if laid > q.n => {
                ink = GOLD;
                format!("MINES {laid}/{}", q.n)
            }
            A13 if s.omni => {
                ink = JADE;
                "OMNI ON".into()
            }
            A14 if s.lock_ticks > 0 => {
                ink = RED;
                format!("DRAIN {}S", seconds(s.lock_ticks))
            }
            A14 if s.boost_ticks > 0 => {
                ink = JADE;
                format!("+{}% {}S", s.boost, seconds(s.boost_ticks))
            }
            A14 if s.energy < s.cfg().bat - 1e-7 => "NEED FULL".into(),
            _ => cut(short_name(q.id), 10).into(),
        };
        self.txt_right(&name, 632.0, y, ink, 1.0);
    }

    /// In place of an enemy, the lessons show what the range knows.
    fn range_panel(&mut self, s: &Pilot, speed: f64, y: f64) {
        let (alone, retired) = (self.training.alone(), self.training.retired());
        self.rect(546.0, y + 1.0, 89.0, 143.0, DARK);
        self.label(if retired { "RANGE TARGET" } else if alone { "FLIGHT DATA" } else { "RANGE CONTROL" }, 590.0, y + 12.0, GOLD, 1.0);
        if alone {
            self.label("SPEED", 590.0, y + 45.0, DIM, 1.0);
            self.label(&speed.round().to_string(), 590.0, y + 65.0, ICE, 2.0);
        } else {
            self.hull_picture(s.hull(), self.faction[1], 590.0, y + 61.0, 53.0, retired);
        }
        let text = if alone { "UNITS / S" } else if !retired { "DRILL" } else if s.hp > 0.0 { "UNCREWED" } else { "DESTROYED" };
        self.label(text, 590.0, y + 106.0, WHITE, 1.0);
    }
    fn cockpit(&mut self, g: &Game) {
        self.rect(540.0, 0.0, 100.0, 360.0, rgb(0x070c16));
        self.rect(540.0, 0.0, 1.0, 360.0, EDGE);
        let range = g.opts.practice;
        let title = match (range, self.mode) {
            (true, _) => "SANDBOX".into(),
            (_, Mode::Academy) => "ACADEMY".into(),
            _ => format!("SKIRMISH {}/{}", self.skirmish(), self.rounds),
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
            if i > 0 && self.mode == Mode::Academy && s.dummy {
                self.range_panel(s, pace(g.ship(0)), y);
                continue;
            }
            if i > 0 && self.solo {
                if s.hidden() {
                    self.label("VISION LOST", 590.0, y + 75.0, DIM, 1.0);
                } else {
                    self.hull_art(s.hull(), self.faction[1], 591.0, y + 67.0, 57.0);
                    self.label(s.build.title(), 590.0, y + 113.0, ink, 1.0);
                }
                continue;
            }
            self.health(s, y + 18.0, g.time);
            self.battery(s, y + 28.0);
            let mines = s.item(W9).map(|q| q.n);
            let laid = if mines.is_some() { g.shots.iter().filter(|p| p.owner == s.team && p.is(W9) && !p.dead).count() } else { 0 };
            if let Some(n) = mines {
                self.mine_meter(n, laid, y + 37.0);
            }
            // The meter for mines moves everything below it.
            let with = |with, without| y + if mines.is_some() { with } else { without };
            self.shield_dial(s, 562.0, with(67.0, 54.0), if mines.is_some() { 11.0 } else { 13.0 });
            self.txt(&format!("{} KILLS", s.build.kills), 582.0, with(57.0, 43.0), GOLD, 1.0);
            let status = if s.hp <= 0.0 {
                "LOST".into()
            } else if s.jump > 0.0 {
                "IN JUMP".into()
            } else if s.spin > 0.0 {
                format!("JAM {}", s.spin.ceil())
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
            self.txt(&status, 582.0, with(69.0, 56.0), ICE, 1.0);
            let (first, step) = if mines.is_some() { (80.0, 8.0) } else { (71.0, 9.0) };
            for (j, q) in s.gear().iter().enumerate() {
                self.gear_row(s, i, q, laid, y + first + step * j as f64);
            }
            if !range || s.gear().len() < 23 {
                self.label(s.build.title(), 590.0, if range { y + 264.0 } else { with(136.0, 135.0) }, ink, 1.0);
            }
            if range {
                self.label("ESC  REFIT", 590.0, 303.0, ICE, 1.0);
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
