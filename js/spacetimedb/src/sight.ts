import { t, type Infer } from 'spacetimedb/server';
import { hidden } from '../../src/combat.mjs';
import type { Game, Pilot } from './combat';

// What one player may know about a fight. The enemy's exact HP, battery, reserves and unused equipment are never sent.

const Place = t.object('Place', { x: t.f32(), y: t.f32() });

/** Everything needed to draw the player's own ship and predict its flight. */
const OwnShip = t.object('OwnShip', {
  slot: t.u8(), x: t.f32(), y: t.f32(), vx: t.f32(), vy: t.f32(), angle: t.f32(),
  hp: t.f32(), energy: t.f32(), armor: t.array(t.f32()), lit: t.array(t.f32()),
  // Seconds until each item is ready, in the order of the ship's gear.
  cool: t.array(t.f32()),
  thrust: t.bool(), steerDir: t.i8(), steerTime: t.f32(),
  approach: t.bool(), locked: t.bool(), assist: t.f32(), gain: t.f32(), wake: t.f32(),
  hold: t.f32(), rest: t.f32(), turret: t.f32(), jump: t.f32(), ram: t.f32(), guard: t.f32(), charge: t.f32(),
  cloak: t.f32(), reveal: t.f32(), shield: t.u8(), barrierOn: t.bool(), spin: t.f32(), silent: t.f32(), burn: t.f32(),
  // Jammed by a disruptor, taps on self-destruct, and the supercharge: steps without power, then steps of faster recharge.
  immune: t.f32(), armed: t.u8(), lockTicks: t.u16(), boostTicks: t.u16(), boost: t.u8(),
  rockBump: t.f32(), bump: t.f32(), flash: t.f32(), exited: t.bool(), kills: t.u32(),
  // The keys the server used for its latest step.
  keys: t.u16(),
});

const FoeShip = t.object('FoeShip', {
  hull: t.u8(), name: t.string(), x: t.f32(), y: t.f32(), vx: t.f32(), vy: t.f32(), angle: t.f32(),
  thrust: t.bool(), engine: t.u8(),
  // The level of the omni thrusters once used, and where they push: forward and right are 1.
  jets: t.u8(), omni: t.bool(), drive: t.i8(), strafe: t.i8(), jammed: t.bool(),
  wake: t.f32(), jump: t.f32(), charge: t.f32(), ram: t.f32(), reach: t.f32(),
  // 0 is undamaged. 1 to 4 are the stages of visible damage and smoke, below 76, 51, 26 and 11 percent HP.
  damage: t.u8(),
  shield: t.bool(), guard: t.bool(), burn: t.bool(), flash: t.bool(), turret: t.option(t.f32()),
  // Shield sectors that were just hit. A weak one is about to fail.
  lit: t.array(t.object('LitSector', { sector: t.u8(), glow: t.f32(), weak: t.bool() })),
  // Equipment used so far in this skirmish.
  used: t.array(t.string()),
});

const Foe = t.enum('Foe', {
  visible: FoeShip,
  // Cloaking I to III shows a faint outline now and then.
  flicker: t.object('FoeOutline', { hull: t.u8(), x: t.f32(), y: t.f32(), angle: t.f32() }),
  cloaked: t.unit(),
  destroyed: t.unit(),
  escaped: t.unit(),
});

// Own is true if the ship on that side caused it, not a shot or a rock.
const SightEvent = t.object('SightEvent', { kind: t.string(), item: t.string(), charge: t.option(t.f32()), side: t.u8(), own: t.bool(), jumping: t.bool(), place: t.option(Place) });
export type SeenEvent = Infer<typeof SightEvent>;

export const Sight = {
  time: t.f32(), theme: t.u8(), sky: t.u8(), moonSpin: t.f32(),
  // Steps left of the last three seconds after a ship is lost.
  after: t.option(t.u16()),
  // Sides that still have to choose a replacement ship.
  need: t.array(t.u8()),
  me: OwnShip,
  // The player's ships that can still replace the current one.
  reserves: t.array(t.object('Reserve', { slot: t.u8(), hp: t.f32(), armor: t.array(t.f32()), kills: t.u32() })),
  foe: Foe,
  losses: t.array(t.object('Loss', { side: t.u8(), hull: t.u8(), at: t.f32() })),
  bodies: t.array(t.object('Body', { type: t.u8(), x: t.f32(), y: t.f32(), vx: t.f32(), vy: t.f32(), r: t.f32() })),
  shots: t.array(t.object('Shot', {
    id: t.string(), side: t.u8(), x: t.f32(), y: t.f32(), vx: t.f32(), vy: t.f32(), r: t.f32(),
    age: t.f32(), life: t.f32(), faded: t.bool(), full: t.bool(),
    // How far a charge shot was charged, whether a mine is chasing, and whether it survives a hit.
    charge: t.f32(), chase: t.bool(), tough: t.bool(),
    // How far it can still fly and how fast it homes.
    left: t.f32(), guide: t.f32(),
  })),
  waves: t.array(t.object('Wave', { item: t.string(), side: t.u8(), x: t.f32(), y: t.f32(), r: t.f32(), max: t.f32(), speed: t.f32(), visual: t.bool() })),
  lines: t.array(t.object('Line', {
    side: t.u8(), x: t.f32(), y: t.f32(), angle: t.f32(), length: t.f32(), left: t.f32(),
    width: t.f32(), color: t.string(), spread: t.option(t.f32()),
  })),
  events: t.array(SightEvent),
  // Which way the enemy turns, and for how long, because a turn takes a moment to reach full speed. Both are 0 while it
  // is not visible.
  foeSteerDir: t.i8(), foeSteerTime: t.f32(),
  // New columns belong here at the end, with a default. The types above cannot change: that takes a table with a new name,
  // published while nobody plays.
};

