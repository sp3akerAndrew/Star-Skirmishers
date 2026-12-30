import { Range, SenderError, type Infer } from 'spacetimedb/server';
import { ScheduleAt } from 'spacetimedb';
import type { Ctx, ReportKind } from './schema';

// Anyone can call the public server, so everything it stores has a limit.
export const LIMITS = {
  reportLength: 1000, logLength: 65536,
  // Per player and for everybody together, within an hour.
  reports: 5, allReports: 60, logs: 20, allLogs: 300,
  // Kept at most. The oldest go first.
  reportRows: 5000, logRows: 500,
};
const HOUR = 3_600_000_000n, MONTH = 30n * 24n * HOUR;

/** Counts one more report or log for the caller, or refuses it. */
function count(ctx: Ctx, what: 'reports' | 'logs', each: number, all: number) {
  let total = 0;
  for (const row of ctx.db.sentCount.iter()) total += row[what];
  const mine = ctx.db.sentCount.player.find(ctx.sender);
  if (total >= all || (mine?.[what] ?? 0) >= each) throw new SenderError('TOO MANY WERE SENT. TRY AGAIN IN AN HOUR.');
  if (mine) ctx.db.sentCount.scheduledId.update({ ...mine, [what]: mine[what] + 1 });
  else ctx.db.sentCount.insert({
    scheduledId: 0n, scheduledAt: ScheduleAt.time(ctx.timestamp.microsSinceUnixEpoch + HOUR), player: ctx.sender, reports: 0, logs: 0, [what]: 1,
  });
}

function checkSource(client: string, version: string) {
  if (!/^[a-z-]{1,16}$/.test(client) || !/^[\x20-\x7e]{1,40}$/.test(version)) throw new SenderError('THIS GAME VERSION IS NOT ALLOWED');
}

export function saveReport(ctx: Ctx, kind: Infer<typeof ReportKind>, text: string, client: string, version: string) {
  checkSource(client, version);
  if (text.length > LIMITS.reportLength) throw new SenderError('THE TEXT IS TOO LONG');
  // The owner reads this in a terminal, where control characters could do harm. Line breaks may stay.
  const clean = text.replace(/\r\n?/g, '\n').replace(/[^\P{C}\n]/gu, '').trim();
  if (!clean) throw new SenderError('WRITE SOMETHING FIRST');
  count(ctx, 'reports', LIMITS.reports, LIMITS.allReports);
  // The test harness cannot read a Range, so the tests don't cover this line and the same one below.
  if (ctx.db.report.count() >= LIMITS.reportRows) for (const old of ctx.db.report.at.filter(new Range())) {
    ctx.db.report.id.delete(old.id);
    break;
  }
  ctx.db.report.insert({ id: 0n, at: ctx.timestamp, kind, text: clean, client, version });
}

export function saveLog(ctx: Ctx, log: string, client: string, version: string) {
  checkSource(client, version);
  if (log.length > LIMITS.logLength || !/^[\x20-\x7e]+$/.test(log)) throw new SenderError('THIS LOG IS NOT ALLOWED');
  count(ctx, 'logs', LIMITS.logs, LIMITS.allLogs);
  if (ctx.db.debugLog.count() >= LIMITS.logRows) for (const old of ctx.db.debugLog.at.filter(new Range())) {
    ctx.db.debugLog.scheduledId.delete(old.scheduledId);
    break;
  }
  ctx.db.debugLog.insert({ scheduledId: 0n, scheduledAt: ScheduleAt.time(ctx.timestamp.microsSinceUnixEpoch + MONTH), at: ctx.timestamp, client, version, log });
}
