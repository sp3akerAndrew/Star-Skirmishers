// Stops if the Rust server on Maincloud plays by other rules than the page that was just built. Players of that page would be
// refused. The version is the number that crates/shared/build.rs wrote during the build.
import {readFileSync, readdirSync} from 'node:fs'
const dir = 'target/wasm32-unknown-unknown/light/build'
const versions = readdirSync(dir).filter(name => name.startsWith('shared-')).flatMap(name => {
  try { return [Number(readFileSync(`${dir}/${name}/out/version.rs`, 'utf8').match(/= (\d+);/)[1])] } catch { return [] }
})
if (new Set(versions).size !== 1) throw new Error(`Expected one version of the rules in ${dir}, found ${versions.length ? versions : 'none'}. Delete target and build again.`)
const answer = await fetch('https://maincloud.spacetimedb.com/v1/database/star-skirmishers-rust/sql', {method: 'POST', body: 'SELECT version FROM server_info', signal: AbortSignal.timeout(30000)})
const text = await answer.text()
if (!answer.ok) throw new Error(`The server did not tell its version: ${text.slice(0, 200)}`)
const live = JSON.parse(text)[0]?.rows[0]?.[0]
if (live !== versions[0]) throw new Error(`The server runs version ${live} of the rules, and this page is version ${versions[0]}. Publish the module first.`)
console.log(`The server runs the same rules, version ${live}.`)
