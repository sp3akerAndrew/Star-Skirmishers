import type { Ctx } from './schema';

// What the module writes to its log, which the owner reads with `spacetime logs`. Each level includes the ones before it.
export const PROBLEMS = 0, EVENTS = 1, KEYS = 2;

/** The owner changes the level while the module runs, with SQL on the private table debug_setting. No row means PROBLEMS. */
export const debugLevel = (ctx: Ctx) => ctx.db.debugSetting.id.find(0)?.level ?? PROBLEMS;

export function note(ctx: Ctx, level: number, text: () => string) {
  if (debugLevel(ctx) >= level) console.info(text());
}

const REPEAT_MICROS = 10_000_000n;
const reported = new Map<string, bigint>();
/** For tests. */
export const forgetReports = () => reported.clear();

/** Logs a problem, but the same one at most every ten seconds, because a fight has 30 ticks a second. */
export function report(ctx: Ctx, matchId: bigint, problem: string, details = '') {
  const now = ctx.timestamp.microsSinceUnixEpoch, key = matchId + problem, last = reported.get(key);
  if (last !== undefined && now >= last && now - last < REPEAT_MICROS) return;
  if (reported.size > 200) reported.clear();
  reported.set(key, now);
  console.error(`${problem} match ${matchId}${details && ': ' + details}`);
}

/**
 * Checks something that must always be true. It only logs. An error thrown inside a tick would undo the tick, and
 * the next one would fail in the same way, so the fight would stand still.
 */
export function ensure(ctx: Ctx, matchId: bigint, ok: boolean, rule: string, details: () => string) {
  if (!ok) report(ctx, matchId, 'CHECK FAILED ' + rule, details());
}
