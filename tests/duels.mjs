import {fleet,buildCPU,valid,investment} from '../src/fleet.mjs'
import {duel} from '../src/combat.mjs'
import {autopilot} from '../src/cpu.mjs'
import assert from 'node:assert/strict'
let won=[0,0],draw=0,limit=0
for(let z=0;z<32;z++){
 const pair=[z%4,(z>>2)%4],seed=4321+z%16
 const styles=[z%12,(z*7+5)%12]
 if(z>=16)styles.reverse()
 const teams=styles.map((n,j)=>{const f=fleet(2000,6,false,pair[j]);f.cash=1000;buildCPU(f,n,1,new Set());assert.equal(valid(f),'');assert(f.cash>=0);return f})
 const g=duel(teams,[0,0],seed,{moon:z%2===0})
 while(g.time<360&&!g.done){
  for(const i of [...g.need])assert(g.replace(i,g.reserves(i)[0].slot))
  g.step([autopilot(g,0),autopilot(g,1)]);g.events.length=0
  for(const s of g.ships)assert(Number.isFinite(s.x+s.y+s.hp+s.energy))
 }
 if(!g.done)limit++;else if(g.winner===-1)draw++;else won[g.winner]++
 console.log(z,pair.join('-'),styles.join('-'),g.time.toFixed(2),g.done?g.winner:'timeout')
}
console.log({won,draw,limit})
