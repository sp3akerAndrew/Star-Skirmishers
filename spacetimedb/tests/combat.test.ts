import { beforeEach, expect, it, vi } from 'vitest';
import { ConnectionId, Timestamp } from 'spacetimedb';
import { createModuleTestHarness, TestAuth } from 'spacetimedb/server/test-utils';
import spacetimedb, * as server from '../src/index';
import { forgetFights, KEY_COUNT, type Game } from '../src/combat';
import { forgetReports } from '../src/debug';
import type { Fleet, FleetEdit } from '../src/shipyard';
import { version } from '../../src/version.mjs';
import { duel, restore } from '../../src/combat.mjs';
import { autopilot } from '../../src/cpu.mjs';

const player = (name: string, connection: bigint) =>
  TestAuth.fromJwtPayload(JSON.stringify({ iss: 'test', sub: name }), new ConnectionId(connection));
const ann = player('ann', 1n), bob = player('bob', 2n), pilots = [ann, bob];
const JUMP = 1 << 9, THRUST = 1, LEFT = 1 << 1, RIGHT = 1 << 2, WEAPON = 1 << 3, ABILITY = 1 << 7;

let test: ReturnType<typeof createModuleTestHarness<typeof spacetimedb.schemaType>>;
const call = (p: TestAuth, reducer: any, args: object = {}) => test.withReducerTx(p, (ctx: any) => reducer(ctx, args));
const view = (p: TestAuth, v: any): any => v(test.viewContext(p));
const sight = (p: TestAuth) => {
  const s = view(p, server.mySnapshot);
  return s && { ...s, need: [...s.need] };
};
const phase = () => view(ann, server.myMatch)?.phase.tag;
const fleet = (p: TestAuth) => JSON.parse(view(p, server.myFleet).base) as Fleet;
const only = (table: any): any => [...table.iter()][0];
const fight = () => only(test.db.fight);
const saved = () => JSON.parse(only(test.db.simState).json);
const wait = (micros: bigint) => test.clock.set(new Timestamp(test.clock.now().microsSinceUnixEpoch + micros));
const tick = () => {
  const timer = only(test.db.fightTimer);
  if (timer) test.withReducerTx(TestAuth.internal(), (ctx: any) => (server.fightTick as any)(ctx, { timer }));
};
/** Runs exactly this many steps, four per tick. */
const steps = (n: number) => {
  for (; n > 0; n -= 4) {
    const f = fight();
    test.clock.set(new Timestamp(f.clockAt.microsSinceUnixEpoch + BigInt(Math.ceil(((f.step - f.clockStep + Math.min(4, n)) * 1e6) / 120))));
    tick();
  }
};
const send = (p: TestAuth, from: number, keys: number[]) => call(p, server.sendInput, { from, keys });
const hold = (p: TestAuth, keys: number, n: number) => { for (let i = 0; i < n; i += 60) send(p, fight().step + i, Array(Math.min(60, n - i)).fill(keys)); };
/** Changes the saved fight and makes the module load it. */
const rig = (change: (save: any) => void) => {
  const row = only(test.db.simState), save = JSON.parse(row.json);
  change(save);
  test.withReducerTx(TestAuth.internal(), (ctx: any) => {
    ctx.db.simState.matchId.update({ ...row, json: JSON.stringify(save) });
  });
  forgetFights();
};

const ship = (slot: number, hull: number, ...items: string[]): FleetEdit[] =>
  [{ tag: 'buyHull', value: { slot, hull } }, ...items.map((item): FleetEdit => ({ tag: 'addLevel', value: { slot, item } }))];
