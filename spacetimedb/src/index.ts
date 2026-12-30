import { t, SenderError } from 'spacetimedb/server';
import { factions } from '../../src/catalog.mjs';
import { version as rules } from '../../src/version.mjs';
import { report } from './debug';
import { pickReplacement, queueKeys, tickFight } from './combat';
import spacetimedb, { awayTimer, debugLog, fightTimer, fleet, match, ReportKind, seatsOf, sentCount, snapshot, type Ctx } from './schema';
import { continueMatch, current, enter, finishSkirmish, isConnected, markAway, markBack, markReady, newCode, removePlayer, startDesign, startFight } from './flow';
import { saveLog, saveReport } from './feedback';
import { design, FleetEdit } from './shipyard';

export default spacetimedb;

// Only registered SpacetimeDB values may be exported from this file.

function sit(ctx: Ctx, matchId: bigint, side: number, name: string) {
  const clean = name.trim().toUpperCase();
  if (!/^[A-Z0-9 -]{0,14}$/.test(clean)) throw new SenderError('PILOT NAME NOT ALLOWED');
  ctx.db.seat.insert({ player: ctx.sender, matchId, side, name: clean || 'PILOT ' + (side + 1), faction: undefined, ready: false, awayUntil: undefined });
}

function checkEntry(ctx: Ctx, version: number) {
  if (version !== rules) throw new SenderError('RELOAD THE PAGE OR GET THE LATEST VERSION OF THE GAME');
  if (ctx.db.seat.player.find(ctx.sender)) throw new SenderError('YOU ARE ALREADY IN A MATCH');
}

export const createRoom = spacetimedb.reducer({ version: t.u32(), name: t.string() }, (ctx, { version, name }) => {
  checkEntry(ctx, version);
  const m = ctx.db.match.insert({ id: 0n, code: newCode(ctx), phase: { tag: 'lobby' }, history: [], replaying: false, winner: undefined, ending: undefined });
  sit(ctx, m.id, 0, name);
});

export const joinRoom = spacetimedb.reducer({ version: t.u32(), name: t.string(), code: t.string() }, (ctx, { version, name, code }) => {
  checkEntry(ctx, version);
  const m = ctx.db.match.code.find(code.trim().toUpperCase());
  if (!m) throw new SenderError('NO ROOM HAS THIS CODE');
  if (m.phase.tag !== 'lobby') throw new SenderError('THIS ROOM IS FULL');
  sit(ctx, m.id, 1, name);
  enter(ctx, m, 'factions');
});

export const leaveMatch = spacetimedb.reducer(ctx => removePlayer(ctx, current(ctx).mine, 'left'));

export const pickFaction = spacetimedb.reducer({ faction: t.u8() }, (ctx, { faction }) => {
  const { mine, m } = current(ctx, 'factions');
  if (!factions[faction]) throw new SenderError('NO SUCH FACTION');
  if (markReady(ctx, { ...mine, faction })) startDesign(ctx, m);
});

export const submitFleet = spacetimedb.reducer({ edits: t.array(FleetEdit), lead: t.u8() }, (ctx, { edits, lead }) => {
  const { mine, m } = current(ctx, 'design');
  if (m.replaying && edits.length) throw new SenderError('NO PURCHASES IN A REPLAY');
  const row = ctx.db.fleet.player.find(ctx.sender)!;
  ctx.db.fleet.player.update({ ...row, draft: JSON.stringify(design(row.base, edits, lead)), lead });
  if (markReady(ctx, mine)) startFight(ctx, m);
});

export const unready = spacetimedb.reducer(ctx => {
  const { mine } = current(ctx, 'design');
  ctx.db.seat.player.update({ ...mine, ready: false });
});

export const sendInput = spacetimedb.reducer({ from: t.u32(), keys: t.array(t.u16()) }, (ctx, { from, keys }) => {
  queueKeys(ctx, current(ctx).mine, from, keys);
});

export const chooseReplacement = spacetimedb.reducer({ slot: t.u8() }, (ctx, { slot }) => {
  pickReplacement(ctx, current(ctx, 'fight').mine, slot);
});

export const fightTick = spacetimedb.reducer({ onSchedule: fightTimer }, { timer: fightTimer.rowType }, (ctx, { timer }) => {
  if (!ctx.sender.isEqual(ctx.databaseIdentity)) throw new SenderError('NOT ALLOWED');
  let winner;
  try {
    winner = tickFight(ctx, timer.matchId);
  } catch (e) {
    // The error still has to undo this tick, but the log should say which fight it stopped.
    const f = ctx.db.fight.matchId.find(timer.matchId);
    report(ctx, timer.matchId, 'FIGHT ERROR', `step ${f?.step}, keys ${f?.keys0} and ${f?.keys1}: ${e}`);
    throw e;
  }
  if (winner !== undefined) finishSkirmish(ctx, timer.matchId, winner);
});

