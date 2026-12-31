// Matched starts. A 1,000-credit grant leaves the specialist 50 credits to carry.
import assert from 'node:assert/strict'
import {fleet,purchase,changeLevel,commit,valid} from '../src/fleet.mjs'
import {duel} from '../src/combat.mjs'
import {autopilot} from '../src/cpu.mjs'
function squad(fac,pair,gun){
 const f=fleet(2000,6,false,fac);f.cash=1000
 const plans=pair?[['w6','w14','s6'],['w3','w1']]:[[gun,gun,gun,'s1']]
 plans.forEach((plan,i)=>{assert(purchase(f,i,pair?2:0));for(const k of plan)assert(changeLevel(f,i,k))})
 assert.equal(valid(f),'');commit(f);return f
}
for(const gun of ['w1','w2','w3','w6','w14']){
let pairs=0,singles=0,draws=0,timeouts=0
console.log('seed faction pairSide winner seconds firstLoss pairHp soloHp pairReserves soloReserves pairMaxUnanswered soloMaxUnanswered')
for(let fac=0;fac<4;fac++)for(let seed=100;seed<104;seed++)for(const side of [0,1]){
 const g=duel([squad(fac,!side,gun),squad(fac,!!side,gun)],[0,0],seed,{moon:seed===102})
 const streak=[0,0],max=[0,0]
 while(g.time<360&&!g.done){
  for(const i of [...g.need])assert(g.replace(i,g.reserves(i)[0].slot))
  const old=g.intel.map(a=>a.dealt)
  g.step([autopilot(g,0),autopilot(g,1)]);g.events.length=0
  const delta=g.intel.map((a,i)=>a.dealt-old[i])
  for(let i=0;i<2;i++){
    streak[i]=delta[1-i]>0?delta[i]:streak[i]+delta[i]
    max[i]=Math.max(max[i],streak[i])
  }
 }
 const hp=i=>g.teams[i].reduce((n,b)=>n+Math.max(0,b?.hp||0),0)
 const order=[side,1-side]
 if(!g.done)timeouts++;else if(g.winner<0)draws++;else if(g.winner===side)pairs++;else singles++
 console.log(seed,fac,side,g.done?g.winner:'limit',g.time.toFixed(2),g.losses[0]?.at.toFixed(2),...order.map(i=>hp(i).toFixed(1)),...order.map(i=>g.reserves(i).length),...order.map(i=>max[i].toFixed(1)))
}
console.log({gun,pairs,singles,draws,timeouts})
}