const begin = (a = [...ship(0, 0, 'w1'), ...ship(1, 0, 'w1')], b = a) => {
  for (const p of pilots) call(p, server.onConnect);
  call(ann, server.createRoom, { version, name: 'ann' });
  call(bob, server.joinRoom, { version, name: 'bob', code: view(ann, server.myMatch).code });
  call(ann, server.pickFaction, { faction: 0 });
  call(bob, server.pickFaction, { faction: 1 });
  call(ann, server.submitFleet, { edits: a, lead: 0 });
  call(bob, server.submitFleet, { edits: b, lead: 0 });
};
const fightTables = () => [test.db.fight, test.db.simState, test.db.pilotInput, test.db.snapshot, test.db.destroyed, test.db.fightTimer] as any[];

beforeEach(() => {
  test = createModuleTestHarness(spacetimedb, server) as any;
  forgetFights();
  forgetReports();
});

it('plays whole fights exactly like the local game, even when module memory is lost', () => {
  begin([...ship(0, 0, 'w1'), ...ship(1, 2, 'w14')], [...ship(0, 2, 'w2'), ...ship(1, 0, 'w7')]);
  // The same fight in the plain game, flown by the CPU pilots.
  const local = restore([fleet(ann), fleet(bob)], only(test.db.simState).json) as unknown as Game;
  let replaced = 0, ticks = 0;
  while (phase() === 'fight') {
    const from = fight().step, keys: number[][] = [[], []];
    for (let i = 0; i < 4 && !local.done && !local.need.length; i++) {
      const pair = [0, 1].map(side => {
        const down = autopilot(local as any, side, 2) as boolean[];
        return Array.from({ length: KEY_COUNT }, (_, k) => !!down[k]);
      });
      pair.forEach((down, side) => keys[side]!.push(down.reduce((m, on, k) => (on ? m | (1 << k) : m), 0)));
      local.step(pair);
      local.events.length = 0;
    }
    pilots.forEach((p, side) => send(p, from, keys[side]!));
    if (++ticks % 17 === 0) forgetFights();
    steps(4);
    if (local.need.length) {
      expect(saved()).toEqual(JSON.parse(local.save()));
      expect(test.db.fightTimer.count()).toBe(0n);
      for (const side of [...local.need]) {
        const slot = local.reserves(side)[0]!.slot;
        call(pilots[side]!, server.chooseReplacement, { slot });
        local.replace(side, slot);
        replaced++;
      }
      expect(saved()).toEqual(JSON.parse(local.save()));
    }
    if (ticks > 30_000) throw new Error('the fight never ended');
  }
  expect(local.done).toBe(true);
  expect(replaced).toBeGreaterThan(0);
  expect(local.winner).toBeGreaterThanOrEqual(0);
  expect([...view(ann, server.myMatch).history]).toEqual([local.winner]);
  expect(pilots.map(p => fleet(p).ships.map(s => s?.kills))).toEqual(local.teams.map(f => f.map(s => s?.build.kills)));
  for (const table of fightTables()) expect(table.count()).toBe(0n);
}, 60_000);

it('counts down, follows the clock and does not race after a stall', () => {
  begin();
  expect(sight(ann)).toMatchObject({ step: 0, need: [], me: { slot: 0 } });
  expect(sight(ann).startsAt.microsSinceUnixEpoch - test.clock.now().microsSinceUnixEpoch).toBe(2_500_000n);
  wait(2_499_000n); tick();
  expect(fight().step).toBe(0);
  wait(101_000n); tick();
  expect(fight().step).toBe(12);
  wait(60_000_000n); tick();
  expect(fight().step).toBe(72);
  wait(100_000n); tick();
  expect(fight().step).toBe(84);
  expect(() => call(ann, server.fightTick, { timer: only(test.db.fightTimer) })).toThrow('NOT ALLOWED');
});

