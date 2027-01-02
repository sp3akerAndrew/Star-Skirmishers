//! What one player may know about a fight. The enemy's exact HP, battery, reserves and unused equipment are never sent.
use crate::catalog::{Item, Item::*, Kind};
use crate::combat::{Cue, Event, Game, Keys, Line, Loss, Paint, Pilot, ShotKind};
use crate::math::sin;
use serde::{Deserialize, Serialize};

/// Everything needed to draw the player's own ship and predict its flight.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct OwnShip {
    pub slot: u8,
    pub x: f32,
    pub y: f32,
    pub vx: f32,
    pub vy: f32,
    pub angle: f32,
    pub hp: f32,
    pub energy: f32,
    pub armor: [f32; 4],
    pub lit: [f32; 4],
    /// Seconds until each item is ready, in the order of the ship's gear.
    pub cool: Vec<f32>,
    pub thrust: bool,
    pub steer_dir: i8,
    pub steer_time: f32,
    pub approach: bool,
    pub locked: bool,
    pub assist: f32,
    pub gain: f32,
    pub wake: f32,
    pub hold: f32,
    pub rest: f32,
    pub turret: f32,
    pub jump: f32,
    pub ram: f32,
    pub guard: f32,
    pub charge: f32,
    pub cloak: f32,
    pub reveal: f32,
    pub shield: u8,
    pub barrier_on: bool,
    pub spin: f32,
    pub silent: f32,
    pub burn: f32,
    /// Jammed by a disruptor, taps on self-destruct, and the supercharge: steps without power, then steps of faster recharge.
    pub immune: f32,
    pub armed: u8,
    pub lock_ticks: u32,
    pub boost_ticks: u32,
    pub boost: f32,
    pub rock_bump: f32,
    pub bump: f32,
    pub flash: f32,
    pub exited: bool,
    pub kills: u32,
    /// The keys the server used for its latest step.
    pub keys: Keys,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct FoeShip {
    pub hull: u8,
    pub name: String,
    pub x: f32,
    pub y: f32,
    pub vx: f32,
    pub vy: f32,
    pub angle: f32,
    /// Left, right or neither, and for how long. A turn takes a moment to reach full speed.
    pub steer_dir: i8,
    pub steer_time: f32,
    pub thrust: bool,
    pub engine: u8,
    /// The level of the omni thrusters once used, and where they push: forward and right are 1.
    pub jets: u8,
    pub omni: bool,
    pub drive: i8,
    pub strafe: i8,
    pub jammed: bool,
    pub wake: f32,
    pub jump: f32,
    pub charge: f32,
    pub ram: f32,
    pub reach: f32,
    /// 0 is undamaged. 1 to 4 are the stages of visible damage and smoke.
    pub damage: u8,
    pub shield: bool,
    pub guard: bool,
    pub burn: bool,
    pub flash: bool,
    /// Only sent once the ship has used its autocannon.
    pub turret: Option<f32>,
    /// Shield sectors that were just hit.
    pub lit: Vec<LitSector>,
    /// Bits of the equipment used so far in this skirmish.
    pub used: u32,
}
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct LitSector {
    pub sector: u8,
    pub glow: f32,
    /// About to fail.
    pub weak: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum Foe {
    Visible(Box<FoeShip>),
    /// Cloaking I to III shows a faint outline now and then.
    Flicker { hull: u8, x: f32, y: f32, angle: f32 },
    Cloaked,
    Destroyed,
    Escaped,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct SeenEvent {
    pub cue: Cue,
    pub item: Option<ShotKind>,
    pub charge: Option<f32>,
    pub side: u8,
    /// Whether the ship on that side caused it, not a shot or a rock.
    pub own: bool,
    pub jumping: bool,
    /// Missing if it would give away a cloaked ship.
    pub place: Option<(f32, f32)>,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Reserve {
    pub slot: u8,
    pub hp: f32,
    pub armor: [f32; 4],
    pub kills: u32,
}
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct SeenBody {
    pub kind: u8,
    pub heavy: bool,
    pub x: f32,
    pub y: f32,
    pub vx: f32,
    pub vy: f32,
    pub r: f32,
}
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct SeenShot {
    pub id: ShotKind,
    pub side: u8,
    pub x: f32,
    pub y: f32,
    pub vx: f32,
    pub vy: f32,
    pub r: f32,
    pub age: f32,
    pub life: f32,
    pub faded: bool,
    /// How far a bolt was charged, whether a mine is chasing, and whether the shot survives a hit.
    pub charge: Option<f32>,
    pub chase: bool,
    pub tough: bool,
    /// How far it can still fly and how fast it homes.
    pub left: f32,
    pub guide: f32,
}
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct SeenWave {
    pub item: Option<Item>,
    pub side: u8,
    pub x: f32,
    pub y: f32,
    pub r: f32,
    pub max: f32,
    pub speed: f32,
    pub visual: bool,
}
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct SeenLine {
    pub side: u8,
    pub x: f32,
    pub y: f32,
    pub angle: f32,
    pub length: f32,
    pub left: f32,
    pub width: f32,
    pub paint: Paint,
    pub spread: Option<f32>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Sight {
    pub time: f64,
    pub theme: u8,
    pub sky: u8,
    pub moon_spin: f32,
    /// Steps left of the last three seconds after a ship is lost.
    pub after: Option<u32>,
    /// Sides that still have to choose a replacement ship.
    pub need: Vec<u8>,
    pub me: OwnShip,
    /// The player's ships that can still replace the current one.
    pub reserves: Vec<Reserve>,
    pub foe: Foe,
    pub losses: Vec<Loss>,
    pub bodies: Vec<SeenBody>,
    pub shots: Vec<SeenShot>,
    pub waves: Vec<SeenWave>,
    pub lines: Vec<SeenLine>,
    pub events: Vec<SeenEvent>,
}

fn own_ship(s: &Pilot, keys: Keys) -> OwnShip {
    OwnShip {
        slot: s.slot, x: s.x as f32, y: s.y as f32, vx: s.vx as f32, vy: s.vy as f32, angle: s.angle as f32, hp: s.hp as f32,
        energy: s.energy as f32, armor: s.armor.map(|v| v as f32), lit: s.lit.map(|v| v as f32),
        cool: s.gear().iter().map(|q| s.cool[q.id as usize] as f32).collect(), thrust: s.thrust, steer_dir: s.steer_dir,
        steer_time: s.steer_time as f32, approach: s.approach, locked: s.locked, assist: s.assist as f32, gain: s.gain as f32,
        wake: s.wake as f32, hold: s.hold as f32, rest: s.rest as f32, turret: s.turret as f32, jump: s.jump as f32, ram: s.ram as f32,
        guard: s.guard as f32, charge: s.charge as f32, cloak: s.cloak as f32, reveal: s.reveal as f32, shield: s.shield,
        barrier_on: s.barrier_on, spin: s.spin as f32, silent: s.silent as f32, burn: s.burn as f32, immune: s.immune as f32, armed: s.armed.min(3),
        lock_ticks: s.lock_ticks, boost_ticks: s.boost_ticks, boost: s.boost as f32, rock_bump: s.rock_bump as f32,
        bump: s.bump as f32, flash: s.flash as f32, exited: s.exited, kills: s.build.kills, keys,
    }
}

/// How damaged a ship looks, from 0 to 4.
pub fn damage_stage(s: &Pilot) -> u8 {
    [76.0, 51.0, 26.0, 11.0].iter().filter(|limit| s.hp / s.cfg().hp * 100.0 < **limit).count() as u8
}

/// Whether the outline of a cloaked ship shows at this moment. Complete cloaking has none.
pub fn flickers(s: &Pilot, time: f64) -> bool {
    s.build.levels[A1] < 4 && sin(time * 12.0) > -0.4
}

fn foe_ship(s: &Pilot, time: f64) -> Foe {
    let (hull, x, y, angle) = (s.hull(), s.x as f32, s.y as f32, s.angle as f32);
    if s.hp <= 0.0 {
        return Foe::Destroyed;
    }
    if s.exited {
        return Foe::Escaped;
    }
    if s.hidden() {
        return if flickers(s, time) { Foe::Flicker { hull, x, y, angle } } else { Foe::Cloaked };
    }
    let lit = (0..s.sectors()).filter(|&k| s.lit[k] > 0.0);
    Foe::Visible(Box::new(FoeShip {
        hull, name: s.build.name.clone(), x, y, vx: s.vx as f32, vy: s.vy as f32, angle, steer_dir: s.steer_dir,
        steer_time: s.steer_time as f32, thrust: s.thrust, engine: s.build.levels[S1],
        jets: if s.shown & A13.bit() != 0 { s.build.levels[A13] } else { 0 }, omni: s.omni, drive: s.drive, strafe: s.strafe,
        jammed: s.spin > 0.0, wake: s.wake as f32, jump: s.jump as f32, charge: s.charge as f32, ram: s.ram as f32,
        reach: if s.ram > 0.0 { s.item(W15).map_or(0.0, |q| q.r as f32) } else { 0.0 },
        damage: damage_stage(s), shield: s.shield > 0, guard: s.guard > 0.0, burn: s.burn > 0.0, flash: s.flash > 0.0,
        turret: (s.shown & W6.bit() != 0).then_some(s.turret as f32),
        lit: lit.map(|k| LitSector { sector: k as u8, glow: s.lit[k] as f32, weak: s.armor[k] < 2.0 }).collect(),
        used: s.shown,
    }))
}

/// An event as one side may see it, if it may. Judge this when it happens, not later.
pub fn seen_event(game: &Game, side: u8, e: &Event) -> Option<SeenEvent> {
    // These would tell what the enemy carries and how full its battery is.
    if matches!(e.cue, Cue::Reload | Cue::Denied) && e.team != side {
        return None;
    }
    let foe = game.ship(1 - side as usize);
    let ship = e.ship.map(|s| &game.pilots[s]);
    let foes = ship.is_some_and(|s| s.team == foe.team && s.slot == foe.slot);
    // The sound still plays, but a cloaked ship's own effects must not give its position away.
    let secret = foe.hidden() && (foes || matches!(e.cue, Cue::Shield | Cue::Barrier) && e.team == foe.team);
    Some(SeenEvent {
        cue: e.cue, item: e.item, charge: e.charge.map(|v| v as f32), side: ship.map_or(e.team, |s| s.team), own: ship.is_some(), jumping: ship.is_some_and(|s| s.jump > 1.0),
        place: (!secret).then_some((e.x as f32, e.y as f32)),
    })
}

impl Sight {
    /// `need` is separate because a choice may already be made while the other player is still choosing.
    pub fn of(game: &Game, side: u8, need: Vec<u8>, keys: Keys, events: Vec<SeenEvent>) -> Sight {
        let i = side as usize;
        let line = |l: &Line| SeenLine {
            side: l.owner, x: l.x as f32, y: l.y as f32, angle: l.a as f32, length: l.d as f32, left: l.left as f32, width: l.width as f32,
            paint: l.paint, spread: l.spread.map(|v| v as f32),
        };
        Sight {
            time: game.time, theme: game.theme, sky: game.sky, moon_spin: game.moon_spin as f32, after: game.after, need,
            me: own_ship(game.ship(i), keys),
            reserves: game
                .reserves(i)
                .map(|s| Reserve { slot: s.slot, hp: s.hp as f32, armor: s.armor.map(|v| v as f32), kills: s.build.kills })
                .collect(),
            foe: foe_ship(game.ship(1 - i), game.time),
            losses: game.losses.clone(),
            bodies: game
                .bodies
                .iter()
                .map(|b| SeenBody { kind: b.kind, heavy: b.heavy(), x: b.x as f32, y: b.y as f32, vx: b.vx as f32, vy: b.vy as f32, r: b.r as f32 })
                .collect(),
            shots: game
                .shots
                .iter()
                .map(|p| SeenShot {
                    id: p.id, side: p.owner, x: p.x as f32, y: p.y as f32, vx: p.vx as f32, vy: p.vy as f32, r: p.r as f32, age: p.age as f32,
                    life: p.life as f32, faded: p.faded, charge: p.charge.map(|v| v as f32),
                    chase: p.mine.is_some_and(|m| m.chase), tough: p.hp > 1.0, left: p.remaining as f32, guide: p.guide as f32,
                })
                .collect(),
            // A second pulse that has not started yet is the owner's secret.
            waves: game
                .waves
                .iter()
                .filter(|w| w.r > 0.0 || w.owner == side)
                .map(|w| SeenWave {
                    item: w.item, side: w.owner, x: w.x as f32, y: w.y as f32, r: w.r as f32, max: w.max as f32, speed: w.v as f32, visual: w.visual,
                })
                .collect(),
            lines: game.lines.iter().map(line).collect(),
            events,
        }
    }
}

/// Kinds of items in a bit mask, for the display of what an enemy has used.
pub fn items(bits: u32) -> impl Iterator<Item = crate::catalog::Item> {
    crate::catalog::ALL.into_iter().filter(move |i| bits & i.bit() != 0 && i.kind() != Kind::System)
}
