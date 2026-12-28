//! The computer pilot. It looks at the fight a few times per second and holds its keys in between.
use crate::catalog::{Item::*, Kind, STATION};
use crate::combat::*;
use crate::math::*;

#[derive(Clone, Copy, Debug)]
struct Track {
    at: Point,
    vx: f64,
    vy: f64,
    time: f64,
}
/// What the computer pilot remembers between two looks.
#[derive(Clone, Debug, Default)]
pub struct Brain {
    next: f64,
    action: Keys,
    turn_end: Option<f64>,
    track: Option<Track>,
    rear_until: f64,
    chase: f64,
    until: f64,
    side: f64,
    recover: bool,
}

#[derive(Clone, Copy, PartialEq)]
enum Tactic {
    Clear,
    Intercept,
    Other,
}

const TURNS: Keys = 1 << LEFT | 1 << RIGHT;

/// The keys for ship `i` at skill 0 to 2.
pub fn autopilot(game: &mut Game, i: usize, skill: u8) -> Keys {
    let delay = [0.5, 0.275, 0.15][skill as usize];
    let time = game.time;
    let s = game.ship_mut(i);
    if s.hp <= 0.0 || s.dummy || s.exited {
        return 0;
    }
    let mut mem = s.brain.take().unwrap_or(Brain { next: time + delay, ..Brain::default() });
    if time + 1e-7 < mem.next {
        if mem.turn_end.is_some_and(|end| time >= end) {
            mem.action &= !TURNS;
        }
    } else {
        mem.next = time + delay;
        mem.action = decide(game, i, skill, delay, &mut mem);
    }
    let action = mem.action;
    game.ship_mut(i).brain = Some(mem);
    action
}

fn or(x: f64, other: f64) -> f64 {
    if x == 0.0 { other } else { x }
}
fn sign(x: f64) -> f64 {
    if x == 0.0 { 0.0 } else { x.signum() }
}

