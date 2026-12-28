import { beforeEach, expect, it } from 'vitest';
import { ConnectionId, Timestamp } from 'spacetimedb';
import { createModuleTestHarness, TestAuth } from 'spacetimedb/server/test-utils';
import spacetimedb, * as server from '../src/index';
import { finishSkirmish } from '../src/flow';
import type { Fleet, FleetEdit } from '../src/shipyard';
import { version } from '../../src/version.mjs';

type Player = { auth: TestAuth };
const player = (name: string, connection: bigint): Player => ({
  auth: TestAuth.fromJwtPayload(JSON.stringify({ iss: 'test', sub: name }), new ConnectionId(connection)),
});
const ann = player('ann', 1n), annTab = player('ann', 2n), bob = player('bob', 3n), cat = player('cat', 4n);
const SECOND = 1_000_000n;

let test: ReturnType<typeof createModuleTestHarness<typeof spacetimedb.schemaType>>;
// Each call is its own transaction, as it would be from a client.
const call = (p: Player, reducer: any, args: object = {}) => test.withReducerTx(p.auth, (ctx: any) => reducer(ctx, args));
const view = (p: Player, v: any): any => v(test.viewContext(p.auth));
const history = (p: Player) => [...view(p, server.myMatch).history];
const phase = (p: Player) => view(p, server.myMatch)?.phase.tag;
const seats = (p: Player) => view(p, server.mySeats) as any[];
const base = (p: Player) => JSON.parse(view(p, server.myFleet).base) as Fleet;
const draft = (p: Player) => JSON.parse(view(p, server.myFleet).draft) as Fleet;

const buy = (slot: number, hull: number): FleetEdit => ({ tag: 'buyHull', value: { slot, hull } });
const add = (slot: number, item: string): FleetEdit => ({ tag: 'addLevel', value: { slot, item } });
const remove = (slot: number, item: string): FleetEdit => ({ tag: 'removeLevel', value: { slot, item } });
const sell = (slot: number): FleetEdit => ({ tag: 'sellHull', value: { slot } });
const starter = [buy(0, 0), add(0, 'w1')];

const create = (p: Player, name = '') => {
  call(p, server.createRoom, { version, name });
  return view(p, server.myMatch).code as string;
};
const join = (p: Player, code: string, name = '') => call(p, server.joinRoom, { version, name, code });
const submit = (p: Player, edits: FleetEdit[] = [], lead = 0) => call(p, server.submitFleet, { edits, lead });
const finish = (winner: -1 | 0 | 1) => {
  const id = view(ann, server.myMatch).id;
  test.withReducerTx(TestAuth.internal(), (ctx: any) => finishSkirmish(ctx, id, winner));
};
const begin = () => {
  for (const p of [ann, bob]) call(p, server.onConnect);
  join(bob, create(ann));
  call(ann, server.pickFaction, { faction: 0 });
  call(bob, server.pickFaction, { faction: 3 });
};
const wait = (seconds: bigint) => test.clock.set(new Timestamp(test.clock.now().microsSinceUnixEpoch + seconds * SECOND));
const fireTimers = () => {
  for (const timer of [...test.db.awayTimer.iter()]) {
    if (timer.scheduledAt.tag === 'Time' && timer.scheduledAt.value.microsSinceUnixEpoch > test.clock.now().microsSinceUnixEpoch) continue;
    test.withReducerTx(TestAuth.internal(), (ctx: any) => {
      ctx.db.awayTimer.scheduledId.delete(timer.scheduledId);
      (server.awayTooLong as any)(ctx, { timer });
    });
  }
};

beforeEach(() => {
  test = createModuleTestHarness(spacetimedb, server) as any;
});

it('plays a full five-skirmish match with the right income, then a rematch', () => {
  begin();
  expect(phase(ann)).toBe('design');
  expect(base(ann).cash).toBe(1000);
  submit(ann, starter);
  expect(phase(ann)).toBe('design');
  submit(bob, starter);
  expect(phase(bob)).toBe('fight');
  expect(base(ann).cash).toBe(650);
  expect(base(ann).ships[0]!.old).toBe(true);
  // Winner grant 1100, loser grant 1000.
  finish(0);
  expect(phase(ann)).toBe('results');
  call(ann, server.nextSkirmish);
  expect(phase(ann)).toBe('results');
  call(bob, server.nextSkirmish);
  expect([base(ann).cash, base(bob).cash]).toEqual([1750, 1650]);
  for (const winner of [1, 0, 1, 1] as const) {
    submit(ann); submit(bob); finish(winner);
    expect(phase(ann)).toBe('results');
    if (view(ann, server.myMatch).history.length < 5) for (const p of [ann, bob]) call(p, server.nextSkirmish);
  }
  expect(history(bob)).toEqual([0, 1, 0, 1, 1]);
  for (const p of [ann, bob]) call(p, server.nextSkirmish);
  expect(phase(ann)).toBe('factions');
  expect(history(ann)).toEqual([]);
  expect(view(ann, server.myFleet)).toBeUndefined();
  for (const p of [ann, bob]) call(p, server.pickFaction, { faction: 1 });
  expect(base(ann).cash).toBe(1000);
});

