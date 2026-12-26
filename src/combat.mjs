import {db,hulls,spec} from './catalog.mjs'
import {stats} from './fleet.mjs'
// World coordinates, times in seconds. No DOM or wall clock in the simulation.
export const PI=Math.PI, TAU=2*PI, W=3000,H=1930,dt=1/120
export const wrap=(a,n)=>a-n*Math.floor(a/n)
export const diff=(a,n)=>wrap(a+n/2,n)-n/2
export const clamp=(x,min,max)=>Math.max(min,Math.min(max,x))
export const dist=(x,y)=>Math.hypot(x,y)
export const frame=(a,b)=>{const x=diff(b.x-a.x,W),y=diff(b.y-a.y,H);return {x,y,d:dist(x,y),a:Math.atan2(y,x)}}
export const arena={rocks:8,spacing:1000,rockClearance:230}

export function local(s,x,y){
  const co=Math.cos(s.angle),si=Math.sin(s.angle)
  return {x:y*co-x*si,y:-x*co-y*si}
}

export function touches(s,x,y,r){
  let p=s.cfg.poly,point=local(s,x,y),inside=false
  for(let i=0;i<p.length;i++){
    const [a,b]=p[i],[e,f]=p[(i+1)%p.length],u=e-a,v=f-b,X=point.x-a,Y=point.y-b
    if((b>point.y)!==(f>point.y)&&X<u*Y/v)inside=!inside
    const t=clamp((X*u+Y*v)/(u*u+v*v),0,1)
    if((X-t*u)**2+(Y-t*v)**2<=r*r)return true
  }
  return inside
}

export function zone(s,angle){
  const d=wrap(angle-s.angle,TAU)
  if(s.id===0)return d<PI?0:1
  if(s.id===1)return Math.floor(d/(PI/2))%4
  return d<1.95?0:d<TAU-1.95?1:2
}
export const speed=(s)=>3.25*s.cfg.v*(s.cloak?.8:1)
export const turn=(s)=>s.cfg.r*.06
// Short taps aim precisely. Only a sustained press reaches full angular speed.

function steer(s,direction){
  if(direction!==s.steerDir){s.steerDir=direction;s.steerTime=0}
  if(!direction)return
  const t=Math.min(1,(s.steerTime+dt/2)/.28)
  const ease=t*t*(3-2*t)
  const initial=[40,42,41][s.id]/hulls[s.id].r
  s.angle=wrap(s.angle+direction*turn(s)*dt*(initial+(1-initial)*ease),TAU)
  s.steerTime+=dt
}

export function pilot(b,team,slot=0){
  const cfg=stats(b),id=b.id
  const gear=[...b.w.map((k,i)=>({...spec(k,b.levels[k],cfg.base),key:i<4?i+3:i+7})),...b.a.map((k,i)=>({...spec(k,b.levels[k],cfg.base),key:i<2?i+7:i===2?10:i+18}))]
  return {hold:0,rest:0,turret:0,cfg,id,team,slot,gear,build:b,armor:Array(cfg.sectors).fill(cfg.shield),lit:Array(cfg.sectors).fill(0),hp:cfg.hp,energy:cfg.bat,
    x:0,y:0,vx:0,vy:0,angle:0,steerDir:0,steerTime:0,rockBump:0,approach:false,locked:false,assist:0,gain:0,wake:0,thrust:false,bump:0,flash:0,
    cool:{},last:[],jump:0,ram:0,guard:0,charge:0,contact:0,cloak:0,reveal:0,shield:0,spin:0,silent:0,immune:0,burn:0,hot:false}
}

function move(o){
  o.x=wrap(o.x+o.vx*dt,W);o.y=wrap(o.y+o.vy*dt,H)
}

function repel(s,other,c){
  let {x,y,d}=frame(other,s);x/=d||1;y/=d||1
  let v=(s.vx-other.vx)*x+(s.vy-other.vy)*y
  if(v<0){
    s.vx-=c*v*x;s.vy-=c*v*y
    if(other.team!==undefined){
      other.vx+=c*v*x*s.cfg.m/other.cfg.m;other.vy+=c*v*y*s.cfg.m/other.cfg.m
    }}
  return Math.max(0,-v)
}
// The stationary planet would take back all the speed gained on approach.
// Convert a clean, sideways pass into a short, bounded push along the flight path.
export const flyby={outer:300,reset:355,inner:135,duration:.68}

function planetaryFlight(s,x,y,d,dtGravity){
  const nx=x/d,ny=y/d,v=dist(s.vx,s.vy)
  const closing=s.vx*nx+s.vy*ny,across=Math.abs(s.vx*ny-s.vy*nx)
  const depth=clamp((flyby.outer-d)/(flyby.outer-flyby.inner),0,1)
  if(d>flyby.reset){s.locked=false;s.approach=false}
  if(!s.locked&&d<flyby.outer&&closing>12)s.approach=true
  // A shallow approach turns into a stronger arc. Near-radial dives remain dangerous.
  const curve=depth*depth*(3-2*depth)
  const pull=dtGravity*(1+.8*curve*clamp((v-150)/140,0,1))
  s.vx+=nx*pull;s.vy+=ny*pull
  if(s.approach&&!s.locked&&depth>.02&&v<assistLimit(s)&&across>48&&across>.9*v&&closing<=0){
    // Charge only once, close to the tangent, then let the ship coast.
    s.locked=true;s.assist=flyby.duration
    s.gain=Math.sqrt(depth)*(s.thrust?116:78)
    s.wake=1.1
    return true
  }
  return false
}

