import assert from 'node:assert/strict'
import {hullOrder,hulls,db,lists,spec,factions} from '../src/catalog.mjs'
import {fleet,purchase,changeLevel,commit,investment,sell,gift,price,stats,valid,refund,buildCPU,income,reason,result} from '../src/fleet.mjs'
import {duel,forecast,frame,hidden,touches,pilot,dt,W,ramDamage,activeMines} from '../src/combat.mjs'
import {autopilot} from '../src/cpu.mjs'
const eq=assert.deepEqual,near=(x,y,tol=1e-6)=>assert(Math.abs(x-y)<tol,x+' vs '+y)
function make(seq='',id=0,fac=-1,n=1){
 const f=fleet(50000,Math.max(n,2),true,fac);f.cash=999999
 for(let j=0;j<n;j++){
  assert(purchase(f,j,id))
  for(const k of seq.split(' ').filter(Boolean))assert(changeLevel(f,j,k),k)
 }
 return f
}
function run(A='',B='',opts={}){
 const g=duel([A,B].map(t=>typeof t==='string'?make(t):t),[0,0],777,{rocks:0,planet:false,...opts})
 for(const [i,s] of g.ships.entries())Object.assign(s,{x:400+i*300,y:510,vx:0,vy:0,angle:Math.PI*i})
 return g
}
const input=(...ks)=>{const a=[];for(const k of ks)a[k]=true;return a}
function step(g,n=1,a=[],b=[]){for(let j=0;j<n;j++)g.step([a,b])}
eq(lists.map(l=>l.length),[15,9,7]);eq(hullOrder.map(i=>hulls[i].name),['INTERCEPTOR','SHUTTLE','STATION'])
for(const k of lists.flat()){
 const f=make(),b=f.ships[0]
 for(let l=1;l<=4;l++){assert(changeLevel(f,0,k));eq(price(b,k,l),100*l);eq(db[k].levels.length,4)}
 assert(!changeLevel(f,0,k));eq(investment(b),1250);eq(refund(b),1250);commit(f)
 for(let l=4;l>=1;l--){const cash=f.cash;assert(changeLevel(f,0,k,false));eq(f.cash-cash,l*50)}
 eq(refund(b),125)
}
for(const id of hullOrder)for(let fac=0;fac<4;fac++){
 const f=make('',id,fac),b=f.ships[0],k=factions[fac].free,c=stats(b)
 eq(gift(b),k);eq(b.levels[k],1);eq(investment(b),250);assert(!changeLevel(f,0,k,false))
 if(fac===0){eq(c.shield,3);eq(c.damage,.95)}
 if(fac===1){eq(c.hp,[100,180,140][id]);assert(changeLevel(f,0,'a8'));eq(investment(b),350);commit(f);eq(refund(b),175);near(c.r,hulls[id].r*.95*.99)}
 if(fac===2){near(c.hp,.95*[80,160,120][id]);near(c.a,hulls[id].a*1.15)}
 if(fac===3){eq(c.bat,c.base+20);near(c.v,hulls[id].v*.95*.994)}
 const before=f.cash;assert(changeLevel(f,0,k));eq(f.cash,before-200)
}
{
 const b=stats(make('s4 s4 s4 s4 a1').ships[0]);eq(b.load,30);near(b.v,81.9);near(b.a,85);near(b.r,37.6)
 const f=make('w1 w1 w1 w2 w2 w2 a1 a1 a3 a8',1,1);eq(investment(f.ships[0]),1950)
 f.cap=2000;assert(!changeLevel(f,0,'w2'));f.free=false;assert(reason(f,0,'a11'))
 const max=make('w1 w1 w1 w1 w2 w2 w2 s2');max.cap=2000;eq(investment(max.ships[0]),1950);assert(!changeLevel(max,0,'s3'))
 const pd=make('a16');assert(valid(pd));assert(changeLevel(pd,0,'w1'));eq(valid(pd),'')
 eq([[],[1],[1,1],[0,1],[-1],[1,-1],[-1,1]].map(r=>income(r,1)),[1000,1100,1050,1200,1000,1000,1100])
 eq(result([-1,0,-1,1,0,0]),result([0,1,0,0]))
}
for(const n of [6,10]){
 const f=fleet(400,n,false,3);f.cash=400*n;buildCPU(f,6,5,new Set(['outranged']))
 assert(f.ships[n-1]);eq(valid(f),'');assert(f.ships.every(b=>investment(b)<=400))
}
for(const [id,x,y] of [[0,-2.5,-18.5],[2,-15.5,-.5]])for(const a of [0,Math.PI/4,-Math.PI/2]){
 const s=pilot(make('',id).ships[0],0);s.angle=a
 assert(touches(s,-y*Math.cos(a)-x*Math.sin(a),-y*Math.sin(a)+x*Math.cos(a),2))
}
for(let l=1;l<=4;l++){
 const g=run('a11 '.repeat(l)),s=g.ships[0],ticks=[0,240,300,420,420][l]
 step(g,ticks,input(7));eq(s.shield,l);near(s.energy,0);step(g,1,input(7));eq(s.shield,0)
 for(let skill=0;skill<3;skill++){
  const a=run('a1 '.repeat(l),'w1 a3'),b=run('a1 '.repeat(l),'w1 a3')
  Object.assign(b.ships[0],{x:1100,y:1024,vx:35})
  for(let j=0;j<540;j++){
   for(const g of [a,b]){step(g,1,j?[]:input(7));assert(hidden(g.ships[0]))}
   const u=autopilot(a,1,skill),v=autopilot(b,1,skill)
   eq(u,v)
  }
  step(a,61);eq(hidden(a.ships[0]),l>1)
  step(a,480);eq(hidden(a.ships[0]),l>2)
 }
}
{
 const g=run(make('w1',0,0),'s7');step(g,1,input(3));near(g.shots[0].dmg,17.1)
 step(g,110);near(g.ships[1].hp,80-8.55);eq(g.ships[1].armor.reduce((x,y)=>x+y),5)
}
{
 const g=run('w1','a16');step(g,1,input(3));step(g,62);step(g,1,[],input(7));eq(g.shots.length,0);eq(g.ships[1].hp,80)
 const d=run('a8','w14');step(d,1,input(7));step(d,85);const s=d.ships[1]
 assert(s.spin>5.7&&s.immune>10.7);step(d,1,[],input(0,3));assert(s.thrust&&d.shots.some(p=>p.owner===1))
}
for(const k of ['w1','w11','w4','w9']){
 const g=run(k),[s,t]=g.ships;t.x=1700;step(g,1,input(3))
 const p=g.shots[0];Object.assign(p,{x:s.x,y:s.y,vx:0,vy:0})
 step(g,1);step(g,1,input(3));step(g,60)
 eq(s.hp,80)
}
{
 const g=run('w14','a11 a11 a11 a11');step(g,1,input(3));step(g,110,[],input(7))
 eq(g.ships[1].hp,80);assert(g.ships[0].hp<80)
 const h=run('w9 w9 w9 w9'),s=h.ships[0],t=h.ships[1];step(h,1,input(3))
 const p=h.shots[0];t.x=p.x+178;step(h,12);assert(p.chase);t.cloak=5;step(h);eq(p.vx,0);eq(p.vy,0)
 t.cloak=0;for(let j=0;j<450;j++){t.x=p.x+160;step(h);assert(frame(p.anchor,p).d<=250.00001)}
 assert(p.parked)
}
{
 const f=make('w9 w9 w9',0,-1);purchase(f,1,0);changeLevel(f,1,'w9')
 const g=run(f);g.ships[1].x=1800
 for(let i=0;i<11;i++){const a=g.ships[0];a.energy=80;a.cool.w9=0;step(g,1,input(3))}
 eq(g.shots.length,10);g.ships[0].hp=0;step(g,361);assert(g.replace(0,1))
 step(g,1,input(3));eq(g.shots.length,10);eq(g.ships[0].energy,80)
 g.shots.length=7;step(g,1,input(3));eq(g.shots.length,7);eq(g.ships[0].energy,60)
}
{
 const g=run('w1','w14'),[a,b]=g.ships;step(g,1,input(3));a.hp=0;b.hp=10;step(g);eq(g.after,360)
 step(g,359,input(3));assert(!g.done&&b.down);step(g);assert(g.done);eq(g.winner,-1);eq(g.losses.length,2)
 eq(g.events.filter(e=>e.kind==='kill').length,2);eq(g.events.filter(e=>e.kind==='aftermath').length,1)
 eq([a.build.kills,b.build.kills],[1,1]);const time=g.time;step(g,100);eq(g.time,time)
}
for(const late of [false,true]){
 const g=run('w1','w1');g.ships[0].hp=0;step(g,360);eq(g.after,1)
 const s=g.ships[1];s.hp=5;g.shots.push({x:s.x-(late?70:0),y:s.y,vx:400,vy:0,id:'w1',owner:0,hp:1,max:1,life:3,age:0,remaining:140,r:4,dmg:15})
 step(g,30);eq(g.winner,late?1:-1);assert(g.done)
}
{
 const g=run(make('w1',0,-1,2));step(g,599,input(9));eq(g.need,[]);step(g);eq(g.need,[0]);eq(g.after,null);assert(g.replace(0,1));eq(g.losses.length,0)
 const h=run(make('w1',0,-1,2),make('w1',0,-1,2));step(h,300,input(9));h.ships[1].hp=0;step(h,361)
 eq(h.need,[0,1]);assert(h.ships[0].exited);eq(h.losses.length,1)
}
for(const moon of [false,true]){
 const g=run('','',{planet:true,moon}),a=g.ships[0],b=g.bodies[+moon]
 Object.assign(a,{x:b.x-200,y:b.y,vx:220})
 if(moon)Object.assign(a,{x:b.x+(b.x>1500?120:-120),vx:b.x>1500?-200:200,vy:b.vy})
 const p=forecast(a,g.bodies);assert(p);eq(p.type,moon?7:6)
 while(a.hp===80&&g.time<3)step(g)
 near(g.time,p.time,.05)
}
// New in 1.13
{
 // Three taps on self-destruct. The blast reaches the enemy, nobody gets a kill, and a jump disarms it.
 const g=run('a12','w1'),[s,t]=g.ships;t.x=s.x+150
 for(let n=1;n<=3;n++){step(g,1,input(7));step(g);if(n<3)eq(s.armed,n)}
 assert(s.scuttled);eq(s.hp,0);assert(t.hp<80);eq(t.build.kills,0);eq(g.after,359)
 const h=run(make('a12',0,-1,2),'w1'),p=h.ships[0];step(h,1,input(7));eq(p.armed,1);step(h,60,input(9));eq(p.armed,0)
}
{
 // Omni thrusters move the ship sideways without turning it and use energy.
 const g=run('a13 a13'),s=g.ships[0],angle=s.angle;step(g,60,input(7,2))
 eq(s.angle,angle);assert(s.vy>10&&Math.abs(s.vx)<1e-6&&s.omni&&s.energy<80);step(g,1,input(7,11));assert(s.drive===-1&&s.vx<0)
}
{
 // Supercharge: seven seconds without power, then 25 percent more for a minute.
 const g=run('a14'),s=g.ships[0];step(g,1,input(7));eq(s.lockTicks,840);step(g,839);eq(s.energy,0);assert(s.lockTicks)
 step(g,121);assert(s.boost===25&&s.boostTicks>7000);near(s.energy,stats(s.build).regen*1.25,.2)
}
{
 // The howitzer pushes its own ship back.
 const g=run('w17'),s=g.ships[0];step(g,1,input(3));assert(s.vx<-50);eq(g.shots[0].id,'w17')
 // Fusion bolts burn through light rounds.
 const h=run('w2','w14');step(h,1,input(3),input(3));step(h,14);const bolt=h.shots.find(p=>p.id==='w2'),fired=h.shots.length;assert(bolt)
 for(let j=0;j<40&&!h.ships[1].down&&h.shots.includes(bolt);j++)step(h);assert(h.ships[1].hp<=80-33+1e-6,'bolt '+fired)
 // The repulsor breaks rocks and halves fresh plasma once per wave.
 const r=run('a7','w11 w11 w11'),[a,b]=r.ships;b.x=a.x+150
 r.bodies.push({x:a.x,y:a.y+60,type:8,hp:24,r:9,g:0,vx:0,vy:0});step(r,1,[],input(3))
 const p=r.shots[0],dmg=p.dmg;step(r,1,input(7));for(let j=0;j<60&&!p.faded;j++)step(r);assert(p.faded&&!p.dead);eq(p.dmg,dmg/2);step(r,60);eq(r.bodies.length,0)
}
{
 // A ram needs the attacker's own speed.
 const q=pilot(make('w15').ships[0],0).gear[0];eq(ramDamage(q,0,300),2);near(ramDamage(q,200),24+200*.09)
 near(W,3000*Math.sqrt(1.1305))
}
console.log('PASS economy, factions, hulls, concealment, shields, damage, mines, jumps, aftermath and forecasts')