it('replays mutual destruction with no income and no purchases', () => {
  begin();
  submit(ann, [...starter, buy(1, 0), add(1, 'w6')]); submit(bob, starter);
  const before = base(ann);
  finish(-1);
  expect(view(ann, server.myMatch)).toMatchObject({ replaying: true });
  expect(history(ann)).toEqual([]);
  expect(base(ann)).toEqual(before);
  expect(() => submit(ann, [add(0, 's1')])).toThrow('NO PURCHASES');
  submit(ann, [], 1); submit(bob);
  expect(phase(ann)).toBe('fight');
  expect(view(ann, server.myFleet).lead).toBe(1);
  finish(1);
  for (const p of [ann, bob]) call(p, server.nextSkirmish);
  expect(view(ann, server.myMatch).replaying).toBe(false);
  expect(base(ann).cash).toBe(before.cash + 1000);
});

it('rejects illegal designs and leaves the fleet unchanged', () => {
  begin();
  const untouched = view(ann, server.myFleet);
  const bad: [string, FleetEdit[], number?][] = [
    ['ADD A HULL FIRST', []],
    ['ARM SHIP 1 FIRST', [buy(0, 0)]],
    ['SELECT A HULL', [add(0, 'w1')]],
    ['CANNOT BUY THIS HULL', [buy(0, 9)]],
    ['CANNOT BUY THIS HULL', [buy(0, 0), buy(0, 1)]],
    ['CANNOT BUY THIS HULL', [0, 1, 2, 3, 4].map(slot => buy(slot, 0))],
    ['NO SUCH SHIP SLOT', [buy(6, 0)]],
    ['NO SUCH EQUIPMENT', [buy(0, 0), add(0, '__proto__')]],
    ['NO SUCH EQUIPMENT', [buy(0, 0), add(0, 'constructor')]],
    ['WEAPON SLOTS FULL', [buy(0, 0), add(0, 'w1'), add(0, 'w2'), add(0, 'w3')]],
    ['MORE CR', [buy(0, 0), add(0, 'w1'), add(0, 'w1'), add(0, 'w1'), add(0, 'w1')]],
    ['NOT INSTALLED', [buy(0, 0), remove(0, 'w1')]],
    ['FREE FACTION SYSTEM', [buy(0, 0), remove(0, 's7')]],
    ['CANNOT SWAP', [...starter, { tag: 'swapKeys', value: { slot: 0, first: 'w1', second: 'w2' } }]],
    ['SHIP NAME', [...starter, { tag: 'rename', value: { slot: 0, name: '<b>hi</b>' } }]],
    ['CHOOSE A LEAD SHIP', starter, 1],
    ['CHOOSE A LEAD SHIP', starter, 200],
    ['TOO MANY CHANGES', Array(1001).fill(sell(0))],
  ];
  for (const [why, edits, lead] of bad) {
    expect(() => submit(ann, edits, lead), why).toThrow(why);
    expect(view(ann, server.myFleet)).toEqual(untouched);
  }
});

it('replays edits from the start of the phase, so resubmitting is not cumulative', () => {
  begin();
  const edits: FleetEdit[] = [...starter, add(0, 'w6'),
    { tag: 'swapKeys', value: { slot: 0, first: 'w1', second: 'w6' } }, { tag: 'rename', value: { slot: 0, name: 'ACE-1' } }];
  submit(ann, edits); submit(ann, edits);
  expect(draft(ann)).toMatchObject({ cash: 550 });
  expect(draft(ann).ships[0]).toMatchObject({ w: ['w6', 'w1'], name: 'ACE-1' });
  call(ann, server.unready);
  submit(bob, starter);
  expect(phase(ann)).toBe('design');
  submit(ann, starter);
  expect(phase(ann)).toBe('fight');
  // Committed purchases refund half.
  finish(0); call(ann, server.nextSkirmish); call(bob, server.nextSkirmish);
  submit(ann, [sell(0), ...starter]);
  expect(draft(ann).cash).toBe(650 + 1100 + 175 - 350);
});

it('keeps picks, fleets and other rooms private', () => {
  const code = create(ann, ' ann ');
  join(bob, ' ' + code.toLowerCase());
  expect(seats(bob).map(s => [s.side, s.me, s.name])).toEqual([[0, false, 'ANN'], [1, true, 'PILOT 2']]);
  call(ann, server.pickFaction, { faction: 2 });
  expect(seats(bob)[0]).toMatchObject({ ready: true, faction: undefined });
  expect(seats(ann)[0].faction).toBe(2);
  call(bob, server.pickFaction, { faction: 1 });
  expect(seats(bob)[0].faction).toBe(2);
  submit(ann, starter);
  expect(view(bob, server.myFleet).draft).toBe(view(bob, server.myFleet).base);
  expect(draft(bob).ships.every(s => !s)).toBe(true);
  expect([view(cat, server.myMatch), view(cat, server.myFleet), seats(cat)]).toEqual([undefined, undefined, []]);
});

