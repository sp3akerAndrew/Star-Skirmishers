// Runs a built app without its window and plays through the start of a match on it.
// Usage: node test/check.mjs <path to the app> [--network]
// --network also opens the battle to the network, looks for it there and joins it with an internet invite code.
import assert from 'node:assert/strict'
import {spawn,execFileSync} from 'node:child_process'
import {once} from 'node:events'
import {mkdtempSync,writeFileSync,rmSync} from 'node:fs'
import {createRequire} from 'node:module'
import {tmpdir} from 'node:os'
import {join,dirname} from 'node:path'
import {createInterface} from 'node:readline'
import {setTimeout as wait} from 'node:timers/promises'
import {fileURLToPath,pathToFileURL} from 'node:url'

const [exe,mode]=process.argv.slice(2),network=mode==='--network'
assert(exe,'Give the path to the app')
const root=join(dirname(fileURLToPath(import.meta.url)),'..','..')

// The game's own connection code, as the page uses it.
const {build}=createRequire(join(root,'package.json'))('esbuild')
const dir=mkdtempSync(join(tmpdir(),'lan-check-')),file=join(dir,'server.mjs')
await build({entryPoints:[join(root,'net','server.mjs')],bundle:true,format:'esm',platform:'browser',outfile:file})
const {connect}=await import(pathToFileURL(file))
const {protocol}=await import(pathToFileURL(join(root,'src','protocol.mjs')))

const until=async(what,test)=>{for(let i=0;i<150;i++){const value=await test();if(value)return value;await wait(100)}throw Error('Timed out: '+what)}
async function player(uri){
  let status=''
  const link=connect({uri,database:'star-skirmishers',onToken(){},onStatus(s){status=s},onChange(){}})
  await until('connection',()=>{assert.notEqual(status,'failed');return status==='ready'})
  return link
}

const start=async(...args)=>{
  const child=spawn(exe,args,{stdio:['pipe','pipe','inherit']})
  const [line]=await Promise.race([once(createInterface({input:child.stdout}),'line'),once(child,'exit').then(([code])=>{throw Error('The app ended with '+code)})])
  return [child,JSON.parse(line)]
}
async function meet(host,guest){
  const first=await player(host),second=await player(guest)
  await first.call('createRoom',{version:protocol,name:'HOST'})
  const {code}=await until('room',()=>first.match())
  await second.call('joinRoom',{version:protocol,name:'FRIEND',code})
  for(const p of [first,second])await until('faction screen',()=>p.match()?.phase==='factions')
  await Promise.all([first.call('pickFaction',{faction:0}),second.call('pickFaction',{faction:1})])
  for(const p of [first,second])await until('design screen',()=>p.match()?.phase==='design'&&p.fleet())
  assert.deepEqual(first.seats().map(s=>s.name).sort(),['FRIEND','HOST'])
  const times=[]
  for(let i=0;i<20;i++){const from=performance.now();await second.call('unready');times.push(performance.now()-from)}
  await second.call('leaveMatch')
  first.close();second.close()
  return `${code}, ${times.sort((a,b)=>a-b)[10].toFixed(1)} ms per call`
}

const app=spawn(exe,['--headless',...network?['--invite']:['--local']],{stdio:['pipe','pipe','inherit']})
try{
  const lines=createInterface({input:app.stdout})
  const [line]=await Promise.race([once(lines,'line'),once(app,'exit').then(([code])=>{throw Error('The app ended with '+code)})])
  const hosted=JSON.parse(line)
  assert(!hosted.error,hosted.error)
  console.log('Hosting',line)
  const base=`127.0.0.1:${hosted.port}`,url='http://'+base

  const page=await fetch(url+'/')
  assert.equal(page.status,200);assert.match(page.headers.get('content-type'),/text\/html/)
  const game=await page.text()
  assert.match(game,/onlineServer=\{uri:location\.origin/);assert.doesNotMatch(game,/maincloud/)
  console.log('ok  the game page is served and connects back to its own address')

  for(const [method,path] of [['PUT','/v1/database/star-skirmishers'],['DELETE','/v1/database/star-skirmishers'],['POST','/v1/database'],['POST','/v1/identity'],
    ['POST','/v1/database/star-skirmishers/sql'],['POST','/v1/database/star-skirmishers/call/leave_match'],['GET','/v1/database/star-skirmishers/logs'],['POST','/v1/mcp'],['GET','/v1/metrics'],
    ['GET','/v1/database/star-skirmishers/subscribe/../schema'],['GET','/v1/database/other/subscribe']]){
    const {status}=await fetch(url+path,{method})
    assert([404,405].includes(status),`${method} ${path} answered ${status}`)
  }
  console.log('ok  nothing else of the server is reachable')

  console.log('ok  two players met and reached ship design: '+await meet('ws://'+base,'ws://'+base))

  if(network){
    assert(hosted.addresses.length,'No network address')
    const card=await (await fetch(`http://${hosted.addresses[0]}:${hosted.port}/lan.json`)).json()
    assert.equal(card.id,hosted.id)
    console.log('ok  it answers at '+hosted.addresses[0])
    const found=JSON.parse(execFileSync(exe,['--find'],{encoding:'utf8'}))
    assert(found.some(b=>b.id===hosted.id&&b.address),'Not found on the network: '+JSON.stringify(found))
    console.log('ok  another copy of the app found it on the network')

    for(const [name,...args] of [['directly'],['through a relay','--relay']]){
      const [guest,joined]=await start('--join',hosted.invite,...args)
      try{
        assert(!joined.error,joined.error)
        if(args.length)assert.equal(joined.direct,false)
        console.log(`ok  the invite code works ${name} (direct: ${joined.direct}): `+await meet('ws://'+base,'ws://127.0.0.1:'+joined.port))
      }finally{guest.kill('SIGKILL')}
    }
    // The same battle, but a wrong secret.
    const at=60,wrong=hosted.invite.slice(0,at)+(hosted.invite[at]==='a'?'b':'a')+hosted.invite.slice(at+1)
    const [stranger,refused]=await start('--join',wrong)
    try{
      assert(!refused.error,refused.error)
      await assert.rejects(fetch(`http://127.0.0.1:${refused.port}/lan.json`))
      console.log('ok  a wrong code gets nothing')
    }finally{stranger.kill('SIGKILL')}
  }

  const servers=()=>process.platform==='win32'?execFileSync('tasklist',['/FI','IMAGENAME eq star-skirmishers-server.exe']).toString().includes('star-skirmishers-server')
    :execFileSync('/bin/ps',['-axo','comm']).toString().includes('star-skirmishers-server')
  assert(servers())
  // As if the app crashed.
  app.kill('SIGKILL')
  await until('the server to stop',()=>!servers())
  console.log('ok  the server stops with the app, even after a crash')
}finally{app.kill('SIGKILL');rmSync(dir,{recursive:true,force:true})}
process.exit(0)
