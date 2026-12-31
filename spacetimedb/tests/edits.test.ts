import { expect, it } from 'vitest';
import { design, newFleet, type Fleet, type FleetEdit } from '../src/shipyard';
import { db } from '../../src/catalog.mjs';
import * as rules from '../../src/fleet.mjs';
import { fleetEdits } from '../../src/online.mjs';

// The game sends the difference between two fleets. The server must arrive at the same fleet.
it('repeats any design made in the bay from the list of changes the game sends', () => {
  let seed = 7;
  const random = (n: number) => ((seed = (Math.imul(seed, 1664525) + 1013904223) >>> 0) >>> 8) % n;
  const items = Object.keys(db);
  let sent = 0;
  for (let match = 0; match < 40; match++) {
    let base = newFleet(match % 4);
    for (let round = 0; round < 5; round++) {
      base.cash += 1000 + 50 * random(5);
      const f = rules.clone(base) as Fleet;
      for (let i = 0; i < 90; i++) {
        const slot = random(6), ship = f.ships[slot], what = random(20);
        if (!ship) { if (random(3) === 0) rules.purchase(f, slot, random(3)); }
        else if (what === 0) rules.sell(f, slot);
        else if (what === 1) ship.name = ['ACE-1', '', 'NO 7'][random(3)]!;
        else if (what === 2 && ship.w.length > 1) ship.w.reverse();
        else if (what === 3 && ship.a.length > 1) ship.a.push(ship.a.shift()!);
        else rules.changeLevel(f, slot, items[random(items.length)]!, what < 14);
      }
      f.ships.forEach((ship, slot) => { if (ship && !ship.w.length) rules.sell(f, slot); });
      if (rules.valid(f)) continue;
      const edits = fleetEdits(base, f).map(({ tag, value }: any) => ({ tag: tag[0].toLowerCase() + tag.slice(1), value })) as FleetEdit[];
      const got = design(JSON.stringify(base), edits, f.ships.findIndex(Boolean));
      rules.commit(got); rules.commit(f);
      expect(got).toEqual(f);
      sent++;
      base = f;
    }
  }
  expect(sent).toBeGreaterThan(100);
});