function gravityStep(b,d,step,classic=false){
  const outer=b.type===6?650:350
  const t=classic?1:clamp((outer-d)/(outer*.45),0,1)
  return t*t*(3-2*t)*b.g*step/(d*d+b.r*b.r*1.5)
}
function wellLimit(s,bodies){
 const p=bodies[0]
 if(p?.type!==6)return speed(s)
 const t=clamp((355-frame(s,p).d)/205,0,1)
 return speed(s)+(assistLimit(s)-speed(s))*t
}
// Ballistic forecast samples the same gravity, boost and rotating moon as flight.
// No control inputs, enemy fire, tractor or collisions with minor bodies are assumed.
export function forecast(ship,bodies,classic=false){
 const heavy=bodies.filter(b=>b.g).map(b=>({...b})),p=heavy[0]
 if(!p||ship.hp<=0||ship.exited)return null
 const s={...ship},step=1/60
 const moon=heavy[1],a=moon?Math.atan2(moon.y-p.y,moon.x-p.x):0
 for(let j=0;j<=150;j++){
   const time=j*step
   if(moon){const ang=a+time*moon.spin;moon.x=p.x+188*Math.cos(ang);moon.y=p.y+188*Math.sin(ang)}
   for(const b of heavy){
     const {x,y,d}=frame(s,b)
     if(d<=b.r+38&&touches(s,x,y,b.r))return {type:b.type,time}
     const pull=gravityStep(b,d,step,classic)
     if(b===p){planetaryFlight(s,x,y,d,pull);carry(s,step)}
     else {s.vx+=pull*x/d;s.vy+=pull*y/d}
   }
   s.x=wrap(s.x+s.vx*step,W);s.y=wrap(s.y+s.vy*step,H)
 }
 return null
}
function assistLimit(s){return Math.min(405,speed(s)+185)}

function carry(s,step=dt){
  s.wake=Math.max(0,s.wake-step)
  if(s.assist<=0)return
  const elapsed=1-s.assist/flyby.duration,h=Math.min(step,s.assist)
  const dv=s.gain*h/flyby.duration*(1-Math.cos(TAU*(elapsed+h/(2*flyby.duration))))
  const v=dist(s.vx,s.vy)
  const cap=assistLimit(s)
  if(v>0&&v<cap){
    const scale=Math.min(v+dv,cap)/v
    s.vx*=scale;s.vy*=scale
  }
  s.assist-=h
}

// Saves are text. JSON alone would turn Infinity into null and -0 into 0.
const packValue=(k,v)=>v===Infinity?'Infinity':Object.is(v,-0)?'-0':v
const unpackValue=(k,v)=>v==='Infinity'?Infinity:v==='-0'?-0:v
// Rebuilt from the fleets, or owned by the CPU pilot or the display, so never saved.
const derived=new Set(['cfg','gear','build','brain','tactic','warning','id','team','slot'])
// Pass the fleets as they stood when the duel began, with the text from game.save().
export function restore(fleets,text){
  const saved=JSON.parse(text,unpackValue)
  return duel(fleets,saved.open,saved.start,saved.opts,saved)
}

