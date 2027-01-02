//! Plain functions for check.mjs. One game at a time, and state goes out as a flat list of numbers.
use serde_json::{json, Value};
use shared::catalog::Item;
use shared::combat::*;
use shared::cpu::autopilot;
use shared::fleet::{build_cpu, Fleet, Levels, Seen, Ship};
use shared::math;
use std::cell::RefCell;

thread_local! {
    static GAME: RefCell<Option<Game>> = const { RefCell::new(None) };
    static OUT: RefCell<Vec<u8>> = const { RefCell::new(Vec::new()) };
}
fn game<T>(f: impl FnOnce(&mut Game) -> T) -> T {
    GAME.with(|g| f(g.borrow_mut().as_mut().expect("call game_new first")))
}
/// Returns where the bytes are, with their length in the upper half.
fn out(bytes: Vec<u8>) -> u64 {
    OUT.with(|o| {
        *o.borrow_mut() = bytes;
        let o = o.borrow();
        (o.len() as u64) << 32 | o.as_ptr() as usize as u64
    })
}

#[no_mangle]
pub extern "C" fn sin(x: f64) -> f64 {
    math::sin(x)
}
#[no_mangle]
pub extern "C" fn cos(x: f64) -> f64 {
    math::cos(x)
}
#[no_mangle]
pub extern "C" fn atan2(y: f64, x: f64) -> f64 {
    math::atan2(y, x)
}
#[no_mangle]
pub extern "C" fn asin(x: f64) -> f64 {
    math::asin(x)
}
#[no_mangle]
pub extern "C" fn input(len: usize) -> *mut u8 {
    OUT.with(|o| {
        *o.borrow_mut() = vec![0; len];
        o.borrow_mut().as_mut_ptr()
    })
}
fn read() -> Value {
    OUT.with(|o| serde_json::from_slice(&o.borrow()).expect("valid JSON"))
}

fn levels(v: &Value) -> Levels {
    let mut l = Levels::default();
    for (k, n) in v.as_object().into_iter().flatten() {
        l[Item::parse(k).expect("known item")] = n.as_u64().unwrap_or(0) as u8;
    }
    l
}
fn items(v: &Value) -> Vec<Item> {
    v.as_array().into_iter().flatten().filter_map(|k| Item::parse(k.as_str()?)).collect()
}
fn fleet(v: &Value) -> Fleet {
    let fac = |v: &Value| v["fac"].as_i64().filter(|f| *f >= 0).map(|f| f as u8);
    let ship = |b: &Value| {
        b.is_object().then(|| Ship {
            id: b["id"].as_u64().unwrap_or(0) as u8, fac: fac(b), kills: b["kills"].as_u64().unwrap_or(0) as u32,
            name: b["name"].as_str().unwrap_or("").into(), levels: levels(&b["levels"]), paid: levels(&b["paid"]),
            old: b["old"].as_bool().unwrap_or(false), w: items(&b["w"]), a: items(&b["a"]),
        })
    };
    Fleet {
        cash: v["cash"].as_i64().unwrap_or(0) as i32, cap: v["cap"].as_i64().unwrap_or(0) as i32, free: v["free"].as_bool().unwrap_or(false),
        fac: fac(v), ships: v["ships"].as_array().into_iter().flatten().map(ship).collect(),
    }
}
fn fleet_json(f: &Fleet) -> Value {
    let map = |l: &Levels| l.iter().map(|(k, n)| (k.id().to_string(), json!(n))).collect::<serde_json::Map<_, _>>();
    let ids = |l: &[Item]| l.iter().map(|k| k.id()).collect::<Vec<_>>();
    let ship = |b: &Ship| {
        json!({"id": b.id, "fac": b.fac.map_or(-1, i32::from), "kills": b.kills, "name": b.name, "levels": map(&b.levels),
            "paid": map(&b.paid), "old": b.old, "w": ids(&b.w), "a": ids(&b.a)})
    };
    json!({"cash": f.cash, "cap": f.cap, "free": f.free, "fac": f.fac.map_or(-1, i32::from),
        "ships": f.ships.iter().map(|b| b.as_ref().map(ship)).collect::<Vec<_>>()})
}

