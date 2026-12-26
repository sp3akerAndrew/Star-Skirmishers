import { t, SenderError, type Infer } from 'spacetimedb/server';
import { db } from '../../src/catalog.mjs';
import * as rules from '../../src/fleet.mjs';

// The shared rules are plain JavaScript, so their shapes are declared here.
export type Ship = { id: number; name: string; kills: number; old: boolean; levels: Record<string, number>; paid: Record<string, number>; w: string[]; a: string[] };
export type Fleet = { cash: number; cap: number; free: boolean; fac: number; ships: (Ship | null)[] };

const Item = t.object('ItemEdit', { slot: t.u8(), item: t.string() });
export const FleetEdit = t.enum('FleetEdit', {
  buyHull: t.object('BuyHull', { slot: t.u8(), hull: t.u8() }),
  sellHull: t.object('SellHull', { slot: t.u8() }),
  addLevel: Item,
  removeLevel: Item,
  swapKeys: t.object('SwapKeys', { slot: t.u8(), first: t.string(), second: t.string() }),
  rename: t.object('RenameShip', { slot: t.u8(), name: t.string() }),
});
export type FleetEdit = Infer<typeof FleetEdit>;

const MAX_EDITS = 1000;

export const newFleet = (faction: number): Fleet => rules.fleet(2000, 6, false, faction) as Fleet;

function deny(why: string): never {
  throw new SenderError(why);
}

function applyEdit(f: Fleet, edit: FleetEdit) {
  const { slot } = edit.value;
  if (slot >= f.ships.length) deny('NO SUCH SHIP SLOT');
  if (edit.tag === 'buyHull') {
    if (!rules.purchase(f, slot, edit.value.hull)) deny('CANNOT BUY THIS HULL');
    return;
  }
  const ship = f.ships[slot] ?? deny('SELECT A HULL');
  switch (edit.tag) {
    case 'sellHull':
      rules.sell(f, slot);
      break;
    case 'addLevel':
    case 'removeLevel': {
      const { item } = edit.value, up = edit.tag === 'addLevel';
      if (!Object.hasOwn(db, item)) deny('NO SUCH EQUIPMENT');
      const why = rules.reason(f, slot, item, up);
      if (why) deny(why);
      rules.changeLevel(f, slot, item, up);
      break;
    }
    case 'swapKeys': {
      const { first, second } = edit.value;
      const list = [ship.w, ship.a].find(ids => ids.includes(first) && ids.includes(second)) ?? deny('CANNOT SWAP THESE KEYS');
      const i = list.indexOf(first), j = list.indexOf(second);
      [list[i], list[j]] = [list[j]!, list[i]!];
      break;
    }
    case 'rename':
      if (!/^[A-Z0-9 -]{0,14}$/.test(edit.value.name)) deny('SHIP NAME NOT ALLOWED');
      ship.name = edit.value.name;
  }
}

/** Replays a player's whole edit list on the server's own copy, so a client cannot invent credits. */
export function design(base: string, edits: FleetEdit[], lead: number): Fleet {
  if (edits.length > MAX_EDITS) deny('TOO MANY CHANGES');
  const f = JSON.parse(base) as Fleet;
  for (const edit of edits) applyEdit(f, edit);
  const why = rules.valid(f);
  if (why) deny(why);
  if (!f.ships[lead]) deny('CHOOSE A LEAD SHIP');
  return f;
}