export const nextSkirmish = spacetimedb.reducer(ctx => {
  const { mine, m } = current(ctx, 'results');
  if (markReady(ctx, mine)) continueMatch(ctx, m);
});

export const onConnect = spacetimedb.clientConnected(ctx => {
  ctx.db.connection.insert({ id: ctx.connectionId!, player: ctx.sender });
  markBack(ctx, ctx.sender);
});

export const onDisconnect = spacetimedb.clientDisconnected(ctx => {
  ctx.db.connection.id.delete(ctx.connectionId!);
  // The same player may have a second window open.
  if (!isConnected(ctx, ctx.sender)) markAway(ctx, ctx.sender);
});

export const awayTooLong = spacetimedb.reducer({ onSchedule: awayTimer }, { timer: awayTimer.rowType }, (ctx, { timer }) => {
  if (!ctx.sender.isEqual(ctx.databaseIdentity)) throw new SenderError('NOT ALLOWED');
  const s = ctx.db.seat.player.find(timer.player);
  if (s?.awayUntil) removePlayer(ctx, s, 'disconnected');
});

export const sendReport = spacetimedb.reducer({ kind: ReportKind, text: t.string(), client: t.string(), version: t.string() },
  (ctx, { kind, text, client, version }) => saveReport(ctx, kind, text, client, version));

export const sendDebugLog = spacetimedb.reducer({ client: t.string(), version: t.string(), log: t.string() },
  (ctx, { client, version, log }) => saveLog(ctx, log, client, version));

// The server deletes a row by itself once its timer has fired, so there is nothing left to do for these two.
const onlyServer = (ctx: Ctx) => {
  if (!ctx.sender.isEqual(ctx.databaseIdentity)) throw new SenderError('NOT ALLOWED');
};
export const forgetLog = spacetimedb.reducer({ onSchedule: debugLog }, { timer: debugLog.rowType }, onlyServer);
export const forgetCount = spacetimedb.reducer({ onSchedule: sentCount }, { timer: sentCount.rowType }, onlyServer);

const RulesInfo = t.row('RulesInfo', { version: t.u32() });

// The web page is published only if its rules are the ones that run here.
export const serverInfo = spacetimedb.anonymousView({ name: 'server_info', public: true }, t.array(RulesInfo), () => [{ version: rules }]);

export const myMatch = spacetimedb.view({ name: 'my_match', public: true }, t.option(match.rowType), ctx => {
  const mine = ctx.db.seat.player.find(ctx.sender);
  return (mine && ctx.db.match.id.find(mine.matchId)) ?? undefined;
});

const SeatInfo = t.row('SeatInfo', {
  side: t.u8().primaryKey(),
  me: t.bool(),
  name: t.string(),
  faction: t.option(t.u8()),
  ready: t.bool(),
  awayUntil: t.option(t.timestamp()),
});

export const mySeats = spacetimedb.view({ name: 'my_seats', public: true }, t.array(SeatInfo), ctx => {
  const mine = ctx.db.seat.player.find(ctx.sender);
  if (!mine) return [];
  const picking = ctx.db.match.id.find(mine.matchId)?.phase.tag === 'factions';
  return seatsOf(ctx, mine.matchId).map(({ player, side, name, faction, ready, awayUntil }) => {
    const me = player.isEqual(ctx.sender);
    // Picks stay secret until both are in.
    return { side, me, name, faction: picking && !me ? undefined : faction, ready, awayUntil };
  });
});

export const myFleet = spacetimedb.view({ name: 'my_fleet', public: true }, t.option(fleet.rowType),
  ctx => ctx.db.fleet.player.find(ctx.sender) ?? undefined);

export const mySnapshot = spacetimedb.view({ name: 'my_snapshot', public: true }, t.option(snapshot.rowType),
  ctx => ctx.db.snapshot.player.find(ctx.sender) ?? undefined);

const LossInfo = t.row('LossInfo', { id: t.u64().primaryKey(), side: t.u8(), at: t.f32() });

// Only for copies of the game from before it used a single connection. They read this over a second one with confirmed reads.
export const myLosses = spacetimedb.view({ name: 'my_losses', public: true }, t.array(LossInfo), ctx => {
  const mine = ctx.db.seat.player.find(ctx.sender);
  return mine ? [...ctx.db.destroyed.matchId.filter(mine.matchId)].map(({ id, side, at }) => ({ id, side, at })) : [];
});