it('uses keys at their step, holds late ones for 250 ms and refuses bad ones', () => {
  begin();
  send(ann, 2, [THRUST]);
  steps(4);
  expect(sight(ann).me).toMatchObject({ keys: THRUST, thrust: true });
  expect(sight(bob).me.keys).toBe(0);
  steps(28);
  expect(sight(ann).me.keys).toBe(THRUST);
  steps(4);
  expect(sight(ann).me.keys).toBe(0);
  // Only the part that is still ahead counts.
  send(ann, 34, [THRUST, THRUST, 6, 6]);
  expect([...test.db.pilotInput.iter()].map(r => r.from)).toEqual([2, 36]);
  send(ann, 0, [THRUST]);
  steps(4);
  expect(sight(ann).me.keys).toBe(6);
  expect(() => send(ann, fight().step, [1 << 11])).toThrow('NO SUCH KEY');
  expect(() => send(ann, fight().step, [])).toThrow('OUT OF RANGE');
  expect(() => send(ann, fight().step, Array(61).fill(0))).toThrow('OUT OF RANGE');
  expect(() => send(ann, fight().step + 241, [0])).toThrow('OUT OF RANGE');
  expect(() => { for (let i = 0; i < 300; i++) send(ann, fight().step + 5, [0]); }).toThrow('TOO MANY KEYS');
  // Old keys are removed with each full save.
  steps(120);
  expect(test.db.pilotInput.count()).toBe(0n);
});

it('follows keys that always arrive too late, and lets go when they stop', () => {
  begin();
  steps(8);
  let turned = 0;
  // Every batch is for the four steps that were just played.
  for (let n = 0; n < 60; n++) {
    send(ann, fight().step - 4, Array(4).fill(LEFT));
    const before = sight(ann).me.angle;
    steps(4);
    if (sight(ann).me.angle !== before) turned++;
  }
  expect(turned).toBeGreaterThanOrEqual(57);
  // A release that is late counts as well.
  send(ann, fight().step - 4, [LEFT, LEFT, LEFT, 0]);
  steps(4);
  expect(sight(ann).me.keys).toBe(0);
  send(ann, fight().step - 4, Array(4).fill(LEFT));
  steps(28);
  expect(sight(ann).me.keys).toBe(LEFT);
  steps(4);
  expect(sight(ann).me.keys).toBe(0);
});

it('uses the last of several late batches, and only until keys on time take over', () => {
  begin();
  steps(80);
  send(ann, 0, Array(4).fill(LEFT));
  send(ann, 4, Array(4).fill(THRUST));
  send(ann, 82, [WEAPON, WEAPON]);
  steps(1);
  expect(sight(ann).me.keys).toBe(THRUST);
  steps(3);
  expect(sight(ann).me.keys).toBe(WEAPON);
  expect(sight(bob).me.keys).toBe(0);
});

it('plays late keys the same way again after module memory is lost', () => {
  const run = (forget: boolean) => {
    test = createModuleTestHarness(spacetimedb, server) as any;
    forgetFights();
    begin();
    for (let n = 0; n < 50; n++) {
      if (fight().step >= 4) send(ann, fight().step - 4, Array(4).fill(n % 9 < 5 ? LEFT | THRUST : THRUST));
      steps(4);
      if (forget) forgetFights();
    }
    const { x, y, angle, keys } = sight(ann).me;
    return { x, y, angle, keys };
  };
  expect(run(true)).toEqual(run(false));
});

it('ignores keys from before a countdown', () => {
  begin([...ship(0, 0, 'w1'), ...ship(1, 0, 'w1')]);
  steps(8);
  rig(save => { save.teams[0][0].jump = 0.01; });
  steps(4);
  call(ann, server.chooseReplacement, { slot: 1 });
  send(ann, fight().step - 4, Array(4).fill(THRUST));
  expect(test.db.pilotInput.count()).toBe(0n);
  steps(4);
  expect(sight(ann).me.keys).toBe(0);
});

