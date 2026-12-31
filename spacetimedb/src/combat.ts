import { SenderError, type Infer } from 'spacetimedb/server';
import { ScheduleAt, Timestamp } from 'spacetimedb';
import { duel, hidden, restore } from '../../src/combat.mjs';
import { keyCount, maxLead } from '../../src/protocol.mjs';
import { ensure, EVENTS, KEYS, note, report } from './debug';
import { fight, seatsOf, type Ctx, type Seat } from './schema';
import type { Fleet } from './shipyard';
import { snapshotFor, type SeenEvent } from './sight';

type Fight = Infer<typeof fight.rowType>;
export type Outcome = -1 | 0 | 1;

// The shared simulation is plain JavaScript, so the parts used here are declared.
export type Pilot = {
  id: number; team: number; slot: number; cfg: { hp: number; bat: number }; build: { name: string; kills: number; levels: Record<string, number>; w: string[] };
  gear: { id: string; r: number }[]; cool: Record<string, number>; armor: number[]; lit: number[]; shown?: Set<string>;
  thrust: boolean; omni: boolean; approach: boolean; locked: boolean; exited?: boolean; barrierOn?: boolean;
} & Record<'x' | 'y' | 'vx' | 'vy' | 'angle' | 'hp' | 'energy' | 'steerDir' | 'steerTime' | 'assist' | 'gain' | 'wake' | 'hold' | 'rest'
  | 'turret' | 'jump' | 'ram' | 'guard' | 'charge' | 'cloak' | 'reveal' | 'shield' | 'spin' | 'silent' | 'burn' | 'rockBump' | 'bump' | 'flash'
  | 'immune' | 'armed' | 'lockTicks' | 'boostTicks' | 'boost' | 'strafe' | 'drive', number>;
export type Shot = { id: string; owner: number; x: number; y: number; vx: number; vy: number; r: number; age: number; life: number; remaining: number; guide: number; hp: number; faded?: boolean; full?: boolean; chargeFraction?: number; chase?: boolean };
export type Body = { type: number; x: number; y: number; vx: number; vy: number; r: number; spin?: number };
export type Wave = { id?: string; x: number; y: number; r: number; max: number; v: number; owner: number; visual?: boolean };
export type Line = { owner: number; x: number; y: number; a: number; d: number; left: number; width?: number; color?: string; spread?: number };
export type Game = {
  time: number; theme: number; sky: number; after: number | null; done: boolean; winner: Outcome; need: number[];
  losses: { team: number; id: number; at: number }[];
  teams: (Pilot | null)[][]; ships: Pilot[]; bodies: Body[]; shots: Shot[]; waves: Wave[]; lines: Line[];
  events: { kind: string; x: number; y: number; t: number; ship: Pilot | null; item?: string | null; chargeFraction?: number }[];
  step(inputs: boolean[][]): void;
  replace(side: number, slot: number): boolean;
  reserves(side: number): Pilot[];
  save(): string;
};

const STEPS_PER_SECOND = 120n, SECOND = 1_000_000n;
const TICK_MICROS = 33_333n;
// The same pause as LAUNCH in the local game.
const COUNTDOWN_MICROS = 2_500_000n;
const CHECKPOINT_STEPS = 120;
// A fight that falls further behind than this slows down instead of racing to catch up.
const MAX_STEPS_PER_TICK = 60;
// Late keys: hold the last ones for 250 ms, then release them.
const HOLD_STEPS = 30;
const MAX_BATCH = 60, MAX_LEAD = maxLead + 60, MAX_QUEUED = 240;
export const KEY_COUNT = keyCount;

/**
 * Fights in progress, kept in module memory because saving on every tick is too slow. This is only a
 * cache: SpacetimeDB may drop module memory or roll a call back. A game is used only if it stands exactly
 * where the committed fight row does, and is otherwise rebuilt from the last checkpoint and the keys since.
 */
const live = new Map<bigint, { at: string; game: Game }>();
const position = (f: Fight) => f.step + '/' + f.clockAt.microsSinceUnixEpoch;
const keep = (f: Fight, game: Game) => live.set(f.matchId, { at: position(f), game });
/** For tests: what a restarted module remembers. */
export const forgetFights = () => live.clear();

type Held = { keys: number; missed: number };
type Queue = Map<number, number>[];

