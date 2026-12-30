import { beforeEach, expect, it } from 'vitest';
import { ConnectionId, Timestamp } from 'spacetimedb';
import { createModuleTestHarness, TestAuth } from 'spacetimedb/server/test-utils';
import spacetimedb, * as server from '../src/index';
import { LIMITS } from '../src/feedback';

const player = (n: number) => TestAuth.fromJwtPayload(JSON.stringify({ iss: 'test', sub: 'p' + n }), new ConnectionId(BigInt(n + 1)));
let test: any;
const call = (n: number, reducer: any, args: object) => test.withReducerTx(player(n), (ctx: any) => reducer(ctx, args));
const from = { client: 'js', version: '1.11 abc' };
const report = (n: number, text = 'The laser stays on', more = {}) => call(n, server.sendReport, { kind: { tag: 'bug' }, text, ...from, ...more });
const log = (n: number, text = '{}') => call(n, server.sendDebugLog, { ...from, log: text });
const reports = () => [...test.db.report.iter()] as any[];
const logs = () => [...test.db.debugLog.iter()] as any[];
// The server deletes a row once its timer has fired. The harness has no scheduler.
const hourPasses = () => test.withReducerTx(TestAuth.internal(), (ctx: any) => {
  for (const row of [...ctx.db.sentCount.iter()]) ctx.db.sentCount.scheduledId.delete(row.scheduledId);
});

beforeEach(() => { test = createModuleTestHarness(spacetimedb, server); });

it('stores reports and logs without saying who sent them', () => {
  report(1, '  Line one\r\nline \u001b[31mtwo\u0007 \u202e\u00e9 \u{1f680} ');
  expect(reports()[0]).toMatchObject({ kind: { tag: 'bug' }, text: 'Line one\nline [31mtwo \u00e9 \u{1f680}', ...from });
  expect(Object.keys(reports()[0]).sort()).toEqual(['at', 'client', 'id', 'kind', 'text', 'version']);
  log(1);
  expect(Object.keys(logs()[0]).sort()).toEqual(['at', 'client', 'log', 'scheduledAt', 'scheduledId', 'version']);
});

it('refuses empty, long and malformed input', () => {
  expect(() => report(1, ' \n\u0000 ')).toThrow('WRITE SOMETHING');
  expect(() => report(1, 'x'.repeat(LIMITS.reportLength + 1))).toThrow('TOO LONG');
  expect(() => report(1, 'x', { client: 'x'.repeat(17) })).toThrow('NOT ALLOWED');
  expect(() => report(1, 'x', { version: 'x'.repeat(41) })).toThrow('NOT ALLOWED');
  expect(() => log(1, 'x'.repeat(LIMITS.logLength + 1))).toThrow('NOT ALLOWED');
  expect(() => log(1, '\u00e9')).toThrow('NOT ALLOWED');
  expect(reports().length + logs().length).toBe(0);
  report(1, 'x'.repeat(LIMITS.reportLength));
  log(1, 'x'.repeat(LIMITS.logLength));
  expect(reports().length + logs().length).toBe(2);
});

it('limits each player and everybody together, until the hour is over', () => {
  for (let i = 0; i < LIMITS.reports; i++) report(1);
  expect(() => report(1)).toThrow('TOO MANY');
  log(1);
  for (let i = LIMITS.reports; i < LIMITS.allReports; i++) report(1 + Math.floor(i / LIMITS.reports));
  expect(() => report(999)).toThrow('TOO MANY');
  for (let i = 1; i < LIMITS.allLogs; i++) log(100 + Math.floor(i / LIMITS.logs));
  expect(() => log(999)).toThrow('TOO MANY');
  hourPasses();
  report(1);
  log(1);
  expect(reports().length).toBe(LIMITS.allReports + 1);
});

it('lets only the server run the timers', () => {
  log(1);
  expect(() => call(1, server.forgetLog, { timer: logs()[0] })).toThrow('NOT ALLOWED');
  expect(() => call(1, server.forgetCount, { timer: {} })).toThrow('NOT ALLOWED');
});
