import { SenderError, type Infer } from 'spacetimedb/server';
import { ScheduleAt, Timestamp, type Identity } from 'spacetimedb';
import { commit, income, result } from '../../src/fleet.mjs';
import { tie } from '../../src/protocol.mjs';
import { beginFight, endFight } from './combat';
import { EVENTS, note } from './debug';
import { match, seatsOf, type Ctx, type Seat } from './schema';
import { newFleet, type Fleet } from './shipyard';

export type Match = Infer<typeof match.rowType>;
type PhaseName = Match['phase']['tag'];

const ROUNDS = 5;
/** The results as the shared rules want them, with a tie as -1. The column is an array of bytes, which cannot hold a -1. */
const ledger = (history: Iterable<number>) => Array.from(history, side => (side === tie ? -1 : side));
const AWAY_MICROS = 30_000_000n;
// No 0, 1, I, L or O, which are easy to misread.
const CODE_LETTERS = '23456789ABCDEFGHJKMNPQRSTUVWXYZ';

/** The caller's seat and match, checked against the phases a reducer allows. */
export function current(ctx: Ctx, ...phases: PhaseName[]): { mine: Seat; m: Match } {
  const mine = ctx.db.seat.player.find(ctx.sender);
  const m = mine && ctx.db.match.id.find(mine.matchId);
  if (!mine || !m) throw new SenderError('YOU ARE NOT IN A MATCH');
  if (phases.length && !phases.includes(m.phase.tag)) throw new SenderError('NOT POSSIBLE AT THIS POINT IN THE MATCH');
  return { mine, m };
}

export function newCode(ctx: Ctx): string {
  for (;;) {
    let code = '';
    for (let i = 0; i < 5; i++) code += CODE_LETTERS[ctx.random.integerInRange(0, CODE_LETTERS.length - 1)];
    if (!ctx.db.match.code.find(code)) return code;
  }
}

/** Moves the match on and clears both ready marks. */
export function enter(ctx: Ctx, m: Match, phase: PhaseName, change: Partial<Match> = {}) {
  ctx.db.match.id.update({ ...m, ...change, phase: { tag: phase } });
  note(ctx, EVENTS, () => `PHASE match ${m.id} room ${m.code}: ${m.phase.tag} to ${phase}, results ${(change.history ?? m.history).join('') || 'none'}`);
  for (const s of seatsOf(ctx, m.id)) ctx.db.seat.player.update({ ...s, ready: false });
}

/** Marks the caller ready. Returns true once both players are. */
export function markReady(ctx: Ctx, mine: Seat): boolean {
  ctx.db.seat.player.update({ ...mine, ready: true });
  const seats = seatsOf(ctx, mine.matchId);
  return seats.length === 2 && seats.every(s => s.ready);
}

/** Opens the design phase and pays both players. */
export function startDesign(ctx: Ctx, m: Match) {
  for (const s of seatsOf(ctx, m.id)) {
    const row = ctx.db.fleet.player.find(s.player);
    const f = row ? (JSON.parse(row.base) as Fleet) : newFleet(s.faction!);
    f.cash += income(ledger(m.history), s.side);
    const json = JSON.stringify(f);
    const next = { player: s.player, base: json, draft: json, lead: row?.lead ?? 0 };
    if (row) ctx.db.fleet.player.update(next);
    else ctx.db.fleet.insert(next);
  }
  enter(ctx, m, 'design');
}

/** Both designs are in. Purchases become permanent and the fight begins. */
export function startFight(ctx: Ctx, m: Match) {
  for (const s of seatsOf(ctx, m.id)) {
    const row = ctx.db.fleet.player.find(s.player)!;
    const f = JSON.parse(row.draft) as Fleet;
    commit(f);
    const json = JSON.stringify(f);
    ctx.db.fleet.player.update({ ...row, base: json, draft: json });
  }
  enter(ctx, m, 'fight');
  beginFight(ctx, m.id);
}

/** Called by live combat when a skirmish is decided. A winner of -1 means a tie. */
export function finishSkirmish(ctx: Ctx, matchId: bigint, winner: -1 | 0 | 1) {
  const m = ctx.db.match.id.find(matchId);
  if (m?.phase.tag !== 'fight') return;
  endFight(ctx, matchId);
  enter(ctx, m, 'results', { history: [...m.history, winner < 0 ? tie : winner] });
}

/** Both players chose to go on from the results screen. */
export function continueMatch(ctx: Ctx, m: Match) {
  if (!result(ledger(m.history), ROUNDS).complete) return startDesign(ctx, m);
  // A rematch starts from the faction screen with new fleets.
  for (const s of seatsOf(ctx, m.id)) {
    ctx.db.fleet.player.delete(s.player);
    ctx.db.seat.player.update({ ...s, faction: undefined });
  }
  enter(ctx, m, 'factions', { history: [] });
}

/** Removes a player. If a match was under way, the player who stays is told how it ended. */
export function removePlayer(ctx: Ctx, mine: Seat, ending: 'left' | 'disconnected') {
  note(ctx, EVENTS, () => `PLAYER GONE match ${mine.matchId} side ${mine.side}: ${ending}`);
  ctx.db.seat.player.delete(mine.player);
  ctx.db.fleet.player.delete(mine.player);
  ctx.db.awayTimer.player.delete(mine.player);
  endFight(ctx, mine.matchId);
  const m = ctx.db.match.id.find(mine.matchId);
  if (!m) return;
  if (!seatsOf(ctx, m.id).length) {
    ctx.db.match.id.delete(m.id);
    return;
  }
  if (m.phase.tag === 'over') return;
  // A match that already has a winner keeps that result, also while the skirmishes after it are played.
  const decided = result(ledger(m.history), ROUNDS).winner;
  // If the other player is away as well, the connection problem may not be theirs, so nobody wins.
  const nobody = ending === 'disconnected' && seatsOf(ctx, m.id).every(s => s.awayUntil);
  enter(ctx, m, 'over', decided >= 0
    ? { winner: decided, ending: { tag: 'finished' } }
    : { winner: nobody ? undefined : 1 - mine.side, ending: { tag: ending } });
}

export const isConnected = (ctx: Ctx, player: Identity) => [...ctx.db.connection.player.filter(player)].length > 0;

export function markAway(ctx: Ctx, player: Identity) {
  const s = ctx.db.seat.player.find(player);
  if (!s || s.awayUntil) return;
  const awayUntil = new Timestamp(ctx.timestamp.microsSinceUnixEpoch + AWAY_MICROS);
  ctx.db.seat.player.update({ ...s, awayUntil });
  note(ctx, EVENTS, () => `PLAYER AWAY match ${s.matchId} side ${s.side}`);
  ctx.db.awayTimer.insert({ scheduledId: 0n, scheduledAt: ScheduleAt.time(awayUntil.microsSinceUnixEpoch), player });
}

export function markBack(ctx: Ctx, player: Identity) {
  ctx.db.awayTimer.player.delete(player);
  const s = ctx.db.seat.player.find(player);
  if (!s?.awayUntil) return;
  ctx.db.seat.player.update({ ...s, awayUntil: undefined });
  note(ctx, EVENTS, () => `PLAYER BACK match ${s.matchId} side ${s.side}`);
}
