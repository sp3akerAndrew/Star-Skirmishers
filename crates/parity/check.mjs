// Runs the rules in Sullivan's prototype and the Rust rules side by side and compares every number after every step.
// The two only differ in how they round sines and the like, so JavaScript borrows those functions from Rust here.
//   cargo build -p parity --release --target wasm32-unknown-unknown
//   node crates/parity/check.mjs
import {readFileSync} from 'node:fs'
const file=new URL('../../target/wasm32-unknown-unknown/release/parity.wasm',import.meta.url)
const {instance:{exports:rust}}=await WebAssembly.instantiate(readFileSync(file))
Object.assign(Math,{sin:rust.sin,cos:rust.cos,atan2:rust.atan2,asin:rust.asin,hypot:(x,y)=>Math.sqrt(x*x+y*y)})
// The rules are the part of the page's script before its first line about the screen.
const page=readFileSync(new URL('../../prototype/Star_Skirmishers.html',import.meta.url),'utf8')
const rules=page.slice(page.indexOf('const db={}'),page.indexOf('const cv=document'))+';export {fleet,buildCPU,purchase,changeLevel,commit,duel,forecast,autopilot,lists}'
const {fleet,buildCPU,purchase,changeLevel,commit,duel,forecast,autopilot,lists}=await import('data:text/javascript;base64,'+Buffer.from(rules).toString('base64'))

const all=lists.flat(),bits=ids=>[...ids||[]].reduce((m,k)=>m+2**all.indexOf(k),0)
const send=value=>{const b=new TextEncoder().encode(JSON.stringify(value));const at=rust.input(b.length);new Uint8Array(rust.memory.buffer,at,b.length).set(b)}
const bytes=r=>rust.memory.buffer.slice(Number(r&0xffffffffn),Number(r&0xffffffffn)+Number(r>>32n))
const mask=keys=>keys.reduce((m,on,k)=>on?m+2**k:m,0)
const cues=['fire','windup','full','charged','release','disrupt','uncloak','scuttle','warp','assist','shield','barrier','crack','hit','shatter','spark','detonate','blast','kill','aftermath','reload','denied']
const item=id=>id==='shard'?99:id?all.indexOf(id):-1

let names
function state(g){
  const v=[];names=[]
  const add=(where,o)=>{for(const k in o){v.push(Number(o[k])||0);names.push(where+k)}}
  add('',{time:g.time,after:g.after??-1,done:g.done,winner:g.winner,theme:g.theme,sky:g.sky,need:g.need.reduce((m,i)=>m+2**i,0),losses:g.losses.length,destroyed:g.destroyed})
  g.ships.forEach((s,i)=>{
    const {taken,dealt,far,closing,top}=g.intel[i]
    add('intel '+i+' ',{taken,dealt,far,closing,top,seen:bits(g.seen[i])})
    const {slot,hp,energy,x,y,vx,vy,angle,steerDir,steerTime,approach,locked,assist,gain,wake,thrust,hold,rest,turret,jump,ram,ramReady,guard,charge,contact,cloak,
      reveal,shield,barrierOn,spin,silent,immune,burn,rockBump,bump,flash,hiss,armed,scuttled,omni,strafe,drive,jetsOn,lockTicks,boostTicks,boost,blockFlash,breakFlash,majorFlash,trailHP,trailUntil}=s
    add('ship '+i+' ',{slot,hp,energy,x,y,vx,vy,angle,steerDir,steerTime,approach,locked,assist,gain,wake,thrust,hold,rest,turret,jump,ram,ramReady,guard,charge,contact,cloak,
      reveal,shield,barrierOn,spin,silent,immune,burn,rockBump,bump,flash,hiss,shown:bits(s.shown),killSlot:s.killSlot??-1,down:s.down,exited:s.exited,kills:s.build.kills,last:mask(s.last),
      armed,scuttled,omni,strafe,drive,jetsOn,lockTicks,boostTicks,boost,blockFlash,breakFlash,majorFlash,trailHP,trailUntil})
    add('ship '+i+' loop ',['w3','w8','w13','a3'].map(k=>s.loops?.[k]))
    const pull=s.hp>0&&s.vortex?.until>=g.time?s.vortex:{};add('ship '+i+' vortex ',{a:pull.a,d:pull.d})
    add('ship '+i+' armor ',[0,1,2,3].map(k=>s.armor[k]));add('ship '+i+' lit ',[0,1,2,3].map(k=>s.lit[k]))
    add('ship '+i+' cool ',s.gear.map(q=>s.cool[q.id]))
    const {load,v,a,r,m,hp:most,bat,regen,shield:sector,damage}=s.cfg
    add('ship '+i+' cfg ',{load,v,a,r,m,most,bat,regen,sector,damage})
    const f=forecast(s,g.bodies,g.opts.classic)
    add('ship '+i+' forecast ',{type:f?.type,time:f?.time})
  })
  const list=(name,all,pick)=>{add(name,{s:all.length});all.forEach((o,i)=>add(name+' '+i+' ',pick(o)))}
  list('body',g.bodies,o=>({type:o.type,x:o.x,y:o.y,vx:o.vx,vy:o.vy,r:o.r,hp:o.g?0:o.hp}))
  list('shot',g.shots,p=>({id:item(p.id),l:p.l,owner:p.owner,slot:p.slot??-1,x:p.x,y:p.y,vx:p.vx,vy:p.vy,r:p.r,age:p.age,life:p.life,remaining:p.remaining,
    hp:p.hp,max:p.max,dmg:p.dmg,power:p.power,guide:p.guide,charge:p.chargeFraction??-1,contact:p.contact,faded:p.faded,split:p.split,parked:p.parked,chase:p.chase}))
  list('wave',g.waves,w=>({owner:w.owner,x:w.x,y:w.y,r:w.r,max:w.max,v:w.v,dmg:w.dmg,visual:w.visual,struck:w.struck?.size,id:item(w.id)}))
  list('line',g.lines,l=>({x:l.x,y:l.y,a:l.a,d:l.d,left:l.left,width:l.width,spread:l.spread}))
  list('event',g.events,e=>({kind:cues.indexOf(e.kind),x:e.x,y:e.y,t:e.t,ship:e.ship?e.ship.team:-1,id:item(e.item),charge:e.chargeFraction??-1}))
  return v
}
function compare(g,label){
  const js=state(g),rs=new Float64Array(bytes(rust.game_state()))
  for(let i=0;i<Math.max(js.length,rs.length);i++)if(js[i]!==rs[i]&&!(js[i]===0&&rs[i]===0)){
    console.error(`${label} at step ${Math.round(g.time*120)}: ${names[i]} is ${js[i]} in JavaScript and ${rs[i]} in Rust`)
    process.exit(1)
  }
}