it('stops for replacements until every player who needs one has chosen', () => {
  begin();
  expect(() => call(ann, server.chooseReplacement, { slot: 1 })).toThrow('DO NOT NEED');
  rig(save => { for (const team of save.teams) Object.assign(team[0], { jump: 0.01 }); });
  steps(4);
  expect(sight(ann)).toMatchObject({ need: [0, 1], me: { exited: true }, foe: { tag: 'escaped' } });
  expect(sight(ann).reserves.map((s: any) => s.slot)).toEqual([1]);
  const { step } = fight();
  send(ann, step, [THRUST]);
  expect(test.db.pilotInput.count()).toBe(0n);
  for (const slot of [0, 2, 9]) expect(() => call(ann, server.chooseReplacement, { slot })).toThrow('CANNOT FLY');
  call(ann, server.chooseReplacement, { slot: 1 });
  expect(sight(bob).need).toEqual([1]);
  expect(test.db.fightTimer.count()).toBe(0n);
  forgetFights();
  call(bob, server.chooseReplacement, { slot: 1 });
  expect(sight(bob)).toMatchObject({ need: [], step, me: { slot: 1, exited: false }, foe: { tag: 'visible' } });
  expect(sight(bob).startsAt.microsSinceUnixEpoch).toBe(test.clock.now().microsSinceUnixEpoch + 2_500_000n);
  steps(8);
  expect(fight().step).toBe(step + 8);
  // The jump key works, and the ship that escaped can come back.
  hold(ann, JUMP, 60);
  steps(60);
  expect(sight(bob).foe.value.jump).toBeGreaterThan(4);
  steps(560);
  expect(sight(bob).need).toEqual([0]);
  expect(sight(ann).reserves.map((s: any) => s.slot)).toEqual([0]);
});

it('replays the skirmish after mutual destruction', () => {
  begin(ship(0, 0, 'w1'));
  rig(save => { for (const team of save.teams) team[0].hp = 0; });
  steps(4);
  expect(sight(ann)).toMatchObject({ foe: { tag: 'destroyed' }, after: 357 });
  steps(356);
  expect(phase()).toBe('fight');
  steps(4);
  send(ann, 360, [THRUST]);
  expect(phase()).toBe('design');
  expect(view(ann, server.myMatch).replaying).toBe(true);
  expect(fleet(ann).ships[0]!.kills).toBe(1);
  for (const table of fightTables()) expect(table.count()).toBe(0n);
});

it('never sends the enemy HP, battery, reserves or unused equipment', () => {
  begin([...ship(0, 0, 'w6', 'w1'), ...ship(1, 0, 'w1')], [...ship(0, 0, 'w1'), ...ship(1, 0, 'w1')]);
  steps(4);
  const { foe, ...rest } = sight(bob);
  expect(foe.tag).toBe('visible');
  expect(Object.keys(foe.value)).not.toEqual(expect.arrayContaining(['hp']));
  for (const secret of ['hp', 'energy', 'armor', 'cool', 'cloak', 'kills', 'gear', 'slot', 'levels']) expect(foe.value).not.toHaveProperty(secret);
  expect(foe.value).toMatchObject({ used: [], turret: undefined });
  expect(rest).not.toHaveProperty('seed');
  expect(sight(bob).me.hp).toBeGreaterThan(0);
  hold(ann, WEAPON << 1, 4);
  steps(4);
  expect(sight(bob).foe.value.used).toEqual(['w1']);
  expect(sight(bob).shots.some((p: any) => p.side === 0 && p.id === 'w1')).toBe(true);
  expect(view(player('cat', 9n), server.mySnapshot)).toBeUndefined();
});

it('shows the stage of enemy damage, but not the HP behind it', () => {
  begin();
  const full = sight(ann).me.hp;
  for (const [percent, damage] of [[100, 0], [77, 0], [75, 1], [52, 1], [50, 2], [27, 2], [25, 3], [12, 3], [10, 4], [1, 4]] as const) {
    rig(save => { save.teams[0][0].hp = (full * percent) / 100; });
    steps(4);
    expect(sight(bob).foe.value.damage, percent + '%').toBe(damage);
    expect(sight(bob).foe.value).not.toHaveProperty('hp');
  }
});

