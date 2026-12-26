import { schema, table, t, type InferSchema, type ReducerCtx, type ViewCtx } from 'spacetimedb/server';

// All tables are private. Players read only through the views in index.ts.

export const Phase = t.enum('Phase', ['lobby', 'factions', 'design', 'fight', 'results', 'over']);
export const Ending = t.enum('Ending', ['finished', 'left', 'disconnected']);

export const match = table({ name: 'match' }, {
  id: t.u64().primaryKey().autoInc(),
  code: t.string().unique(),
  phase: Phase,
  // The winning side of each scored skirmish.
  history: t.array(t.u8()),
  // After mutual destruction both fleets repair and only the lead ship may change.
  replaying: t.bool(),
  // Set once the phase is over.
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

const spacetimedb = schema({ match, seat, fleet, connection, awayTimer });
export default spacetimedb;

type S = InferSchema<typeof spacetimedb>;
export type Ctx = ReducerCtx<S>;
export type ReadCtx = Ctx | ViewCtx<S>;