fn decide(game: &Game, i: usize, skill: u8, delay: f64, mem: &mut Brain) -> Keys {
    let (s, t) = (game.ship(i), game.ship(usize::from(i == 0)));
    let (time, smart) = (game.time, skill > 0);
    let cloak = t.build.levels[A1];
    let flash = smart && t.hidden() && cloak > 0 && cloak < 4 && sin(time * 12.0) > -0.4;
    let blind = !t.in_play() || t.hidden() && !flash;
    // Between looks, extrapolate briefly, then widen the search.
    if !blind {
        let error = if !flash { 0.0 } else if skill == 2 { 14.0 } else { 36.0 };
        mem.track = Some(Track { at: at(t.x + error * sin(time * 7.0), t.y + error * cos(time * 7.0)), vx: t.vx, vy: t.vy, time });
    }
    let age = mem.track.map_or(0.0, |k| (time - k.time).min(2.0));
    let rel = match mem.track {
        Some(k) => frame(s.at(), at(k.at.x + k.vx * age, k.at.y + k.vy * age)),
        None => Frame { x: 0.0, y: 0.0, d: f64::INFINITY, a: s.angle },
    };
    let gun = s.gear().iter().find(|g| g.v > 0.0 && g.id.is_weapon() && g.id != W12);
    let lead = gun.map_or(0.0, |g| 1.4f64.min(rel.d / g.v));
    let inherit = gun.map_or(0.0, |g| g.inherit);
    let mut target = if blind {
        rel.a + sin(time) * (0.25 + age * 0.6)
    } else {
        atan2(rel.y + (t.vy - s.vy * inherit) * lead, rel.x + (t.vx - s.vx * inherit) * lead)
    };
    target += sin(time * 4.3 + i as f64 * 8.0) * [0.14, 0.06, 0.018][skill as usize];
    let (mut aim, mut gas, mut evade) = (target, rel.d > 335.0, false);
    let range = gun.map_or(310.0, |g| g.r);
    let mut route = None;
    if smart && !blind && rel.d > 470.0 {
        route = intercept_route(s, t, &game.bodies, range);
        if let Some(r) = route.filter(|r| diff(r.a - aim, TAU).abs() > 0.18 && rel.d > range) {
            aim = r.a;
            gas = true;
        }
    }
    for o in game.bodies.iter().filter(|b| b.heavy()) {
        let b = frame(s.at(), o.at());
        let bd = or(b.d, 1.0);
        let closing = ((s.vx - o.vx) * b.x + (s.vy - o.vy) * b.y) / bd;
        let v = dist(s.vx, s.vy);
        // Line up a flyby if the chase already leads past the planet. The slow hull needs a wider approach because
        // gravity curves its course more.
        if !game.opts.practice && o.kind == PLANET && !s.locked && b.d > 110.0 {
            let cross = (s.vx * b.y - s.vy * b.x) / bd;
            let miss = cross.abs() * b.d / or(v, 1.0);
            let side = or(or(sign(cross), sign(diff(b.a - rel.a, TAU))), 1.0);
            let wanted = 140.0 + 100.0 * clamp((175.0 - v) / 100.0, 0.0, 1.0);
            if b.d > 285.0 && b.d < 620.0 && rel.d > 540.0 && diff(b.a - rel.a, TAU).abs() < 0.92 {
                aim = b.a - side * asin(0.92f64.min(wanted / b.d));
                gas = true;
                break;
            }
            if b.d < 340.0 && closing > 0.0 {
                let safe = 112.0 + 85.0 * clamp((155.0 - v) / 85.0, 0.0, 1.0) * clamp((b.d - 110.0) / 210.0, 0.0, 1.0);
                if miss > safe {
                    continue;
                }
                aim = b.a - side * 1.8;
                gas = true;
                evade = true;
                break;
            }
        }
        if b.d < o.r + 67.0 + 0f64.max(closing) * 0.8 && closing > -35.0 {
            aim = b.a + PI + 0.48;
            gas = true;
            evade = true;
            break;
        }
        if diff(b.a - rel.a, TAU).abs() < asin(1f64.min(o.r / b.d)) && b.d < rel.d {
            aim = b.a + 1.48;
            gas = true;
            evade = true;
        }
    }
    let hostile: Vec<&Shot> = game.shots.iter().filter(|p| if i > 0 { p.owner == 0 } else { p.owner > 0 }).collect();
    let near = |p: &Shot| gap(s.at(), p.at());
    if hostile.iter().any(|p| p.is(W12) && near(p) < 810.0) {
        mem.rear_until = time + 3.0;
    }
    let running = !blind && rel.d > 250.0 && cos(t.angle - rel.a) > 0.48 && t.vx * cos(rel.a) + t.vy * sin(rel.a) > 80.0;
    mem.chase = if running && mem.rear_until > time { mem.chase + delay } else { 0f64.max(mem.chase - delay) };
    if smart && !game.bodies.is_empty() {
        if let Some(danger) = forecast(s, &game.bodies, game.moon_spin, false).filter(|d| d.time < 1.7) {
            if let Some(o) = game.bodies.iter().find(|o| o.kind == danger.kind) {
                let b = frame(s.at(), o.at());
                gas = true;
                aim = b.a - or(sign(s.vx * b.y - s.vy * b.x), 1.0) * 2.26;
                evade = true;
            }
        }
    }
    if !evade && mem.chase > [3.0, 1.1, 0.6][skill as usize] && mem.until <= time {
        mem.until = time + 4.1;
        mem.chase = 0.0;
        mem.side = if sin(time) > 0.0 { 1.0 } else { -1.0 };
    }
    let mut tactic = if evade { Tactic::Clear } else { Tactic::Intercept };
    if !evade && mem.until > time {
        let rem = mem.until - time;
        if rem > 2.8 {
            aim = rel.a + mem.side * 1.94;
            gas = true;
            tactic = Tactic::Other;
        } else if rem > 1.4 {
            aim = target;
            gas = false;
            tactic = Tactic::Other;
        } else if !blind {
            aim = atan2(rel.y + t.vy * 2.0, rel.x + t.vx * 2.0) + mem.side * 0.51;
            gas = true;
            tactic = Tactic::Other;
        }
    } else if !evade && smart && rel.d > 600.0 && !blind && running && route.is_none() {
        aim = atan2(rel.y + t.vy * 1.45, rel.x + t.vx * 1.45);
    }
    if !evade && !blind && s.build.w.first() == Some(&W12) && rel.d < 510.0 {
        aim = rel.a + PI;
        gas = rel.d < 325.0;
        tactic = Tactic::Other;
    }
    if !evade && smart && s.shield == 0 && tactic == Tactic::Intercept && s.energy < 24.0 {
        let danger = hostile.iter().find(|p| {
            let v = frame(p.at(), s.at());
            let (dx, dy) = (p.vx - s.vx, p.vy - s.vy);
            p.dmg >= 12.0 && v.d < 270.0 && v.x * dx + v.y * dy > 0.968 * or(dist(dx, dy), 1.0) * v.d
        });
        if let Some(p) = danger {
            aim = frame(s.at(), p.at()).a + 1.6;
            gas = true;
            tactic = Tactic::Other;
        }
    }
    if game.opts.practice && game.opts.behavior == Behavior::Evasive {
        aim = rel.a + 2.2 + 0.45 * sin(time);
        gas = true;
    }
    if game.opts.practice && game.opts.behavior == Behavior::Aggressive && !evade {
        aim = target;
        gas = true;
    }
    if s.hull() == STATION && smart && !blind && !evade {
        let armor = &s.armor[..s.sectors()];
        let most = armor.iter().copied().fold(f64::NEG_INFINITY, f64::max);
        let best = armor.iter().position(|a| *a == most).unwrap_or(0);
        let inbound = hostile.iter().find(|p| near(p) < 205.0 && p.dmg >= 12.0).map(|p| frame(s.at(), p.at()).a);
        if let Some(a) = inbound.filter(|a| armor[best] > armor[s.zone(*a)]) {
            aim = a - (best as f64 + 0.5) * PI / 2.0;
            gas = false;
            tactic = Tactic::Other;
        } else if rel.d > 420.0 && route.is_some_and(|r| r.travel < 2.3) && time % 6.0 < 2.1 {
            aim = target;
            gas = false;
            tactic = Tactic::Other;
        }
    }
    let delta = diff(aim - s.angle, TAU);
    let close = s.gear().iter().any(|q| matches!(q.id, W15 | W7 | W8 | W3));
    if tactic == Tactic::Intercept && !evade && close && rel.d > 80.0 && delta.abs() < 0.64 {
        gas = true;
    }
    let mut keys: Keys = 0;
    if gas && delta.abs() < 1.1 {
        keys |= 1 << THRUST;
    }
    // Decide on a bounded turn, then coast until the next look.
    let rate = s.cfg().r * 0.06;
    let duration = delay.min(delta.abs() / (rate * if s.steer_time > 0.25 { 1.0 } else { 0.68 }));
    if delta.abs() > 0.025 {
        keys |= 1 << if delta < 0.0 { LEFT } else { RIGHT };
    }
    mem.turn_end = Some(time + duration);

    let inbound: Vec<&&Shot> = hostile.iter().filter(|p| near(p) < 125.0).collect();
    let danger = inbound.iter().any(|p| p.dmg > 12.0 && near(p) < 88.0);
    let d = rel.d;
    for q in s.gear() {
        let off = diff(s.angle - if q.v > 0.0 { target } else { rel.a }, TAU).abs();
        let aligned = off < 0.065 + 20.0 / (d + 1.0);
        let mut fire = match q.id {
            W1 => d < q.r && (aligned || q.l >= 3 && off < 0.32),
            W3 | W6 => d < q.r,
            W4 => match game.shots.iter().find(|p| p.owner as usize == i && p.is(W4)) {
                Some(shell) => !blind && gap(shell.at(), t.at()) < 75.0,
                None => !blind && d < q.r + 15.0 && aligned,
            },
            W7 | W8 | W15 => d < q.r + 12.0 && off < 0.33,
            W9 => (d < 310.0 || blind) && s.energy > 38.0,
            W10 => {
                if s.charge > 0.0 {
                    s.charge < 1.0 || !aligned && d < q.r + 80.0
                } else {
                    d < 650.0
                }
            }
            W11 => d < q.r && off < 1.0,
            W12 => d < q.r && diff(s.angle - rel.a, TAU).abs() > 2.7,
            A16 => inbound.iter().any(|p| near(p) <= q.r) || d < q.r && s.energy > 44.0,
            A11 => danger,
            A1 => s.cloak == 0.0 && d > 335.0 && s.energy > 65.0,
            A3 => {
                let guns = s.gear().iter().filter(|g| g.id.kind() == Kind::Weapon).map(|g| g.e);
                let reserve = guns.fold(22.0, f64::max);
                !blind && d < q.r && d > 120.0 && s.energy > reserve + q.drain * delay + 5.0
                    && (d < 900.0 || running || s.hull() == STATION || time % 3.0 < 1.0)
            }
            A8 => !blind && d < q.r && off < 0.16,
            A7 => d < q.r * 0.87 || inbound.len() >= 3,
            _ => !blind && d < q.r + 15.0 && aligned,
        };
        if matches!(q.id, W4 | A1) && down(s.last, q.key) {
            fire = false;
        }
        if s.energy < 8.0 {
            mem.recover = true;
        }
        if s.energy > 35.0 {
            mem.recover = false;
        }
        if fire && (!mem.recover || s.charge > 0.0 || q.id == A11) {
            keys |= 1 << q.key;
        }
    }
    keys
}