/** Rules every fight must keep, whatever the players do. */
function inspect(ctx: Ctx, f: Fight, game: Game) {
  const where = () => `step ${f.step}`;
  game.ships.forEach((s, side) => {
    const values = [s.x, s.y, s.vx, s.vy, s.angle, s.hp, s.energy];
    ensure(ctx, f.matchId, values.every(Number.isFinite), 'ship values are numbers', () => `${where()} side ${side} ${values}`);
    ensure(ctx, f.matchId, s.hp <= s.cfg.hp + 0.01, 'HP stays below its limit', () => `${where()} side ${side} ${s.hp} of ${s.cfg.hp}`);
    ensure(ctx, f.matchId, s.energy >= -0.01 && s.energy <= s.cfg.bat + 0.01, 'battery stays within its limits', () => `${where()} side ${side} ${s.energy} of ${s.cfg.bat}`);
  });
  ensure(ctx, f.matchId, game.shots.every(p => Number.isFinite(p.x + p.y + p.vx + p.vy)), 'shot values are numbers', where);
  ensure(ctx, f.matchId, game.shots.length < 1000, 'shots stay countable', () => `${where()} ${game.shots.length} shots`);
}

function queuedKeys(ctx: Ctx, matchId: bigint) {
  const rows = [...ctx.db.pilotInput.matchId.filter(matchId)].sort((a, b) => (a.id < b.id ? -1 : 1));
  const queue: Queue = [new Map(), new Map()];
  for (const row of rows) row.keys.forEach((keys, i) => queue[row.side]!.set(row.from + i, keys));
  return { rows, queue };
}

const pressed = (keys: number) => Array.from({ length: KEY_COUNT }, (_, k) => !!((keys >> k) & 1));

function advance(game: Game, step: number, queue: Queue, held: Held[]) {
  held.forEach((h, side) => {
    const keys = queue[side]!.get(step);
    if (keys !== undefined) { h.keys = keys; h.missed = 0; }
    else if (++h.missed > HOLD_STEPS) h.keys = 0;
  });
  game.step(held.map(h => pressed(h.keys)));
}

const heldIn = (row: { keys0: number; keys1: number; missed0: number; missed1: number }): Held[] =>
  [{ keys: row.keys0, missed: row.missed0 }, { keys: row.keys1, missed: row.missed1 }];
const heldOut = ([a, b]: Held[]) => ({ keys0: a!.keys, missed0: a!.missed, keys1: b!.keys, missed1: b!.missed });

const fleetsOf = (ctx: Ctx, matchId: bigint) =>
  seatsOf(ctx, matchId).map(s => JSON.parse(ctx.db.fleet.player.find(s.player)!.base) as Fleet);

/** Takes the game out of the cache, so that a call which fails halfway cannot leave a changed one behind. */
function take(ctx: Ctx, f: Fight, queue: () => Queue): Game {
  const cached = live.get(f.matchId);
  live.delete(f.matchId);
  if (cached?.at === position(f)) return cached.game;
  const saved = ctx.db.simState.matchId.find(f.matchId)!;
  const game = restore(fleetsOf(ctx, f.matchId), saved.json) as unknown as Game;
  const held = heldIn(saved), keys = saved.step < f.step ? queue() : [];
  for (let step = saved.step; step < f.step; step++) advance(game, step, keys, held);
  game.events.length = 0;
  return game;
}

/** Saves and snapshots are large. The caller knows whether they exist, so that nothing has to read them to find out. */
type Write = 'insert' | 'update';

function checkpoint(ctx: Ctx, f: Fight, game: Game, write: Write = 'update') {
  const row = { matchId: f.matchId, step: f.step, json: game.save(), keys0: f.keys0, keys1: f.keys1, missed0: f.missed0, missed1: f.missed1 };
  if (write === 'insert') ctx.db.simState.insert(row);
  else ctx.db.simState.matchId.update(row);
}

function show(ctx: Ctx, f: Fight, game: Game, events: SeenEvent[][] = [[], []], write: Write = 'update') {
  const picks = [f.pick0, f.pick1];
  const need = game.need.filter(side => picks[side] === undefined);
  for (const s of seatsOf(ctx, f.matchId)) {
    const row = {
      player: s.player, matchId: f.matchId, step: f.step, at: ctx.timestamp, startsAt: f.clockAt,
      ...snapshotFor(game, s.side, need, s.side ? f.keys1 : f.keys0, events[s.side]!),
    };
    if (write === 'insert') ctx.db.sighting.insert(row);
    else ctx.db.sighting.player.update(row);
  }
}

