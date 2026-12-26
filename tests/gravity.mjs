import assert from 'node:assert/strict'
import {fleet,purchase} from '../src/fleet.mjs'
import {duel,dist,frame,speed} from '../src/combat.mjs'
import {hulls,hullOrder} from '../src/catalog.mjs'
function fly(id,classic,throttle,practice,start=0){
 const f=fleet();f.cash=1000;purchase(f,0,id)
 const g=duel([f,f],[0,0],322,{classic,practice,rocks:0,moon:false})
 g.time=start
 const [s,t]=g.ships
 Object.assign(t,{x:300,y:270,vx:0,vy:0,dummy:true})
 Object.assign(s,{x:1120,y:775,angle:0,vx:160,vy:0})
 let low=Infinity,peak=0,wake=false
 for(let i=0;i<1320;i++){
  g.step([[throttle==='held'||throttle==='timed'&&i>=96&&i<208],[]])
  const d=frame(s,g.bodies[0]).d
  low=Math.min(low,d);peak=Math.max(peak,dist(s.vx,s.vy));wake||=s.wake>0
  if(i>240&&d>650)break
 }
 return [speed(s),low,peak,dist(s.vx,s.vy),s.cfg.hp-s.hp,+wake]
}
console.log('hull mode throttle engine closest peak exitSpeed damage wake')
for(const id of hullOrder)for(const classic of [true,false])for(const mode of ['coast','held','timed']){
 const data=fly(id,classic,mode,false)
 assert.deepEqual(data,fly(id,classic,mode,true))
 assert.deepEqual(data,fly(id,classic,mode,false,152))
 console.log(hulls[id].name,classic?'global':'local',mode,...data.map(n=>+n.toFixed(1)))
}
