// Stops if the Rust server on Maincloud plays by other rules than this source. Players of a page built from it would be refused.
import {execFileSync} from 'node:child_process'
const version = Number(execFileSync('cargo', ['run', '-q', '-p', 'shared', '--example', 'version'], {encoding: 'utf8', stdio: ['ignore', 'pipe', 'inherit']}))
const answer = await fetch('https://maincloud.spacetimedb.com/v1/database/star-skirmishers-rust/sql', {method: 'POST', body: 'SELECT version FROM server_info', signal: AbortSignal.timeout(30000)})
const text = await answer.text()
if (!answer.ok) throw new Error(`The server did not tell its version: ${text.slice(0, 200)}`)
const live = JSON.parse(text)[0]?.rows[0]?.[0]
if (live !== version) throw new Error(`The server runs version ${live} of the rules, and this source is version ${version}. Publish the module first.`)
console.log(`The server runs the same rules, version ${live}.`)
