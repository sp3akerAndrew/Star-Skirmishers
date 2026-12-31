// Puts the recorded sounds into one file, sound/sounds.bin, so that a browser asks for them only once.
//   node scripts/pack-sounds.mjs <folder with the .wav files of the JavaScript game>
// The file holds the number of names, then for each its length, the name, and where its samples start and end. All
// numbers are 32 bits. The samples follow, 16 bits each, 32000 a second.
import {readdirSync, readFileSync, writeFileSync} from 'node:fs'
const folder = process.argv[2]
const names = [], parts = [], known = new Map()
let samples = 0
for (const file of readdirSync(folder).filter(f => f.endsWith('.wav')).sort()) {
  const wav = readFileSync(`${folder}/${file}`)
  let at = 12, data
  while (at < wav.length && !data) {
    const kind = wav.toString('latin1', at, at + 4), size = wav.readUInt32LE(at + 4)
    if (kind === 'fmt ' && (wav.readUInt16LE(at + 10) !== 1 || wav.readUInt32LE(at + 12) !== 32000 || wav.readUInt16LE(at + 22) !== 16)) throw Error(`${file} is not 16 bit mono at 32 kHz`)
    if (kind === 'data') data = wav.subarray(at + 8, at + 8 + size)
    at += 8 + size + size % 2
  }
  // Some items share a sound.
  const key = data.toString('latin1')
  if (!known.has(key)) {
    known.set(key, [samples, samples + data.length / 2])
    samples += data.length / 2
    parts.push(data)
  }
  names.push([file.slice(0, -4), ...known.get(key)])
}
const number = n => { const b = Buffer.alloc(4); b.writeUInt32LE(n); return b }
const list = names.flatMap(([name, from, to]) => [number(name.length), Buffer.from(name), number(from), number(to)])
writeFileSync('sound/sounds.bin', Buffer.concat([number(names.length), ...list, ...parts]))
console.log(`${names.length} names, ${parts.length} sounds, ${samples} samples`)