#[derive(Clone, Copy)]
struct Route {
    cost: f64,
    a: f64,
    travel: f64,
}

/// Estimates firing opportunities on the nine nearest copies of the arena.
fn intercept_route(s: &Pilot, t: &Pilot, bodies: &[Body], range: f64) -> Option<Route> {
    let mut best: Option<Route> = None;
    let v = 50f64.max(s.cfg().v * 3.25);
    let acc = 1f64.max(s.cfg().a * 2.65);
    for time in [0.75, 1.75, 3.25, 5.0] {
        for i in -1..=1 {
            for j in -1..=1 {
                let dx = t.x - s.x + W * f64::from(i) + t.vx * time;
                let dy = t.y - s.y + H * f64::from(j) + t.vy * time;
                let (d, a) = (or(dist(dx, dy), 1.0), atan2(dy, dx));
                let closing = (s.vx * dx + s.vy * dy) / d;
                let travel = 0f64.max(d - range * 0.85) / v + diff(a - s.angle, TAU).abs() / (s.cfg().r * 0.06) + 0f64.max(v - closing) / acc * 0.36;
                let mut cost = travel + (travel - time).abs() * 0.74 + 0f64.max(24.0 - s.energy) / s.cfg().regen;
                if best.is_some_and(|b| cost > b.cost + 0.5) {
                    continue;
                }
                for o in bodies.iter().filter(|o| o.heavy()) {
                    let b = frame(s.at(), o.at());
                    let along = (dx * b.x + dy * b.y) / d;
                    let miss = (dx * b.y - dy * b.x).abs() / d;
                    if along > 0.0 && along < d {
                        if miss < o.r + 47.0 {
                            cost += 3.0;
                        } else if o.kind == PLANET && miss < 265.0 {
                            cost -= 0.46;
                        }
                    }
                }
                if best.is_none_or(|b| cost < b.cost) {
                    best = Some(Route { cost, a, travel });
                }
            }
        }
    }
    best
}