let seed=99,steps=0,used=new Set(),kinds=new Set(),ended=0
const rnd=n=>(seed=Math.imul(seed,1664525)+1013904223>>>0,Math.floor(seed/2**32*n))
function play({label,fleets,open,opts={},dummy=null,limit,keys}){
  const start=rnd(2**32),v={fleets,open,seed:start,opts,dummy}
  send(v);rust.game_new()
  const g=duel(structuredClone(fleets),open,start,opts)
  if(dummy!==null){g.ships[dummy].dummy=true;g.ships[dummy].moving=true}
  compare(g,label)
  for(let n=0;n<limit&&!g.done;n++){
    for(const i of [...g.need]){
      const slot=g.reserves(i)[rnd(g.reserves(i).length)].slot
      if(!g.replace(i,slot)||!rust.game_replace(i,slot))throw Error('replace')
    }
    const input=keys(g)
    g.events.length=0;g.step(input);rust.game_step(mask(input[0]),mask(input[1]))
    if(n%977===500&&!opts.practice)rust.game_reload()
    for(const e of g.events)kinds.add(e.kind)
    compare(g,label);steps++
  }
  g.seen.forEach(s=>s.forEach(k=>used.add(k)))
  if(g.done)ended++
}
const pilots=skills=>g=>skills.map((skill,i)=>{
  const js=autopilot(g,i,skill),rs=rust.game_auto(i,skill)
  if(mask(js)!==rs)throw Error(`autopilot ${i} at step ${Math.round(g.time*120)}: ${mask(js)} in JavaScript and ${rs} in Rust`)
  return js
})
function random(ships){
  const f=fleet(50000,ships,true,rnd(5)-1);f.cash=999999
  for(let i=0;i<ships;i++){
    purchase(f,i,rnd(3));changeLevel(f,i,lists[0][rnd(lists[0].length)])
    for(let n=5+rnd(30);n--;)changeLevel(f,i,all[rnd(all.length)])
  }
  commit(f);return f
}
/** Holds random keys for a while, mostly flying at the enemy. */
function mash(){
  const held=[0,1].map(()=>Array(29).fill(false))
  return ()=>held.map(k=>{
    if(!rnd(12)){const i=rnd(29);k[i]=!k[i]&&(i!==9||!rnd(6))}
    return k.slice()
  })
}

let fleets=0
for(let style=0;style<16;style++)for(let round=1;round<=5;round++)for(let skill=0;skill<3;skill++)for(let n=0;n<6;n++){
  const f=fleet(n%2?2000:400+rnd(1600),6,false,rnd(4)),seen=all.filter(()=>!rnd(5)),outranged=!rnd(2)
  f.cash=1000*round
  send({fleet:f,style,round,seen,outranged,skill})
  const rs=JSON.parse(new TextDecoder().decode(bytes(rust.cpu_fleet())))
  buildCPU(f,style,round,new Set(outranged?[...seen,'outranged']:seen),skill)
  const sorted=x=>JSON.stringify(x,(k,v)=>v&&typeof v==='object'&&!Array.isArray(v)?Object.fromEntries(Object.entries(v).filter(([,n])=>n!==0||k!=='paid').sort()):v)
  if(sorted(f)!==sorted(rs)){console.error('build differs',style,round,skill,'\n'+sorted(f),'\n'+sorted(rs));process.exit(1)}
  fleets++
}
console.log(`${fleets} computer fleets are the same`)
const scale=Number(process.argv[2]||1)
for(let z=0;z<24*scale;z++){
  const teams=[0,1].map(()=>{const f=fleet(2000,6,false,rnd(4));f.cash=1000*(1+z%5);buildCPU(f,rnd(16),1+z%5,new Set(),1);return f})
  play({label:'match '+z,fleets:teams,open:teams.map(f=>f.ships.findIndex(Boolean)),limit:14400,keys:pilots([z%3,rnd(3)])})
}
for(let z=0;z<24*scale;z++)play({label:'random fleets '+z,fleets:[random(3),random(3)],open:[0,0],limit:9600,keys:z%2?pilots([2,2]):mash()})
for(let z=0;z<12*scale;z++)play({label:'range '+z,fleets:[random(1),random(1),random(1)],open:[0,0,0],dummy:z%2?2:null,limit:4800,keys:mash(),
  opts:{practice:true,respawn:true,invincible:z%3===0,infinite:z%4===0,planet:z%5!==0,classic:z%4===1,rocks:z%7}})
console.log(`${steps} steps are the same, with ${ended} decided fights, ${used.size} items used and these events: ${[...kinds].sort().join(', ')}`)