#[no_mangle]
pub extern "C" fn cpu_fleet() -> u64 {
    let v = read();
    let mut f = fleet(&v["fleet"]);
    let seen = Seen { items: items(&v["seen"]).iter().fold(0, |m, k| m | k.bit()), outranged: v["outranged"].as_bool().unwrap_or(false) };
    let n = |k: &str| v[k].as_u64().unwrap_or(0);
    build_cpu(&mut f, n("style") as usize, n("round") as usize, seen, n("skill") as u8);
    out(fleet_json(&f).to_string().into_bytes())
}

#[no_mangle]
pub extern "C" fn game_new() {
    let v = read();
    let fleets: Vec<Fleet> = v["fleets"].as_array().into_iter().flatten().map(fleet).collect();
    let open: Vec<usize> = v["open"].as_array().into_iter().flatten().map(|n| n.as_u64().unwrap_or(0) as usize).collect();
    let o = &v["opts"];
    let is = |k: &str, other: bool| o[k].as_bool().unwrap_or(other);
    let opts = Options {
        planet: is("planet", true), moon: o["moon"].as_bool(), rocks: o["rocks"].as_u64().unwrap_or(ROCKS.into()) as u32, classic: is("classic", false),
        practice: is("practice", false), invincible: is("invincible", false), infinite: is("infinite", false), respawn: is("respawn", false), predict: false,
        behavior: match o["behavior"].as_str() {
            Some("evasive") => Behavior::Evasive,
            Some("aggressive") => Behavior::Aggressive,
            _ => Behavior::Normal,
        },
    };
    let mut g = Game::new(&fleets.iter().collect::<Vec<_>>(), &open, v["seed"].as_u64().unwrap_or(0) as u32, opts);
    for i in 0..g.active.len() {
        let s = g.ship_mut(i);
        s.dummy = v["dummy"].as_u64() == Some(i as u64);
        s.moving = s.dummy;
    }
    GAME.with(|x| *x.borrow_mut() = Some(g));
}
#[no_mangle]
pub extern "C" fn game_auto(i: usize, skill: u8) -> u32 {
    game(|g| autopilot(g, i, skill))
}
#[no_mangle]
pub extern "C" fn game_step(a: u32, b: u32) {
    game(|g| {
        g.events.clear();
        g.step(&[a, b]);
    });
}
#[no_mangle]
pub extern "C" fn game_replace(side: u8, slot: usize) -> bool {
    game(|g| g.replace(side, slot))
}
/// Goes on from a save, which leaves out the memory of the computer pilots.
#[no_mangle]
pub extern "C" fn game_reload() -> usize {
    game(|g| {
        let bytes = g.save();
        let brains: Vec<_> = g.pilots.iter_mut().map(|p| p.brain.take()).collect();
        let events = std::mem::take(&mut g.events);
        *g = Game::load(&bytes).expect("a save can be loaded");
        g.pilots.iter_mut().zip(brains).for_each(|(p, b)| p.brain = b);
        g.events = events;
        bytes.len()
    })
}
/// Must list the same numbers in the same order as `state` in check.mjs.
#[no_mangle]
pub extern "C" fn game_state() -> u64 {
    game(|g| {
        let mut v: Vec<f64> = Vec::new();
        let b = |x: bool| f64::from(u8::from(x));
        let item = |i: Option<ShotKind>| match i {
            Some(ShotKind::Shard) => 99.0,
            Some(ShotKind::Item(i)) => f64::from(i as u8),
            None => -1.0,
        };
        v.extend([g.time, g.after.map_or(-1.0, f64::from), b(g.done), g.winner.map_or(-1.0, f64::from), f64::from(g.theme), f64::from(g.sky)]);
        v.push(g.need.iter().fold(0.0, |m, i| m + f64::from(1u32 << i)));
        v.extend([g.losses.len() as f64, f64::from(g.destroyed)]);
        for i in 0..g.active.len() {
            let (n, k) = (&g.intel[i], g.seen[i]);
            v.extend([n.taken, n.dealt, n.far, n.closing, n.top, f64::from(k)]);
            let s = g.ship(i);
            v.extend([
                f64::from(s.slot), s.hp, s.energy, s.x, s.y, s.vx, s.vy, s.angle, f64::from(s.steer_dir), s.steer_time, b(s.approach), b(s.locked), s.assist,
                s.gain, s.wake, b(s.thrust), s.hold, s.rest, s.turret, s.jump, s.ram, b(s.ram_ready), s.guard, s.charge, s.contact, s.cloak, s.reveal,
                f64::from(s.shield), b(s.barrier_on), s.spin, s.silent, s.immune, s.burn, s.rock_bump, s.bump, s.flash, s.hiss, f64::from(s.shown),
                s.kill_slot.map_or(-1.0, f64::from), b(s.down), b(s.exited), f64::from(s.build.kills), f64::from(s.last),
                f64::from(s.armed), b(s.scuttled), b(s.omni), f64::from(s.strafe), f64::from(s.drive), b(s.jets_on), f64::from(s.lock_ticks),
                f64::from(s.boost_ticks), s.boost, s.block_flash, s.break_flash, s.major_flash, s.trail_hp, s.trail_until,
            ]);
            v.extend(s.loops);
            v.extend(g.lines.iter().find(|l| l.paint == Paint::Violet && l.owner == s.team && s.hp > 0.0).map_or([0.0, 0.0], |l| [l.a, l.d]));
            v.extend(s.armor);
            v.extend(s.lit);
            v.extend(s.gear().iter().map(|q| s.cool[q.id as usize]));
            let c = s.cfg();
            v.extend([c.load, c.v, c.a, c.r, c.m, c.hp, c.bat, c.regen, c.shield, c.damage]);
            let f = forecast(s, &g.bodies, g.moon_spin, g.opts.classic);
            v.extend(f.map_or([0.0, 0.0], |f| [f64::from(f.kind), f.time]));
        }
        v.push(g.bodies.len() as f64);
        for o in &g.bodies {
            v.extend([f64::from(o.kind), o.x, o.y, o.vx, o.vy, o.r, if o.heavy() { 0.0 } else { o.hp }]);
        }
        v.push(g.shots.len() as f64);
        for p in &g.shots {
            v.extend([
                item(Some(p.id)), f64::from(p.l), f64::from(p.owner), p.slot.map_or(-1.0, f64::from), p.x, p.y, p.vx, p.vy, p.r, p.age, p.life, p.remaining, p.hp, p.max,
                p.dmg, p.power, p.guide, p.charge.unwrap_or(-1.0), b(p.contact), b(p.faded), b(p.split), b(p.mine.is_some_and(|m| m.parked)), b(p.mine.is_some_and(|m| m.chase)),
            ]);
        }
        v.push(g.waves.len() as f64);
        for w in &g.waves {
            v.extend([f64::from(w.owner), w.x, w.y, w.r, w.max, w.v, w.dmg, b(w.visual), w.struck.len() as f64, item(w.item.map(ShotKind::Item))]);
        }
        // The tractor vortex belongs to its ship above.
        let lines: Vec<_> = g.lines.iter().filter(|l| l.paint != Paint::Violet).collect();
        v.push(lines.len() as f64);
        for l in lines {
            v.extend([l.x, l.y, l.a, l.d, l.left, l.width, l.spread.unwrap_or(0.0)]);
        }
        v.push(g.events.len() as f64);
        for e in &g.events {
            v.extend([e.cue as u8 as f64, e.x, e.y, f64::from(e.team), e.ship.map_or(-1.0, |s| f64::from(g.pilots[s].team)), item(e.item), e.charge.unwrap_or(-1.0)]);
        }
        out(v.iter().flat_map(|x| x.to_le_bytes()).collect())
    })
}
