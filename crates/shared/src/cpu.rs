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
    /// Whether the enemy was out of sight at the last look.
    blind: Option<bool>,
    /// Where a chase began, to notice when it leads nowhere.
    sample: Option<Sample>,
    futile: bool,
    strafing: bool,
    /// Waits until the battery is full enough for the howitzer.
    save_for_shell: bool,
}
#[derive(Clone, Copy, Debug)]
struct Sample {
    time: f64,
    d: f64,
    hp: f64,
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
    let (s, t) = (game.ship(i), game.ship(usize::from(i == 0)));
    if s.hp <= 0.0 || s.dummy || s.exited {
        return 0;
    }
    let blind = !t.in_play() || t.hidden();
    let s = game.ship_mut(i);
    let mut mem = s.brain.take().unwrap_or(Brain { next: time + delay, ..Brain::default() });
    // Look at once when the enemy cloaks or shows itself.
    if mem.blind.is_some_and(|b| b != blind) {
        mem.next = time;
    }
    mem.blind = Some(blind);
    if time + 1e-7 < mem.next {
        if !mem.strafing && mem.turn_end.is_some_and(|end| time >= end) {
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
    // The flicker of a cloaked ship is only for people. The computer never uses it.
    let blind = mem.blind == Some(true);
    // Between looks, extrapolate briefly, then widen the search, then give up.
    if !blind {
        mem.track = Some(Track { at: t.at(), vx: t.vx, vy: t.vy, time });
    } else if mem.track.is_some_and(|k| time - k.time > 1.5) {
        mem.track = None;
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
    let (mut aim, mut gas, mut evade) = (target, rel.d > 335.0 && !(blind && mem.track.is_none()), false);
    let range = gun.map_or(310.0, |g| g.r);
    let mut route = None;
    if smart && !blind && rel.d > 470.0 && mem.until <= time {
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
    let away = if blind { 0.0 } else { (t.vx * rel.x + t.vy * rel.y) / or(rel.d, 1.0) };
    let running = !blind && rel.d > 200.0 && away > 50.0;
    let reach = s.gear().iter().filter(|q| q.id.is_weapon() && !matches!(q.id, W9 | W12)).fold(80.0, |r, q| q.r.max(r));
    // Notice when a chase gets neither closer nor does damage, even within range.
    let chasing = !blind && rel.d > 335f64.min(155f64.max(reach * 0.55)) && mem.until <= time;
    match mem.sample.filter(|k| chasing && k.hp - t.hp < 3.0) {
        None => {
            mem.sample = chasing.then_some(Sample { time, d: rel.d, hp: t.hp });
            if blind {
                mem.chase = 0.0;
            }
        }
        Some(k) => {
            let elapsed = time - k.time;
            let level = skill as usize;
            let patience = if running && mem.rear_until > time {
                [2.5, 1.25, 0.8][level]
            } else if running && away > dist(s.vx, s.vy) * 0.83 {
                [3.6, 2.25, 1.65][level]
            } else {
                [5.0, 3.25, 2.55][level]
            };
            if elapsed >= patience {
                if k.d - rel.d < 60f64.max(elapsed * 32.0) {
                    mem.chase = 5.0;
                    mem.futile = true;
                }
                mem.sample = None;
            }
        }
    }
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
    if !blind && !evade && mem.chase > [3.0, 1.1, 0.6][skill as usize] && mem.until <= time {
        mem.until = time + 5.4;
        mem.chase = 0.0;
        mem.side = if sin(time) > 0.0 { 1.0 } else { -1.0 };
        if std::mem::take(&mut mem.futile) {
            mem.side = or(sign(cos(rel.a) * t.vy - sin(rel.a) * t.vx), mem.side);
        }
    }
    let mut tactic = if evade { Tactic::Clear } else { Tactic::Intercept };
    if !evade && mem.until > time && !blind {
        let rem = mem.until - time;
        if rel.d < 220f64.min(reach * 0.57) {
            mem.until = 0.0;
            aim = target;
            gas = false;
        } else if rem > 3.35 {
            // Lose the speed of the chase before trying to cut the enemy off.
            aim = if dist(s.vx, s.vy) > 55.0 { atan2(-s.vy, -s.vx) + mem.side * 0.32 } else { rel.a + mem.side * 1.65 };
            gas = true;
            tactic = Tactic::Other;
        } else if rem > 2.05 {
            aim = target;
            gas = false;
            tactic = Tactic::Other;
        } else {
            let cut = intercept_route(s, t, &game.bodies, reach);
            aim = cut.map_or_else(|| atan2(rel.y + t.vy * 2.0, rel.x + t.vx * 2.0), |r| r.a);
            if diff(aim - rel.a, TAU).abs() < 0.3 {
                aim += mem.side * 0.85;
            }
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
    if s.hull() == STATION && smart && !blind && !evade && tactic == Tactic::Intercept {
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
                    s.charge < 1.0 || !aligned || d > q.r + 25.0
                } else {
                    !blind && d < q.r + 350.0
                }
            }
            W11 => d < q.r && off < 1.0,
            W12 => d < q.r && diff(s.angle - rel.a, TAU).abs() > 2.7,
            A16 => inbound.iter().any(|p| !p.is(A8) && near(p) <= q.r) || d < q.r && s.energy > 44.0,
            A11 => danger,
            A1 => s.cloak == 0.0 && d > 335.0 && s.energy > 65.0,
            A3 => {
                let guns = s.gear().iter().filter(|g| g.id.kind() == Kind::Weapon).map(|g| g.e);
                let reserve = guns.fold(22.0, f64::max);
                !blind && d < q.r && d > 120.0 && s.energy > reserve + q.drain * delay + 5.0
                    && (d < 900.0 || running || s.hull() == STATION || time % 3.0 < 1.0)
            }
            A12 => {
                !blind && !down(s.last, q.key) && s.hp < 0.2 * s.cfg().hp && d < q.r * 0.88 && game.reserves(i).next().is_some() && t.shield == 0
            }
            A13 => {
                let strafe = smart && !blind && !evade && tactic == Tactic::Intercept && d < reach * 0.83 && off < 0.14 && s.energy > 20.0;
                if strafe {
                    keys &= !(TURNS | 1 << THRUST | 1 << REVERSE);
                    keys |= 1 << if d < 125.0 { REVERSE } else if sin(time * 1.7) > 0.0 { LEFT } else { RIGHT };
                }
                strafe
            }
            A14 => !blind && s.lock_ticks == 0 && s.boost_ticks == 0 && s.energy >= s.cfg().bat - 1e-7 && d > 790.0 && !danger,
            A8 => !blind && t.immune == 0.0 && d < q.r && off < 0.16,
            A7 => !blind && d < q.r * 0.87 || inbound.len() >= 3 || hostile.iter().any(|p| p.is(A8) && near(p) < 220.0),
            _ => !blind && d < q.r + 15.0 && aligned,
        };
        if blind {
            match q.id {
                W9 => {}
                W10 => fire = s.charge > 0.0,
                A16 => fire = inbound.iter().any(|p| !p.is(A8) && near(p) <= q.r),
                _ if q.id.is_weapon() => fire = false,
                _ => {}
            }
        }
        if q.id == W17 {
            if s.energy >= q.e {
                mem.save_for_shell = false;
            } else if s.cool[W17 as usize] == 0.0 {
                mem.save_for_shell = true;
            }
        }
        if matches!(q.id, W4 | A1 | A16) && down(s.last, q.key) {
            fire = false;
        }
        if s.energy < 8.0 {
            mem.recover = true;
        }
        if s.energy > 35.0 {
            mem.recover = false;
        }
        let jammed = s.spin > 0.0 && !q.id.is_weapon();
        let saving = mem.save_for_shell && q.id != W17 && !danger;
        if fire && !jammed && !saving && (!mem.recover || s.charge > 0.0 || matches!(q.id, A11 | A12 | A14)) {
            keys |= 1 << q.key;
        }
    }
    mem.strafing = s.gear().iter().any(|q| q.id == A13 && down(keys, q.key));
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
