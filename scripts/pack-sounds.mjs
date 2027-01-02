// Puts the recorded sounds of Sullivan's prototype into one file, crates/game/sounds.bin, so that a browser asks for them
// only once.
//   node scripts/pack-sounds.mjs
// The file holds the number of names, then for each its length, the name, and where its samples start and end. All
// numbers are 32 bits. The samples follow, 16 bits each, 32000 a second.
import {readFileSync, writeFileSync} from 'node:fs'
const line = readFileSync('prototype/Star_Skirmishers.html', 'utf8').split('\n').find(l => l.startsWith('const soundBank='))
const bank = JSON.parse(line.slice(line.indexOf('{'), line.lastIndexOf('}') + 1))
const names = [], parts = [], known = new Map()
let samples = 0
for (const name of Object.keys(bank).sort()) {
  const data = Buffer.from(bank[name], 'base64')
  // Some items share a sound.
  if (!known.has(bank[name])) {
    known.set(bank[name], [samples, samples + data.length / 2])
    samples += data.length / 2
    parts.push(data)
  }
  names.push([name, ...known.get(bank[name])])
}
const number = n => { const b = Buffer.alloc(4); b.writeUInt32LE(n); return b }
const list = names.flatMap(([name, from, to]) => [number(name.length), Buffer.from(name), number(from), number(to)])
writeFileSync('crates/game/sounds.bin', Buffer.concat([number(names.length), ...list, ...parts]))
console.log(`${names.length} names, ${parts.length} sounds, ${samples} samples`)
