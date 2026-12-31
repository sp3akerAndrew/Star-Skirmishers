// A restored fight must continue exactly like one that was never interrupted.
import assert from 'node:assert/strict'
import {fleet,buildCPU,purchase,changeLevel} from '../src/fleet.mjs'
import {duel,restore,hidden} from '../src/combat.mjs'
import {autopilot} from '../src/cpu.mjs'
const copy=x=>JSON.parse(JSON.stringify(x))
const parsed=g=>JSON.parse(g.save())
const deploy=g=>{for(const i of [...g.need])assert(g.replace(i,g.reserves(i)[0].slot))}
const input=(...ks)=>{const a=[];for(const k of ks)a[k]=true;return a}
function advance(g,keys){deploy(g);g.step(keys);const n=g.events.length;g.events.length=0;return n}
// Record CPU fights, then replay the same keys with a save and restore every few steps.
let finished=0,replaced=0
const covered=new Set()
for(let z=0;z<16;z++){
 const teams=[z,(z*7+5)%16].map((n,j)=>{const f=fleet(2000,6,false,(z>>j)%4);f.cash=4000;buildCPU(f,n,3,new Set());return f})
 const open=[0,0],opts={moon:z%2===0},whole=duel(copy(teams),open,9000+z,opts),keys=[],marks=[],every=z?37:1,limit=z?14400:1200
 while(keys.length<limit&&!whole.done){
  replaced+=whole.need.length;deploy(whole)
  const pair=[autopilot(whole,0,2).slice(),autopilot(whole,1,2).slice()]
  keys.push(pair);const n=advance(whole,pair)
  if(keys.length%every===0)marks.push([whole.save(),n])
  for(const p of whole.shots)covered.add(p.id)
  if(whole.waves.length)covered.add('wave')
 }
 if(whole.done)finished++
 const fleets=copy(teams);let g=duel(fleets,open,9000+z,opts)
 for(const [i,pair] of keys.entries()){
  const n=advance(g,pair)
  if((i+1)%every===0){
   const mark=marks[(i+1)/every-1]
   assert.deepEqual([parsed(g),n],[JSON.parse(mark[0]),mark[1]],'fight '+z+' step '+i)
   // Fresh fleets, as after a server restart. Kill counts must come from the save.
   g=restore(copy(teams),g.save())
  }
 }
 assert.deepEqual(parsed(g),parsed(whole));assert.equal(g.done,whole.done);assert.equal(g.winner,whole.winner)
 assert.deepEqual(g.teams.map(f=>f.map(s=>s?.build.kills)),whole.teams.map(f=>f.map(s=>s?.build.kills)))
}
assert(finished>=6,'finished '+finished);assert(replaced>5)
for(const k of ['w1','w4','w17','shard','wave'])assert(covered.has(k),k)
// Values that plain JSON loses: endless mines, an endless cloak and an active burn.
{
 const make=seq=>{const f=fleet(50000,2,true);f.cash=99999;purchase(f,0,0);for(const k of seq.split(' '))assert(changeLevel(f,0,k));return f}
 const teams=[make('w9 a1 a1 a1 a1 w8 w8 w8 w8'),make('w1')]
 const g=duel(copy(teams),[0,0],777,{rocks:0,planet:false}),[s,t]=g.ships
 Object.assign(s,{x:400,y:500,angle:0});Object.assign(t,{x:480,y:500})
 advance(g,[input(4),[]]);assert(t.burn>0)
 advance(g,[input(3),[]]);advance(g,[input(7),[]])
 assert.equal(g.shots[0].life,Infinity);assert.equal(s.cloak,Infinity)
 const text=g.save(),h=restore(copy(teams),text)
 assert.equal(h.shots[0].remaining,Infinity);assert.equal(h.ships[0].cloak,Infinity);assert(hidden(h.ships[0]))
 assert.equal(h.ships[1].burn,t.burn);assert.deepEqual(parsed(h),JSON.parse(text))
 for(let i=0;i<240;i++){advance(g,[[],[]]);advance(h,[[],[]])}
 assert.deepEqual(parsed(h),parsed(g));assert.notEqual(g.save(),text)
}
// A wave remembers which shots it has touched, and a supercharge and an armed self-destruct go on.
{
 const make=seq=>{const f=fleet(50000,2,true);f.cash=99999;purchase(f,0,0);for(const k of seq.split(' '))assert(changeLevel(f,0,k));return f}
 const teams=[make('a7 a14 a12'),make('w11 w11 w11')],g=duel(copy(teams),[0,0],777,{rocks:0,planet:false}),[s,t]=g.ships
 Object.assign(s,{x:400,y:500,angle:0});Object.assign(t,{x:550,y:500,angle:Math.PI})
 advance(g,[[],input(3)]);advance(g,[input(7),[]]);advance(g,[input(8,10),[]])
 let h=restore(copy(teams),g.save()),touched=0
 for(let i=0;i<1100&&!g.done;i++){
  const keys=[i===400||i===420?input(10):[],[]]
  for(const x of [g,h])advance(x,keys)
  touched+=g.waves.some(w=>w.intercepted?.size);h=restore(copy(teams),h.save())
  assert.deepEqual(parsed(h),parsed(g),'wave step '+i)
 }
 assert(touched>5&&s.scuttled)
}
// Restore on every step of an escape, the break for a replacement, and the last three seconds.
{
 const f=fleet(50000,2,true);f.cash=99999;for(const j of [0,1]){purchase(f,j,0);changeLevel(f,j,'w1')}
 const teams=[f,copy(f)],g=duel(copy(teams),[0,1],777,{rocks:4});let h=restore(copy(teams),g.save()),jumped=0,waited=0,after=0
 for(let i=0;i<1300&&!g.done;i++){
  if(g.need.length&&++waited>3)for(const x of [g,h])assert(x.replace(0,x.reserves(0)[0].slot))
  if(i===700)for(const x of [g,h])for(const s of x.teams[1])s.hp=0
  jumped+=g.ships[0].jump>0;after+=g.after!==null
  for(const x of [g,h]){x.step([input(9),[]]);x.events.length=0}
  h=restore(copy(teams),h.save())
  assert.deepEqual(parsed(h),parsed(g),'escape step '+i)
 }
 assert(jumped>500&&waited>3&&after>300);assert(g.done&&h.done);assert.equal(h.winner,0)
}
console.log('PASS fights restored from a save finish identically')