it('tells which way the enemy turns, and for how long', () => {
  begin();
  steps(4);
  expect(sight(bob).foeSteerDir).toBe(0);
  for (const [key, direction] of [[RIGHT, 1], [LEFT, -1]] as const) {
    hold(ann, key, 8);
    steps(8);
    const { foeSteerDir, foeSteerTime } = sight(bob), { me } = sight(ann);
    expect(foeSteerDir).toBe(direction);
    expect(foeSteerTime).toBeGreaterThan(0);
    expect([foeSteerDir, foeSteerTime]).toEqual([me.steerDir, me.steerTime]);
  }
});

it('hides a cloaked ship except while it flickers, or always at level four', () => {
  begin(ship(0, 0, 'w1', 'a1'));
  hold(ann, ABILITY, 4);
  steps(4);
  hold(ann, LEFT, 180);
  const seen = new Set<string>();
  for (let i = 0; i < 40; i++) {
    const { foe, events, foeSteerDir, foeSteerTime } = sight(bob);
    expect([foeSteerDir, foeSteerTime]).toEqual([0, 0]);
    seen.add(foe.tag);
    if (foe.tag === 'flicker') expect(Object.keys(foe.value).sort()).toEqual(['angle', 'hull', 'x', 'y']);
    if (foe.tag !== 'visible') for (const e of events) if (e.side === 0) expect(e.place).toBeUndefined();
    steps(4);
  }
  expect([...seen].sort()).toEqual(['cloaked', 'flicker']);
  expect(sight(ann).me.cloak).toBeGreaterThan(0);
});

it('ends the fight and clears it when a player leaves or stays away', () => {
  begin();
  steps(40);
  call(bob, server.onDisconnect);
  steps(40);
  expect(phase()).toBe('fight');
  const timer = only(test.db.awayTimer);
  wait(30_000_000n);
  test.withReducerTx(TestAuth.internal(), (ctx: any) => (server.awayTooLong as any)(ctx, { timer }));
  expect(view(ann, server.myMatch)).toMatchObject({ phase: { tag: 'over' }, winner: 0, ending: { tag: 'disconnected' } });
  for (const table of fightTables()) expect(table.count()).toBe(0n);
  tick();
});

it('logs a stalled fight and slows down instead of racing to catch up', () => {
  const log = vi.spyOn(console, 'warn').mockImplementation(() => {});
  begin();
  steps(40);
  expect(log).not.toHaveBeenCalled();
  wait(3_000_000n); tick();
  expect(log).toHaveBeenCalledTimes(1);
  expect(log.mock.calls[0]![0]).toMatch(/^FIGHT STALLED match 1: 3000 ms behind at step 40$/);
  expect(fight().step).toBe(100);
  steps(8);
  expect(log).toHaveBeenCalledTimes(1);
  log.mockRestore();
});

it('saves a full copy of the fight once per second, and drops the keys it covers', () => {
  begin();
  const seen = new Set<number>();
  for (let i = 0; i < 120; i++) {
    hold(ann, THRUST, 4); steps(4);
    seen.add(only(test.db.simState).step);
    expect(fight().step - only(test.db.simState).step).toBeLessThan(120);
    expect(test.db.pilotInput.count()).toBeLessThan(31n);
  }
  expect([...seen]).toEqual([0, 120, 240, 360, 480]);
});

it('saves the fight in the same call that reports a destroyed ship', () => {
  begin();
  steps(40);
  rig(save => { save.teams[1][0].hp = 0; });
  steps(4);
  const [lost] = view(ann, server.myLosses);
  expect(lost).toMatchObject({ side: 1, at: Math.fround(sight(ann).losses[0].at) });
  expect(view(bob, server.myLosses)).toHaveLength(1);
  // A restart goes back to this save, so the ship stays destroyed.
  expect(only(test.db.simState).step).toBe(fight().step);
  expect(saved().losses).toHaveLength(1);
  steps(8);
  expect(view(ann, server.myLosses)).toHaveLength(1);
});