it('checks entry to rooms and the match phase', () => {
  expect(() => call(ann, server.createRoom, { version: version - 1, name: '' })).toThrow('LATEST VERSION');
  expect(() => create(ann, '<script>')).toThrow('NAME NOT ALLOWED');
  const code = create(ann);
  expect(code).toMatch(/^[2-9A-HJKMNP-Z]{5}$/);
  expect(() => create(ann)).toThrow('ALREADY IN A MATCH');
  expect(() => join(ann, code)).toThrow('ALREADY IN A MATCH');
  expect(() => join(bob, 'NOPE')).toThrow('NO ROOM');
  expect(() => call(ann, server.pickFaction, { faction: 0 })).toThrow('NOT POSSIBLE');
  expect(() => submit(bob)).toThrow('NOT IN A MATCH');
  join(bob, code);
  expect(() => join(cat, code)).toThrow('ROOM IS FULL');
  expect(() => call(ann, server.pickFaction, { faction: 4 })).toThrow('NO SUCH FACTION');
  expect(() => call(ann, server.nextSkirmish)).toThrow('NOT POSSIBLE');
});

it('ends the match when a player leaves, and cleans up', () => {
  begin();
  call(ann, server.leaveMatch);
  expect(view(bob, server.myMatch)).toMatchObject({ phase: { tag: 'over' }, winner: 1, ending: { tag: 'left' } });
  call(bob, server.leaveMatch);
  for (const t of [test.db.match, test.db.seat, test.db.fleet, test.db.awayTimer] as any[]) expect(t.count()).toBe(0n);
});

it('keeps a decided result when the loser or winner leaves the results screen', () => {
  begin();
  submit(ann, starter); submit(bob, starter); finish(0);
  for (let i = 0; i < 2; i++) {
    for (const p of [ann, bob]) call(p, server.nextSkirmish);
    submit(ann); submit(bob); finish(0);
  }
  call(ann, server.leaveMatch);
  expect(view(bob, server.myMatch)).toMatchObject({ winner: 0, ending: { tag: 'finished' } });
});

it('keeps the winner of a decided match who leaves during a later skirmish', () => {
  for (const later of ['design', 'fight']) {
    begin();
    submit(ann, starter); submit(bob, starter); finish(0);
    for (let i = 0; i < 2; i++) {
      for (const p of [ann, bob]) call(p, server.nextSkirmish);
      submit(ann); submit(bob); finish(0);
    }
    for (const p of [ann, bob]) call(p, server.nextSkirmish);
    if (later === 'fight') { submit(ann); submit(bob); }
    expect(phase(ann)).toBe(later);
    call(ann, server.leaveMatch);
    expect(view(bob, server.myMatch)).toMatchObject({ phase: { tag: 'over' }, winner: 0, ending: { tag: 'finished' } });
    call(bob, server.leaveMatch);
  }
});

it('names no winner when both players lose their connection', () => {
  begin();
  call(ann, server.onDisconnect);
  wait(5n);
  call(bob, server.onDisconnect);
  wait(25n); fireTimers();
  expect(view(ann, server.myMatch)).toBeUndefined();
  expect(view(bob, server.myMatch)).toMatchObject({ phase: { tag: 'over' }, winner: undefined, ending: { tag: 'disconnected' } });
  wait(5n); fireTimers();
  for (const t of [test.db.match, test.db.seat, test.db.fleet, test.db.awayTimer] as any[]) expect(t.count()).toBe(0n);
});

it('forfeits after 30 seconds away, but not for a quick return or a second window', () => {
  begin();
  call(annTab, server.onConnect);
  call(ann, server.onDisconnect);
  expect(seats(bob)[0].awayUntil).toBeUndefined();
  call(annTab, server.onDisconnect);
  expect(seats(bob)[0].awayUntil.microsSinceUnixEpoch).toBe(test.clock.now().microsSinceUnixEpoch + 30n * SECOND);
  wait(29n); fireTimers();
  expect(phase(ann)).toBe('design');
  call(ann, server.onConnect);
  expect(seats(bob)[0].awayUntil).toBeUndefined();
  wait(60n); fireTimers();
  expect(phase(ann)).toBe('design');
  call(ann, server.onDisconnect);
  wait(30n); fireTimers();
  expect(view(ann, server.myMatch)).toBeUndefined();
  expect(view(bob, server.myMatch)).toMatchObject({ winner: 1, ending: { tag: 'disconnected' } });
  expect(() => call(bob, server.awayTooLong, { timer: { player: bob } })).toThrow('NOT ALLOWED');
});

it('removes an abandoned room', () => {
  call(ann, server.onConnect);
  create(ann);
  call(ann, server.onDisconnect);
  wait(30n); fireTimers();
  expect(test.db.match.count()).toBe(0n);
});
