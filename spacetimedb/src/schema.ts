import { schema, table, t, type InferSchema, type ReducerCtx, type Infer, type ViewCtx } from 'spacetimedb/server';
import { Sight } from './sight';

// All tables are private. Players read only through the views in index.ts.

export const Phase = t.enum('Phase', ['lobby', 'factions', 'design', 'fight', 'results', 'over']);
export const Ending = t.enum('Ending', ['finished', 'left', 'disconnected']);

export const match = table({ name: 'match' }, {
  id: t.u64().primaryKey().autoInc(),
  code: t.string().unique(),
  phase: Phase,
  // The winning side of each skirmish, or 2 for a tie, which gives no point.
  history: t.array(t.u8()),
  // No longer used. A column can only be removed together with all matches.
  replaying: t.bool(),
  // Set once the phase is over. The winner stays empty if both players lost their connection.
  winner: t.option(t.u8()),
  ending: t.option(Ending),
});

export const seat = table({ name: 'seat' }, {
  player: t.identity().primaryKey(),
  matchId: t.u64().index('btree'),
  side: t.u8(),
  name: t.string(),
  faction: t.option(t.u8()),
  ready: t.bool(),
  // When a disconnected player forfeits.
  awayUntil: t.option(t.timestamp()),
});

export const fleet = table({ name: 'fleet' }, {
  player: t.identity().primaryKey(),
  // JSON fleets from src/fleet.mjs. Base is the fleet at the start of the design phase.
  base: t.string(),
  draft: t.string(),
  lead: t.u8(),
});

export const connection = table({ name: 'connection' }, {
  id: t.connectionId().primaryKey(),
  player: t.identity().index('btree'),
});

export const awayTimer = table({ name: 'away_timer' }, {
  scheduledId: t.u64().primaryKey().autoInc(),
  scheduledAt: t.scheduleAt(),
  player: t.identity().unique(),
});

export const fight = table({ name: 'fight' }, {
  matchId: t.u64().primaryKey(),
  // 120 Hz steps played so far. Step `clockStep` is due at `clockAt`.
  step: t.u32(),
  clockAt: t.timestamp(),
  clockStep: t.u32(),
  // Keys held on each side, and for how many steps newer ones have been missing.
  keys0: t.u16(),
  keys1: t.u16(),
  missed0: t.u32(),
  missed1: t.u32(),
  // Replacement ships chosen while the other player is still choosing.
  pick0: t.option(t.u8()),
  pick1: t.option(t.u8()),
});

// A full save of the fight, written once per second.
export const simState = table({ name: 'sim_state' }, {
  matchId: t.u64().primaryKey(),
  step: t.u32(),
  json: t.string(),
  keys0: t.u16(),
  keys1: t.u16(),
  missed0: t.u32(),
  missed1: t.u32(),
});

// Keys since the last full save, one mask per step starting at `from`.
export const pilotInput = table({ name: 'pilot_input' }, {
  id: t.u64().primaryKey().autoInc(),
  matchId: t.u64().index('btree'),
  side: t.u8(),
  from: t.u32(),
  keys: t.array(t.u16()),
});

export const sighting = table({ name: 'sighting' }, {
  player: t.identity().primaryKey(),
  matchId: t.u64().index('btree'),
  step: t.u32(),
  at: t.timestamp(),
  // The countdown ends then, at the start of a fight and after each replacement.
  startsAt: t.timestamp(),
  ...Sight,
});

// Destroyed ships of the current skirmish. Written together with a full save, so a restart cannot bring one back.
export const destroyed = table({ name: 'destroyed' }, {
  id: t.u64().primaryKey().autoInc(),
  matchId: t.u64().index('btree'),
  side: t.u8(),
  at: t.f32(),
});

export const fightTimer = table({ name: 'fight_timer' }, {
  scheduledId: t.u64().primaryKey().autoInc(),
  scheduledAt: t.scheduleAt(),
  matchId: t.u64().unique(),
});

// One row at most, with id 0. The levels are in debug.ts.
export const debugSetting = table({ name: 'debug_setting' }, {
  id: t.u8().primaryKey(),
  level: t.u8(),
});

export const ReportKind = t.enum('ReportKind', ['bug', 'suggestion']);

// What players write in the report box. No table here says who sent something. Only the owner can read them, with SQL.
export const report = table({ name: 'report' }, {
  id: t.u64().primaryKey().autoInc(),
  at: t.timestamp().index('btree'),
  kind: ReportKind,
  text: t.string(),
  client: t.string(),
  version: t.string(),
});

// Logs of single fights, from players who allow it. The timer deletes each row after 30 days.
export const debugLog = table({ name: 'debug_log' }, {
  scheduledId: t.u64().primaryKey().autoInc(),
  scheduledAt: t.scheduleAt(),
  at: t.timestamp().index('btree'),
  client: t.string(),
  version: t.string(),
  log: t.string(),
});

// How much each player has sent lately. The timer deletes the row an hour after the first of it.
export const sentCount = table({ name: 'sent_count' }, {
  scheduledId: t.u64().primaryKey().autoInc(),
  scheduledAt: t.scheduleAt(),
  player: t.identity().unique(),
  reports: t.u32(),
  logs: t.u32(),
});

const spacetimedb = schema({ match, seat, fleet, connection, awayTimer, fight, simState, pilotInput, sighting, destroyed, fightTimer, debugSetting, report, debugLog, sentCount });
export default spacetimedb;

type S = InferSchema<typeof spacetimedb>;
export type Ctx = ReducerCtx<S>;
export type ReadCtx = Ctx | ViewCtx<S>;
export type Seat = Infer<typeof seat.rowType>;

export const seatsOf = (ctx: ReadCtx, matchId: bigint): Seat[] =>
  [...ctx.db.seat.matchId.filter(matchId)].sort((a, b) => a.side - b.side);