it('sends enough for the game to predict a flight, shots included, exactly as the server plays it', () => {
  begin([...ship(0, 0, 'w1', 'w14')]);
  steps(8);
  const from = sight(ann), keys = Array.from({ length: 48 }, (_, i) => THRUST | (i % 16 < 8 ? 2 : 4) | (i % 12 < 6 ? 24 : 0));
  send(ann, from.step, keys);
  const base = fleet(ann), game = duel([base, base], [0, 0], 1) as any, [me, foe] = game.teams.map((team: any) => team[0]);
  const { cool, keys: used, ...own } = from.me;
  const list = (mask: number) => Array.from({ length: KEY_COUNT }, (_, k) => !!((mask >> k) & 1));
  Object.assign(me, own, { cool: Object.fromEntries(me.gear.map((q: any, i: number) => [q.id, cool[i]])), last: list(used) });
  Object.assign(foe, from.foe.value, { gear: [], armor: [2, 2], lit: [0, 0], hp: 100, burn: 0, shield: 0 });
  game.follow({ time: from.time, ships: [me, foe], shots: [], waves: [],
    bodies: from.bodies.map((b: any) => ({ ...b, hp: Infinity, spin: from.moonSpin, g: b.type === 6 ? 1210000 : b.type === 7 && b.r === 22 ? 105000 : 0 })) });
  for (const mask of keys) game.step([list(mask), []]);
  steps(48);
  const real = sight(ann);
  for (const k of ['x', 'y', 'vx', 'vy', 'angle', 'energy']) expect(me[k]).toBeCloseTo(real.me[k], 1);
  const mine = real.shots.filter((p: any) => p.side === 0);
  expect(mine.length).toBeGreaterThan(2);
  expect(game.shots).toHaveLength(mine.length);
  mine.forEach((p: any, i: number) => { expect(game.shots[i].x).toBeCloseTo(p.x, 1); expect(game.shots[i].y).toBeCloseTo(p.y, 1); });
});

const setLevel = (level: number) => test.withReducerTx(TestAuth.internal(), (ctx: any) => {
  ctx.db.debugSetting.id.delete(0);
  ctx.db.debugSetting.insert({ id: 0, level });
});
const logs = () => {
  const lines: string[] = [];
  for (const kind of ['info', 'warn', 'error'] as const) vi.spyOn(console, kind).mockImplementation(text => { lines.push(String(text)); });
  return lines;
};

it('logs only problems until the owner raises the level', () => {
  const lines = logs();
  begin();
  steps(8);
  send(ann, 8, Array(20).fill(THRUST));
  steps(20);
  expect(lines).toEqual([]);
  setLevel(1);
  call(bob, server.leaveMatch);
  expect(lines.some(l => l.startsWith('PLAYER GONE') && l.includes('side 1: left'))).toBe(true);
  expect(lines.some(l => l.startsWith('PHASE') && l.includes('fight to over'))).toBe(true);
  vi.restoreAllMocks();
});

it('logs every change of keys at the highest level, and keys that stay away at any level', () => {
  const lines = logs();
  begin();
  setLevel(2);
  send(ann, 0, Array(8).fill(THRUST));
  steps(8);
  expect(lines).toContain(`KEYS match ${fight().matchId} side 0 step 4: 0 to ${THRUST}`);
  setLevel(0);
  lines.length = 0;
  steps(80);
  expect(lines.filter(l => l.startsWith('KEYS MISSING side 0'))).toHaveLength(1);
  vi.restoreAllMocks();
});

it('logs a failed check once and lets the fight go on', () => {
  begin();
  steps(8);
  rig(save => { save.teams[0][0].energy = -1e6; });
  const lines = logs(), before = fight().step;
  steps(20);
  expect(lines.filter(l => l.startsWith('CHECK FAILED battery'))).toHaveLength(1);
  expect(fight().step).toBe(before + 20);
  vi.restoreAllMocks();
});