function ownShip(s: Pilot, keys: number): Infer<typeof OwnShip> {
  const { slot, x, y, vx, vy, angle, hp, energy, armor, lit, thrust, steerDir, steerTime, approach, locked, assist, gain, wake } = s;
  const { hold, rest, turret, jump, ram, guard, charge, cloak, reveal, shield, spin, silent, burn, rockBump, bump, flash } = s;
  return {
    slot, x, y, vx, vy, angle, hp, energy, armor, lit, cool: s.gear.map(q => s.cool[q.id] ?? 0), thrust: !!thrust,
    steerDir, steerTime, approach, locked, assist, gain, wake, hold, rest, turret, jump, ram, guard, charge, cloak, reveal,
    shield, barrierOn: !!s.barrierOn, immune: s.immune, armed: Math.min(s.armed, 3), lockTicks: s.lockTicks, boostTicks: s.boostTicks, boost: s.boost, spin, silent, burn, rockBump, bump, flash, exited: !!s.exited, kills: s.build.kills, keys,
  };
}

// The same limits as the damage art in src/draw.mjs.
const damageStage = (s: Pilot) => [76, 51, 26, 11].filter(limit => (s.hp / s.cfg.hp) * 100 < limit).length;

function foeShip(s: Pilot, time: number): Infer<typeof Foe> {
  if (s.hp <= 0) return { tag: 'destroyed' };
  if (s.exited) return { tag: 'escaped' };
  const { x, y, vx, vy, angle, id: hull } = s;
  if (hidden(s)) {
    // The same rhythm as the outline in src/draw.mjs.
    const flicker = s.build.levels.a1! < 4 && Math.sin(time * 12) > -0.4;
    return flicker ? { tag: 'flicker', value: { hull, x, y, angle } } : { tag: 'cloaked' };
  }
  const used = [...(s.shown ?? [])];
  return {
    tag: 'visible',
    value: {
      hull, name: s.build.name, x, y, vx, vy, angle, thrust: !!s.thrust, engine: s.build.levels.s1 ?? 0,
      jets: used.includes('a13') ? s.build.levels.a13! : 0, omni: s.omni, drive: s.drive, strafe: s.strafe, jammed: s.spin > 0, wake: s.wake,
      jump: s.jump, charge: s.charge, ram: s.ram, reach: s.ram ? s.gear.find(q => q.id === 'w15')!.r : 0,
      damage: damageStage(s), shield: s.shield > 0, guard: s.guard > 0, burn: s.burn > 0, flash: s.flash > 0,
      turret: used.includes('w6') ? s.turret : undefined,
      lit: s.lit.flatMap((glow, sector) => (glow > 0 ? [{ sector, glow, weak: s.armor[sector]! < 2 }] : [])), used,
    },
  };
}

export function snapshotFor(game: Game, side: number, need: number[], keys: number, events: SeenEvent[]) {
  const rival = game.ships[1 - side]!, foe = foeShip(rival, game.time), steering = foe.tag === 'visible';
  return {
    time: game.time, theme: game.theme, sky: game.sky, moonSpin: game.bodies.find(b => b.type === 7)?.spin ?? 0,
    after: game.after ?? undefined, need,
    me: ownShip(game.ships[side]!, keys),
    reserves: game.reserves(side).map(s => ({ slot: s.slot, hp: s.hp, armor: s.armor, kills: s.build.kills })),
    foe,
    losses: game.losses.map(l => ({ side: l.team, hull: l.id, at: l.at })),
    bodies: game.bodies.map(({ type, x, y, vx, vy, r }) => ({ type, x, y, vx, vy, r })),
    shots: game.shots.map(p => ({
      id: p.id, side: p.owner, x: p.x, y: p.y, vx: p.vx, vy: p.vy, r: p.r, age: p.age, life: p.life, faded: !!p.faded, full: !!p.full,
      charge: p.chargeFraction ?? 0, chase: !!p.chase, tough: p.hp > 1,
      left: p.remaining, guide: p.guide,
    })),
    waves: game.waves.filter(w => w.r > 0 || w.owner === side).map(w => ({ item: w.id ?? '', side: w.owner, x: w.x, y: w.y, r: w.r, max: w.max, speed: w.v, visual: !!w.visual })),
    lines: game.lines.map(l => ({
      side: l.owner, x: l.x, y: l.y, angle: l.a, length: l.d, left: l.left, width: l.width ?? 0, color: l.color ?? '', spread: l.spread,
    })),
    events, foeSteerDir: steering ? rival.steerDir : 0, foeSteerTime: steering ? rival.steerTime : 0,
  };
}