/** Starts the clock after the countdown. Keys from before it no longer count. */
function run(ctx: Ctx, f: Fight, game: Game, write: Write) {
  ctx.db.pilotInput.matchId.delete(f.matchId);
  const next: Fight = {
    ...f, clockAt: new Timestamp(ctx.timestamp.microsSinceUnixEpoch + COUNTDOWN_MICROS), clockStep: f.step,
    keys0: 0, keys1: 0, missed0: 0, missed1: 0, pick0: undefined, pick1: undefined,
  };
  ctx.db.fight.matchId.update(next);
  ctx.db.fightTimer.insert({ scheduledId: 0n, scheduledAt: ScheduleAt.interval(TICK_MICROS), matchId: f.matchId });
  checkpoint(ctx, next, game, write);
  show(ctx, next, game, undefined, write);
  keep(next, game);
}

export function beginFight(ctx: Ctx, matchId: bigint) {
  const lead = seatsOf(ctx, matchId).map(s => ctx.db.fleet.player.find(s.player)!.lead);
  const seed = ctx.random.integerInRange(0, 0xffffffff);
  const game = duel(fleetsOf(ctx, matchId), lead, seed, {}) as unknown as Game;
  const f = ctx.db.fight.insert({
    matchId, step: 0, clockAt: ctx.timestamp, clockStep: 0,
    keys0: 0, keys1: 0, missed0: 0, missed1: 0, pick0: undefined, pick1: undefined,
  });
  run(ctx, f, game, 'insert');
}

export function endFight(ctx: Ctx, matchId: bigint) {
  live.delete(matchId);
  ctx.db.fight.matchId.delete(matchId);
  ctx.db.simState.matchId.delete(matchId);
  ctx.db.fightTimer.matchId.delete(matchId);
  ctx.db.pilotInput.matchId.delete(matchId);
  ctx.db.sighting.matchId.delete(matchId);
  ctx.db.destroyed.matchId.delete(matchId);
}

/** Runs the steps that are due. Returns the winner once the skirmish is decided. */
export function tickFight(ctx: Ctx, matchId: bigint): Outcome | undefined {
  const f = ctx.db.fight.matchId.find(matchId);
  if (!f) {
    ctx.db.fightTimer.matchId.delete(matchId);
    return;
  }
  // SpacetimeDB skips missed ticks, so the clock decides how many steps to run.
  const elapsed = ctx.timestamp.microsSinceUnixEpoch - f.clockAt.microsSinceUnixEpoch;
  if (elapsed < 0n) return;
  let due = f.clockStep + Number((elapsed * STEPS_PER_SECOND) / SECOND) - f.step, { clockAt, clockStep, step } = f;
  if (due <= 0) return;
  if (due > MAX_STEPS_PER_TICK) {
    // Without this, a fight that froze for a moment leaves no trace.
    console.warn(`FIGHT STALLED match ${matchId}: ${Math.round((due * 1000) / Number(STEPS_PER_SECOND))} ms behind at step ${f.step}`);
    due = MAX_STEPS_PER_TICK;
    clockAt = ctx.timestamp;
    clockStep = step + due;
  }

  const { rows, queue } = queuedKeys(ctx, matchId);
  const game = take(ctx, f, () => queue), held = heldIn(f), events: SeenEvent[][] = [[], []];
  for (let n = 0; n < due && !game.done && !game.need.length; n++) {
    advance(game, step++, queue, held);
    // Judge what each player may see at the moment it happens, not at the end of the tick.
    for (const e of game.events) for (const side of [0, 1]) events[side]!.push(seenEvent(game, side, e));
    game.events.length = 0;
  }
  if (game.done) {
    recordKills(ctx, matchId, game);
    return game.winner;
  }

  const next: Fight = { ...f, step, clockAt, clockStep, ...heldOut(held) };
  ctx.db.fight.matchId.update(next);
  inspect(ctx, next, game);
  held.forEach(({ keys, missed }, side) => {
    const before = side ? f.keys1 : f.keys0, late = side ? f.missed1 : f.missed0;
    // Keys that arrive a little late are normal. After this many steps the ship lets go of them.
    if (late <= HOLD_STEPS && missed > HOLD_STEPS) report(ctx, matchId, `KEYS MISSING side ${side}`, `none for ${missed} steps at step ${step}`);
    if (keys !== before) note(ctx, KEYS, () => `KEYS match ${matchId} side ${side} step ${step}: ${before} to ${keys}`);
  });
  const waiting = game.need.length > 0;
  if (waiting) ctx.db.fightTimer.matchId.delete(matchId);
  const losses = game.losses.slice([...ctx.db.destroyed.matchId.filter(matchId)].length);
  for (const l of losses) note(ctx, EVENTS, () => `SHIP DESTROYED match ${matchId} side ${l.team} step ${step}`);
  for (const l of losses) ctx.db.destroyed.insert({ id: 0n, matchId, side: l.team, at: l.at });
  if (waiting || losses.length || Math.floor(step / CHECKPOINT_STEPS) > Math.floor(f.step / CHECKPOINT_STEPS)) {
    checkpoint(ctx, next, game);
    for (const row of rows) if (row.from + row.keys.length <= step) ctx.db.pilotInput.id.delete(row.id);
  }
  show(ctx, next, game, events);
  keep(next, game);
  return;
}

