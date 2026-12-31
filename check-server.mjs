// Stops if the game server runs other rules than this copy of the source. Run node build.mjs first.
import {version} from './src/version.mjs'
const server=(process.env.SS_SERVER||'wss://maincloud.spacetimedb.com').replace(/^ws/,'http'),database=process.env.SS_DATABASE||'star-skirmishers'
const answer=await fetch(`${server}/v1/database/${database}/sql`,{method:'POST',body:'SELECT version FROM server_info',signal:AbortSignal.timeout(30000)})
const text=await answer.text(),live=answer.ok?JSON.parse(text)[0]?.rows[0]?.[0]:undefined
if(live===version)console.log('PASS the server runs the same rules, version '+version)
else{
  console.error(`The server ${live===undefined?'did not tell its version: '+text.slice(0,200):'runs version '+live}. This copy is version ${version}. Publish the module first, then run this again.`)
  process.exitCode=1
}