export function duel(fleets,open,seed,opts={},saved=null){
  const start=seed,lead=[...open]
  let rnd=()=>((seed=Math.imul(seed,1664525)+1013904223>>>0)/4294967296)
  const teams=fleets.map((f,i)=>f.ships.map((b,j)=>b&&pilot(b,i,j)))
  const ships=teams.map((f,i)=>f[open[i]]),planet={x:W/2,y:H/2,r:74,vx:0,vy:0,g:1210000,type:6}
  let orbital=opts.planet!==false&&(opts.moon??(rnd()<.25)),spin=(rnd()>.5?1:-1)*.27
  // Rejection sample on the torus. Limit disparities in access to the gravity well.
  const spot=()=>({x:rnd()*W,y:rnd()*H})
  const clear=p=>opts.planet===false||frame(planet,p).d>=500&&frame(planet,p).d<1320
  for(let i=0;i<ships.length;i++){
    const s=ships[i],a=rnd()*TAU
    let p,n=0
    do{
      p=spot();n++
    }while(!clear(p)||i===1&&(frame(ships[0],p).d<1000||frame(ships[0],p).d>1400||
      Math.abs(frame(planet,p).d-frame(planet,ships[0]).d)>210&&n<600)||
      i>1&&(frame(ships[0],p).d<450||ships.slice(1,i).some(t=>frame(t,p).d<(n<500?160:80))))
    Object.assign(s,p,{angle:rnd()*TAU,vx:32*Math.cos(a),vy:32*Math.sin(a)})
  }
  const moon={x:0,y:0,vx:0,vy:0,r:22,g:105000,type:7}
  let moonAngle=rnd()*TAU;moon.spin=spin
  function orbit(time){
    const a=moonAngle+time*spin
    moon.x=planet.x+Math.cos(a)*188;moon.y=planet.y+Math.sin(a)*188
    moon.vx=-Math.sin(a)*188*spin;moon.vy=Math.cos(a)*188*spin
  }
  const bodies=opts.planet===false?[]:[planet]
  if(orbital){orbit(0);bodies.push(moon)}
  for(let i=0;i<(opts.rocks??arena.rocks);){
    const x=rnd()*W,y=rnd()*H,r=7+rnd()*10
    const size=r<10?0:r<14?1:2
    const rock={x,y,r,type:7+size,hp:[12,24,48][size],g:0,vx:rnd()*36-18,vy:rnd()*36-18}
    if(ships.some(s=>frame(s,rock).d<arena.rockClearance))continue
    if(bodies.some(b=>frame(b,rock).d<b.r+rock.r+60))continue
    bodies.push(rock);i++
  }
  const shots =[],events =[]
  const lines=[],waves=[],seen=ships.map(()=>new Set())
  const game={opts,after:null,losses:[],intel:ships.map(()=>({taken:0,dealt:0,far:0,closing:0,top:0})),theme:Math.floor(rnd()*5),sky:rnd()<.28?1+Math.floor(rnd()*4):0,teams,ships,bodies,shots,events,lines,waves,seen,time:0,done:false,winner:-1,need:[],step,replace,reserves,hit}
  const hostile=(i,j)=>i===0?j!==0:j===0
  const empty={x:-100,y:-100,angle:0,vx:0,vy:0,cloak:10,reveal:0,ghost:true,hp:100,cfg:{m:1},armor:[],lit:[]}
  function nearest(p,owner,arc=false){
    if(!opts.practice){const t=ships[1-owner];return t.hp>0&&!t.exited?t:empty}
    let best=Infinity,target=empty
    for(const o of ships)if(o.hp>0&&hostile(owner,o.team)){
      const r=frame(p,o)
      const score=r.d+(arc?Math.abs(diff(p.angle-r.a,TAU))*360:0)+(hidden(o)?3000:0)
      if(score<best){best=score;target=o}
    }
    return target
  }
  function effect(kind,s,t=0){events.push({kind,x:s.x,y:s.y,t,ship:s.cfg?s:null})}
  function reserves(i){return teams[i].filter(s=>s&&s.hp>0&&s!==ships[i])}
  function replace(i,slot){
    const s=teams[i][slot]
    if(!game.need.includes(i)||!reserves(i).includes(s))return false
    const t=ships[1-i]
    let best=-Infinity,start
    for(let j=0;j<96;j++){
      const a=rnd()*TAU,d=775+rnd()*260
      const pt=hidden(t)?spot():{x:wrap(t.x+Math.cos(a)*d,W),y:wrap(t.y+Math.sin(a)*d,H)};if(frame(t,pt).d<500)continue
      const clear=Math.min(...bodies.map(o=>frame(pt,o).d-(o.g?300:70)),...shots.map(o=>frame(pt,o).d-155))
      if(clear>best){start=pt;best=clear}
    }
    Object.assign(s,start,{vx:0,vy:0,thrust:false,steerTime:0,jump:0,shield:0,cloak:0,charge:0,approach:false,locked:false,assist:0,wake:0,last:[],ram:0,guard:0})
    s.brain=null;t.brain=null;s.hold=0;s.barrierOn=false;s.exited=false;s.angle=hidden(t)?rnd()*TAU:frame(s,t).a;ships[i]=s
    game.need=game.need.filter(k=>k!==i)
    return true
  }
  function hit(s,p,amount,continuous=false,pierce=false){
    if((p.owner??p.team)!=null&&!hostile(p.owner??p.team,s.team))return
    const k=zone(s,frame(s,p).a)
    if(s.ghost||s.hp<=0||s.exited)return
    s.reveal=.36
    if(s.shield){s.lit[k]=.15;return}
    if(s.guard>0)amount*=.25
    const protectedHit=!pierce&&s.armor[k]>0
    if(protectedHit){
      const absorbed=continuous?Math.min(s.armor[k]*10,amount):amount
      s.armor[k]=Math.max(0,s.armor[k]-(continuous?absorbed/10:1))
      if(s.armor[k]<1e-7)s.armor[k]=0
      amount-=absorbed*.5
      s.lit[k]=.25
    }else s.flash=.085
    if(!s.invincible){
      s.hp-=amount
      const src=p.owner??p.team
      if(src!=null&&hostile(src,s.team)){
        s.killer=src;s.killSlot=p.slot
        game.intel[s.team].taken+=amount;game.intel[src].dealt+=amount
        if(!hidden(ships[src])&&frame(s,ships[src]).d>500)game.intel[s.team].far+=amount
      }
    }
    if(!continuous||s.hiss<=0||!s.hiss){
      effect(protectedHit?(s.armor[k]?'shield':'crack'):'hit',continuous?s:p,s.team);s.hiss=.15
    }
  }
  function rockHit(o,dmg){
    if(o.g)return
    o.hp-=dmg
    if(o.hp<=0){bodies.splice(bodies.indexOf(o),1);effect('shatter',o)}
  }
  function trace(s,a,d,color,width=1){
    lines.push({x:s.x,y:s.y,a,d,color,width,left:.075,owner:s.team})
  }
  function spawn(s,q,a=s.angle,offset=0,extra={}){
    const co=Math.cos(a),si=Math.sin(a),m=(a===s.angle?s.cfg?.h/2:undefined)||23
    const p={x:s.x+co*(m+3)-si*offset,y:s.y+si*(m+3)+co*offset,
      vx:q.v*co+s.vx*q.inherit,vy:q.v*si+s.vy*q.inherit,owner:s.team,slot:s.slot,id:q.id,l:q.l,r:q.z,age:0,remaining:q.r,
      hp:q.h,max:q.h,dmg:q.d,guide:q.g,life:q.life||5,...extra}
    p.power=q.id[0]==='w'?s.cfg.damage:1;p.dmg*=p.power;shots.push(p);return p
  }
  function burst(p){
    if(p.dead)return
    p.dead=true;effect('boom',p)
    const sub=p.split,n=sub?3:p.l>=3?12:8
    for(let i=0;i<n;i++){
      const a=sub?Math.atan2(p.vy,p.vx)+(i-1)*.38:TAU*i/n
      const v=sub?420:p.l>=3?385:290
      shots.push({...p,id:'shard',vx:v*Math.cos(a),vy:v*Math.sin(a),life:2,age:0,r:2,remaining:sub?140:p.l>=3?280:p.l>=2?220:180,
        dmg:(sub?5:7)*(p.power??1),hp:1,max:1,dead:false,split:!sub&&p.l>=4&&i%3===0})
    }
  }
  function explode(p){
    if(p.dead)return
    p.dead=true;effect('boom',p)
    const rad=p.l>=2?110:80
    waves.push({x:p.x,y:p.y,r:0,max:rad,v:520,visual:true,owner:p.owner})
    for(const t of ships)if(hostile(p.owner,t.team)&&t.hp>0&&!t.exited&&frame(p,t).d<rad)hit(t,p,p.dmg)
  }
  function destroy(p){if(p.id==='w9')explode(p);else {p.dead=true;effect('spark',p)}}
  function pay(s,n){if(s.energy+1e-7<n)return false;s.energy=Math.max(0,s.energy-n);return true}
  function tickPilot(s,input){
    s.shield=0;s.hot=false
    for(const k of ['rockBump','flash','bump','guard','ram','spin','silent','immune','burn','reveal','hiss'])s[k]=Math.max(0,(s[k]||0)-dt)
    for(let k in s.cool)s.cool[k]=Math.max(0,s.cool[k]-dt)
    for(let k=0;k<s.lit.length;k++)s.lit[k]=Math.max(0,s.lit[k]-dt)
    s.hold=input[9]&&!s.jump&&reserves(s.team).length?s.hold+dt:0
    if(s.hold>=.4-1e-8){
      s.jump=4.6+dt;s.cloak=0;s.charge=0;s.guard=0;s.ram=0;s.contact=0;effect('warp',s)
    }
    if(s.jump){s.barrierOn=false;s.jump=Math.max(1e-8,s.jump-dt);return}
    const barrier=s.gear.find(q=>q.id==='a11')
    if(barrier&&input[barrier.key]&&!s.cool.a11){
      if(pay(s,(s.barrierOn?0:barrier.e)+barrier.drain*dt)){
        s.shield=barrier.l;(s.shown??=new Set()).add('a11')
      }
    }
    if(s.barrierOn&&!s.shield)s.cool.a11=.75
    s.barrierOn=!!s.shield
    const cloak=s.gear.find(q=>q.id==='a1')
    if(cloak&&input[cloak.key]&&!s.last[cloak.key]&&!s.cool.a1){
      s.cloak=s.cloak?0:pay(s,cloak.e)?cloak.duration:0;s.cool.a1=.45
      if(s.cloak)(s.shown??=new Set()).add('a1')
    }
    if(s.cloak)s.cloak=pay(s,6*dt)?Math.max(0,s.cloak-dt):0
    s.rest=Math.max(0,s.rest-dt)
    if(!s.rest&&!s.shield&&!s.cloak&&s.charge<1)s.energy=Math.min(s.cfg.bat,s.energy+dt*s.cfg.regen)
  }
  function beam(s,t,q){
    const rel=frame(s,t),auto=q.id==='w3',fire=q.id==='w8',angle=auto?rel.a:s.angle
    let reach=q.r
    const along=o=>{const b=frame(s,o);return [b.d*Math.cos(b.a-angle),b.d*Math.sin(b.a-angle)]}
    let block=null
    for(const b of bodies){
      const [u,v]=along(b)
      if(u>0&&Math.abs(v)<b.r&&u-Math.sqrt(b.r*b.r-v*v)<reach){reach=Math.max(0,u-Math.sqrt(b.r*b.r-v*v));block=b}
    }
    const [u,v]=along(t)
    let connect=auto?!hidden(t)&&rel.d<=reach:fire?rel.d<=reach&&Math.abs(diff(rel.a-angle,TAU))<(q.l>=3?.53:.32):false
    if(!t.ghost&&!fire&&!auto&&Math.abs(v)<38){
      for(let i=Math.max(0,u-34);i<=Math.min(reach,u+34);i+=3){
        if(touches(t,i*Math.cos(angle)-rel.x,i*Math.sin(angle)-rel.y,2)){connect=true;reach=i;break}
      }
    }
    if(q.id==='w13')s.contact=connect&&!t.shield?s.contact+dt:0
    if(connect&&!t.ghost){
      hit(t,s,q.d*s.cfg.damage*dt*(q.id==='w13'&&q.l===4?1+Math.min(.6,s.contact):1),true)
      if(fire&&q.l===4&&!t.shield){t.burn=2;t.igniter={x:s.x,y:s.y,team:s.team,slot:s.slot,power:s.cfg.damage}}
    }else if(block&&(!auto||!hidden(t)&&rel.d<=q.r))rockHit(block,q.d*s.cfg.damage*dt)
    if(auto&&!connect)return
    if(fire){
      const spread=q.l>=3?.53:.32
      lines.push({x:s.x,y:s.y,a:angle,d:reach,spread,left:.025,flame:true,owner:s.team})
    }else trace(s,angle,auto?rel.d:reach,auto?'#fc5a54':'#64faff',2)
  }
  function fireGear(s,t,q,down,pressed){
    const {id,l}=q,rel=t.ghost?{d:Infinity,a:s.angle}:frame(s,t)
    if(s.silent&&id==='w13')s.contact=0
    if(id==='a1'||id==='a11'||s.jump||s.silent&&id[0]==='w')return
    if(id==='w6'){
      if(hidden(t))return
      const lead=rel.d/q.v
      const a=Math.atan2(rel.y+(t.vy-s.vy*q.inherit)*lead,rel.x+(t.vx-s.vx*q.inherit)*lead)
      s.turret+=clamp(diff(a-s.turret,TAU),-q.force*dt,q.force*dt)
      if(rel.d>q.r+20||Math.abs(diff(a-s.turret,TAU))>.18)return
    }
    if(id==='w13'&&!down)s.contact=0
    if(id==='w10'&&s.charge>0){
      if(down){if(s.charge<1&&s.charge+dt/q.duration>=1-1e-9)effect('charged',s);s.charge=s.charge+dt/q.duration>=1-1e-9?1:s.charge+dt/q.duration;return}
      const u=s.charge
      spawn(s,q,s.angle,0,{full:u===1,dmg:12+(q.d-12)*u,r:4+u*(l===4?14:8),hp:Math.ceil(q.h*u),max:Math.ceil(q.h*u)})
      s.rest=.4;s.cool[id]=q.c;s.charge=0;s.cloak=0;effect('boom',s);return
    }
    if(!down)return
    const owned=p=>p.owner===s.team&&p.id===id&&!p.dead
    if(id==='w4'){
      if(!pressed)return
      const shell=shots.find(owned)
      if(shell){burst(shell);s.cloak=0;return}
    }
    if(s.cool[id]>0)return
    if(id==='w11'&&shots.filter(p=>owned(p)&&p.slot===s.slot).length>=3)return
    if((id==='w3'||id==='a3')&&(rel.d>q.r||hidden(t)))return
    if(id==='w9'&&shots.filter(owned).length>q.n)return
    if(!pay(s,q.e+q.drain*dt)){if(id==='w13')s.contact=0;return}
    if(id[0]==='w'){s.rest=.4;s.cloak=0}
    s.cool[id]=q.c;(s.shown??=new Set()).add(id)
    if(id==='w14'||id==='w11')effect(id==='w14'?'twins':'plasma',s)
    else if(id==='w1'||id==='w12')effect('rocket',s)
    else if(!q.drain)effect(['w2','w11','w15'].includes(id)?'boom':id[0]==='a'?'warp':'pop',s,s.team)
    else if(!s.hum||game.time>s.hum){effect('hum',s);s.hum=game.time+.16}
    switch(id){
      case 'w3':case 'w8':case 'w13':beam(s,t,q);break
      case 'w6':spawn(s,q,s.turret);break
      case 'w7':for(let j=0;j<q.n;j++)spawn(s,q,s.angle+.72*(j/(q.n-1)-.5));break
      case 'w9':{
        const mines=shots.filter(owned)
        if(mines.length>=q.n)explode(mines[0])
        const mine=spawn(s,q,s.angle+PI,0,{vx:0,vy:0,life:Infinity,remaining:Infinity,detect:q.r});mine.anchor={x:mine.x,y:mine.y};break
      }
      case 'w10':s.charge=dt/q.duration;break
      case 'w12':spawn(s,q,s.angle+PI);break
      case 'w14':for(let off of [-5,5])spawn(s,q,s.angle,off);break
      case 'w15':s.ram=.35;s.ramReady=true;if(l>=3)s.guard=.5;break
      case 'a16':
      s.cloak=0
      for(const o of bodies.slice())if(!o.g&&o.type<=8&&frame(s,o).d<=q.r){
        const b=frame(s,o);trace(s,b.a,b.d,'#d0feff');rockHit(o,24)
      }
      for(const p of shots)if(!p.dead&&hostile(p.owner,s.team)){
        const b=frame(s,p)
        if(b.d<=q.r){trace(s,b.a,b.d,'#d0feff');p.hp-=p.id==='w1'?2:l>=4&&p.max>=3?2:1;if(p.hp<=0)destroy(p)}
      }
      for(const o of ships)if(hostile(o.team,s.team)&&o.hp>0&&!o.exited&&frame(s,o).d<=q.r){const b=frame(s,o);trace(s,b.a,b.d,'#a9faff');hit(o,s,q.d);s.cloak=0}
      break
      case 'a3':{
        const force=q.force*dt/t.cfg.m
        t.vx-=Math.cos(rel.a)*force;t.vy-=Math.sin(rel.a)*force
        trace(s,rel.a,rel.d,'#8f79ee');break
      }
      case 'a7':for(let j=0;j<q.n;j++)waves.push({owner:s.team,slot:s.slot,x:s.x,y:s.y,v:q.v,r:-j*q.v*.32,max:q.r,dmg:q.d});break
      default:spawn(s,q)
    }
  }
  function flight(p){
    const target=nearest(p,p.owner),aim=target.ghost?{d:Infinity}:frame(p,target)
    p.age+=dt
    if(p.id==='w11'&&!p.faded&&p.life-p.age<=5+1e-8){p.dmg*=.5;p.faded=true}
    if(p.id==='w9'){
      if(aim.d<p.detect){explode(p);return}
      if(p.l<4||aim.d>210||hidden(target)||target.ghost||p.parked){
        p.chase=false;p.vx=p.vy=p.guide=0
        if(aim.d>210)p.parked=false
        const o=bodies.find(o=>frame(o,p).d<o.r+p.r)
        if(o){rockHit(o,p.dmg);explode(p)}
        return
      }
      p.chase=true;p.guide=2
      if(!p.vx&&!p.vy){p.vx=95*Math.cos(aim.a);p.vy=95*Math.sin(aim.a)}
    }
    let v=dist(p.vx,p.vy)
    if(p.guide&&!target.ghost&&!hidden(target)){
      const a=Math.atan2(p.vy,p.vx),theta=a+clamp(diff(aim.a-a,TAU),-dt*p.guide,dt*p.guide)
      p.vx=v*Math.cos(theta);p.vy=v*Math.sin(theta)
    }
    move(p)
    if(p.anchor){
      const b=frame(p.anchor,p)
      if(b.d>=250){
        p.x=wrap(p.anchor.x+250*b.x/b.d,W);p.y=wrap(p.anchor.y+250*b.y/b.d,H)
        p.parked=true;p.chase=false;p.vx=p.vy=p.guide=0
      }
    }
    p.remaining-=v*dt
    if(p.remaining<0||p.age>p.life||p.split&&p.age>.24){
      if(p.id==='w4'||p.split)burst(p);else p.dead=true
      return
    }
    for(const o of bodies)if(frame(p,o).d<o.r+p.r){
      rockHit(o,p.dmg)
      if(p.id==='w4')burst(p);else destroy(p)
      return
    }
    for(const s of ships){
      if(s.hp<=0||s.exited||!hostile(p.owner,s.team))continue
      
      const rel=frame(s,p)
      if(rel.d>35+p.r||!touches(s,rel.x,rel.y,p.r))continue
      if(s.shield>=4&&['w1','w6','w7','shard','w12','w14'].includes(p.id)){
        p.owner=s.team;p.slot=s.slot;p.vx*=-1;p.vy*=-1;p.age=0;effect('shield',s);return
      }
      if(p.id==='a8'){
        if(!s.shield&&!s.immune){s.spin=4;s.immune=9;s.reveal=.35}
        effect('warp',p)
      }else if(p.id==='w9'){explode(p);return}
      else hit(s,p,p.dmg)
      if(p.id==='w4')burst(p);else p.dead=true
      return
    }
  }
  function step(inputs){
    if(game.done||game.need.length)return
    game.time+=dt
    if(orbital)orbit(game.time)
    for(const rock of bodies)if(!rock.g)move(rock)
    for(let i=lines.length-1;i>=0;i--)if((lines[i].left-=dt)<=0)lines.splice(i,1)
    for(const s of ships)if(s.hp>0&&!s.exited)tickPilot(s,inputs[s.team]||[])
    for(const s of ships){
      if(s.hp<=0||s.exited)continue
      if(s.dummy){move(s);continue}
      const input=inputs[s.team]||[],t=nearest(s,s.team)
      steer(s,s.jump?0:s.spin?1:+!!input[2]-+!!input[1])
      s.thrust=input[0]&&!s.jump
      if(!opts.practice&&!t.ghost&&!hidden(t)){
        const info=game.intel[s.team]
        info.top=Math.max(info.top,dist(t.vx,t.vy));info.hull=t.id
        if(s.thrust&&frame(s,t).d>500)info.closing+=dt
      }
      if(s.thrust){
        const v=Math.max(opts.classic?speed(s):wellLimit(s,bodies),dist(s.vx,s.vy)),acc=dt*s.cfg.a*2.65*(s.cloak?.8:1)
        s.vx+=Math.cos(s.angle)*acc;s.vy+=Math.sin(s.angle)*acc
        const scale=Math.min(1,v/(dist(s.vx,s.vy)||1));s.vx*=scale;s.vy*=scale
      }
      if(s.burn&&!s.shield)hit(s,s.igniter,dt*6*s.igniter.power,true)
      if(s.hp<=0)continue
      for(const q of s.gear){
        const aimAt=opts.practice&&['w8','w13','w15'].includes(q.id)?nearest(s,s.team,true):t
        fireGear(s,aimAt,q,input[q.key],input[q.key]&&!s.last[q.key])
      }
      if(s.shown)for(const id of s.shown)seen[s.team].add(id)
      s.last=input.slice()
      if(s.ram&&s.ramReady&&!t.ghost){
        const t=nearest(s,s.team,true)
        const q=s.gear.find(q=>q.id==='w15'),r=frame(s,t),delta=diff(r.a-s.angle,TAU)
        if(r.d<q.r+14&&Math.abs(delta)<.65&&Math.abs(Math.sin(delta)*r.d)<26){
          const co=Math.cos(r.a),si=Math.sin(r.a),closing=(s.vx-t.vx)*co+(s.vy-t.vy)*si
          hit(t,s,(q.d+Math.max(0,closing)*(q.l>=4?.14:.09))*s.cfg.damage,false,q.l>=4)
          s.ramReady=false;s.vx-=co*130;s.vy-=si*130;t.vx+=co*100/t.cfg.m;t.vy+=si*100/t.cfg.m
        }
      }
      for(let b of bodies){
        const {x,y,d}=frame(s,b)
        if(b.g&&d>0){
          const a=gravityStep(b,d,dt,opts.classic)
          if(b===planet){
            if(planetaryFlight(s,x,y,d,a))effect('assist',s,s.team)
            carry(s)
          }else{s.vx+=a*x/d;s.vy+=a*y/d}
        }
        if(d<b.r+36&&touches(s,x,y,b.r)){
          if(b.g){s.assist=0;s.wake=0;if(b===planet)s.locked=true}
          const impact=repel(s,b,1.8)
          s.x-=x/(d||1)*2;s.y-=y/(d||1)*2
          if(b.g&&impact>0){const kick=Math.max(0,(b===planet?122:62)-impact*.8)
            s.vx-=x* kick/(d||1);s.vy-=y*kick/(d||1)}
          if(!b.g&&impact>0&&s.rockBump<=0){
            // Deflections spend no weapon protection and never mask planet or moon damage.
            s.rockBump=.32
            const k=zone(s,Math.atan2(y,x))
            if(s.shield||s.armor[k]>0){
              s.lit[k]=.25;effect('shield',b,s.team)
            }else{
              s.hp-=1;s.flash=.085;effect('hit',s)
            }
          }else if(b.g&&s.bump<=0&&impact>0){
            s.bump=.32
            s.hp-=(b===planet?1:.55)*s.cfg.m*(3+impact*.052)*(s.shield?.5:1)
            s.flash=.085;effect('hit',s)
          }
        }}
      move(s)
    }
    for(const a of ships)for(const b of ships){
      if(!hostile(a.team,b.team)||a.exited||b.exited||b.team<=a.team||b.hp<=0||a.hp<=0||a.dummy||b.dummy)continue
      const rel=frame(a,b)
    if(rel.d<65&&touches(a,rel.x,rel.y,14)&&touches(b,-rel.x,-rel.y,14)){
      const v=repel(a,b,1.85*b.cfg.m/(a.cfg.m+b.cfg.m))
      if(rel.d>0){a.x-=rel.x/rel.d;a.y-=rel.y/rel.d;b.x+=rel.x/rel.d;b.y+=rel.y/rel.d}
      if(v>10)effect('hit',a)
    }
    }
    for(let i=waves.length-1;i>=0;i--){
      const w=waves[i]
      w.r+=w.v*dt
      if(w.r<0)continue
      if(!w.visual){
        for(const p of shots)if(!p.dead&&hostile(p.owner,w.owner)&&Math.abs(frame(w,p).d-w.r)<p.r+6)destroy(p)
        w.struck??=new Set()
        for(const t of ships)if(t.hp>0&&!t.exited&&hostile(t.team,w.owner)&&!w.struck.has(t)&&Math.abs(frame(w,t).d-w.r)<20){hit(t,w,w.dmg);w.struck.add(t)}
      }
      if(w.r>=w.max)waves.splice(i,1)
    }
    for(const p of shots.slice())if(!p.dead)flight(p)
    for(let i=0;i<shots.length;i++){
      const p=shots[i]
      if(p.dead)continue
      for(let j=i+1;j<shots.length;j++){
        const q=shots[j]
        if(q.dead||!hostile(p.owner,q.owner)||p.max===1&&q.max===1||frame(p,q).d>p.r+q.r)continue
        const loss=p.hp
        p.hp-=q.hp;q.hp-=loss
        if(q.hp<=0)destroy(q)
        if(p.hp<=0){destroy(p);break}
      }
    }
    for(let i=shots.length-1;i>=0;i--)if(shots[i].dead)shots.splice(i,1)
    if(opts.practice){
      for(const s of ships){
        if(!s.team&&opts.invincible)s.hp=s.cfg.hp
        if(!s.team&&opts.infinite)s.energy=s.cfg.bat
        if(s.hp<=0&&!s.down){
          s.down=true;effect('kill',s)
          s.respawnAt=game.time+1.6
          if(s.team)game.destroyed=(game.destroyed||0)+1
        }
        if(s.down&&opts.respawn&&game.time>=s.respawnAt){
          let p=spot()
          for(let n=0;n<60&&(!clear(p)||ships.some(t=>t.hp>0&&frame(t,p).d<380));n++)p=spot()
          const fresh=pilot(s.build,s.team)
          Object.assign(s,fresh,p,{down:false,brain:null,decision:0,vx:s.moving?74:0,barrierOn:false,warning:null,shown:null,killSlot:undefined})
        }
      }
      return
    }
    // Count exactly 360 subsequent ticks, including damage on the last tick.
    const running=game.after!==null
    for(const s of ships){
      if(s.hp<=0&&!s.down){
        s.down=true;s.jump=0;effect('kill',s)
        const other=ships[1-s.team]
        const killer=teams[1-s.team][s.killSlot]||other
        killer.build.kills++
        game.losses.push({team:s.team,id:s.id,at:game.time})
        if(game.after===null){game.after=360;effect('aftermath',s)}
      }else if(s.hp>0&&!s.exited&&s.jump&&s.jump<1e-6){
        s.exited=true;s.jump=0;effect('warp',s)
      }
    }
    if(game.after!==null){
      if(!running||--game.after>0)return
      game.after=null
      const lost=ships.filter(s=>s.hp<=0&&!reserves(s.team).length)
      if(lost.length){game.done=true;game.winner=lost.length===2?-1:1-lost[0].team;return}
    }
    game.need=ships.filter(s=>s.down||s.exited).map(s=>s.team)
  }
  const progress=['after','losses','intel','time','done','winner','need']
  // Call between steps in a duel, not in practice. Pending events are not included: handle them first.
  function save(){
    const pack=s=>s&&{...Object.fromEntries(Object.entries(s).filter(([k])=>!derived.has(k))),thrust:!!s.thrust,shown:s.shown&&[...s.shown],kills:s.build.kills}
    return JSON.stringify({start,open:lead,opts,seed,active:ships.map(s=>s.slot),teams:teams.map(f=>f.map(pack)),
      heavy:bodies.filter(b=>b.g),rocks:bodies.filter(b=>!b.g),shots,lines,
      waves:waves.map(w=>({...w,struck:w.struck&&[...w.struck].map(s=>[s.team,s.slot])})),
      seen:seen.map(ids=>[...ids]),...Object.fromEntries(progress.map(k=>[k,game[k]]))},packValue)
  }
  // The constructor has already rebuilt the fixed scene from the starting seed.
  function load(v){
    seed=v.seed
    for(const k of progress)game[k]=v[k]
    v.teams.forEach((f,i)=>f.forEach((o,j)=>{
      if(!o)return
      const {kills,shown,...rest}=o,s=teams[i][j]
      Object.assign(s,rest);s.build.kills=kills
      if(shown)s.shown=new Set(shown)
    }))
    v.active.forEach((slot,i)=>ships[i]=teams[i][slot])
    const heavy=bodies.filter(b=>b.g)
    heavy.forEach((b,i)=>Object.assign(b,v.heavy[i]))
    bodies.splice(0,bodies.length,...heavy,...v.rocks)
    shots.push(...v.shots);lines.push(...v.lines)
    waves.push(...v.waves.map(w=>w.struck?{...w,struck:new Set(w.struck.map(([i,j])=>teams[i][j]))}:w))
    v.seen.forEach((ids,i)=>ids.forEach(id=>seen[i].add(id)))
  }
  // For predicting an online duel: goes on from what the server told this player instead of a full save.
  game.follow=v=>{
    Object.assign(game,{time:v.time,need:[],after:null,done:false})
    ships.splice(0,2,...v.ships)
    const m=v.bodies.find(b=>b.type===7&&b.g)
    orbital=!!m
    if(m){
      Object.assign(moon,m);spin=m.spin
      moonAngle=Math.atan2(moon.y-planet.y,moon.x-planet.x)-v.time*spin
    }
    bodies.splice(0,bodies.length,planet,...m?[moon]:[],...v.bodies.filter(b=>!b.g))
    shots.splice(0,shots.length,...v.shots);waves.splice(0,waves.length,...v.waves)
    lines.length=events.length=0
  }
  game.save=save
  if(saved)load(saved)
  return game
}
export const hidden=s=>s.cloak>0&&s.reveal<=0