function seenEvent(game: Game, side: number, e: Game['events'][number]): SeenEvent {
  const foe = game.ships[1 - side]!;
  // The sound still plays, but a cloaked ship's own effects must not give its position away.
  const secret = hidden(foe) && (e.ship === foe || (['shield', 'barrier'].includes(e.kind) && e.t === foe.team));
  return { kind: e.kind, item: e.item ?? '', charge: e.chargeFraction, side: e.ship?.team ?? e.t, own: !!e.ship, jumping: (e.ship?.jump ?? 0) > 1, place: secret ? undefined : { x: e.x, y: e.y } };
}

function recordKills(ctx: Ctx, matchId: bigint, game: Game) {
  for (const s of seatsOf(ctx, matchId)) {
    const row = ctx.db.fleet.player.find(s.player)!, f = JSON.parse(row.base) as Fleet;
    f.ships.forEach((ship, slot) => { if (ship) ship.kills = game.teams[s.side]![slot]!.build.kills; });
    const json = JSON.stringify(f);
    ctx.db.fleet.player.update({ ...row, base: json, draft: json });
  }
}

/** Stores one key mask per step, starting at `from`. If all of them are late, the last one counts from the next step. */
export function queueKeys(ctx: Ctx, mine: Seat, from: number, keys: number[]) {
  const f = ctx.db.fight.matchId.find(mine.matchId);
  // Keys still on their way when a fight ends are normal.
  if (!f) return;
  if (!keys.length || keys.length > MAX_BATCH || from > f.step + MAX_LEAD) throw new SenderError('KEYS OUT OF RANGE');
  if (keys.some(k => k >> KEY_COUNT)) throw new SenderError('NO SUCH KEY');
  // Nothing moves while a replacement is being chosen.
  if (!ctx.db.fightTimer.matchId.find(mine.matchId)) return;
  const late = Math.max(0, f.step - from), missed = late >= keys.length;
  // Steps already played cannot change, but the last key of a late batch still tells what the player holds now, so it
  // counts for the next step. It is queued like any other, so that a rebuilt fight plays it at the same step. Keys from
  // before a countdown no longer count.
  if (missed && ctx.timestamp.microsSinceUnixEpoch < f.clockAt.microsSinceUnixEpoch) return;
  let queued = 0;
  for (const row of ctx.db.pilotInput.matchId.filter(mine.matchId)) if (row.side === mine.side) queued++;
  if (queued >= MAX_QUEUED) throw new SenderError('TOO MANY KEYS WAITING');
  if (missed) note(ctx, KEYS, () => `KEYS LATE match ${mine.matchId} side ${mine.side}: for step ${from + keys.length - 1}, used from step ${f.step}`);
  ctx.db.pilotInput.insert({ id: 0n, matchId: mine.matchId, side: mine.side, from: from + late, keys: missed ? keys.slice(-1) : keys.slice(late) });
}

/** The fight goes on once every player who needs a ship has chosen one. */
export function pickReplacement(ctx: Ctx, mine: Seat, slot: number) {
  const f = ctx.db.fight.matchId.find(mine.matchId)!;
  const game = take(ctx, f, () => queuedKeys(ctx, f.matchId).queue);
  // Checked before anything changes, so the game can go straight back.
  keep(f, game);
  if (!game.need.includes(mine.side)) throw new SenderError('YOU DO NOT NEED A REPLACEMENT');
  if (!game.reserves(mine.side).some(s => s.slot === slot)) throw new SenderError('THIS SHIP CANNOT FLY');
  const next: Fight = mine.side ? { ...f, pick1: slot } : { ...f, pick0: slot };
  const picks = [next.pick0, next.pick1];
  if (game.need.some(side => picks[side] === undefined)) {
    ctx.db.fight.matchId.update(next);
    show(ctx, next, game);
    return;
  }
  live.delete(f.matchId);
  for (const side of [...game.need]) if (!game.replace(side, picks[side]!)) throw new SenderError('THIS SHIP CANNOT FLY');
  run(ctx, next, game, 'update');
}
