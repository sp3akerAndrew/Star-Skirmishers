import {frame,PI,TAU,diff,dist,clamp,hidden,W,H,zone,forecast} from './combat.mjs'

export function autopilot(game,i,skill=1){
  const s=game.ships[i],t=game.ships[i?0:1],delay=[.5,.275,.15][skill]
  if(!s||s.hp<=0||s.dummy||s.exited)return []
  if(!s.brain)s.brain={next:game.time+delay,action:[],lastHp:s.hp}
  const mem=s.brain
  if(game.time+1e-7<mem.next){if(game.time>=mem.turnEnd)mem.action[1]=mem.action[2]=false;return mem.action}
  mem.next=game.time+delay
  const visibleFlash=skill&&hidden(t)&&t.build.levels.a1<4&&Math.sin(game.time*12)>-.4
  const blind=t.hp<=0||t.exited||hidden(t)&&!visibleFlash
  // Between observations extrapolate briefly, then widen the search.
  if(!blind){
    const error=visibleFlash?(skill===2?14:36):0
    mem.track={x:t.x+error*Math.sin(game.time*7),y:t.y+error*Math.cos(game.time*7),vx:t.vx,vy:t.vy,at:game.time}
  }
  const k=mem.track,age=k?Math.min(game.time-k.at,2):0
  const rel=k?frame(s,{x:k.x+k.vx*age,y:k.y+k.vy*age}):{a:s.angle,d:Infinity}
  const gun=s.gear.find(g=>g.v>0&&g.id[0]==='w'&&g.id!=='w12')
  const lead=gun?Math.min(1.4,rel.d/gun.v):0,inherit=gun?.inherit||0
  let target=blind?rel.a+Math.sin(game.time)*(.25+age*.6):Math.atan2(rel.y+(t.vy-s.vy*inherit)*lead,rel.x+(t.vx-s.vx*inherit)*lead)
  target+=Math.sin(game.time*4.3+i*8)*[.14,.06,.018][skill]
  let aim=target,gas=rel.d>335,evade=false
  let route=null
  if(skill&&!blind&&rel.d>470){
    route=interceptRoute(s,t,game.bodies,gun?.r||310)
    if(route&&Math.abs(diff(route.a-aim,TAU))>.18&&rel.d>(gun?.r||310)){
      aim=route.a;gas=true
    }
  }
  for(let o of game.bodies.filter((b)=>b.g)){
    const b=frame(s,o),closing=((s.vx-o.vx)*b.x+(s.vy-o.vy)*b.y)/(b.d||1)
    // Line up a flyby if the chase already leads past the planet. The slow
    // hull needs a wider approach because gravity curves its course more.
    if(!game.opts.practice&&o.type===6&&!s.locked&&b.d>110){
      const cross=(s.vx*b.y-s.vy*b.x)/(b.d||1)
      const miss=Math.abs(cross)*b.d/(dist(s.vx,s.vy)||1)
      const side=Math.sign(cross)||Math.sign(diff(b.a-rel.a,TAU))||1
      const wanted=140+100*clamp((175-dist(s.vx,s.vy))/100,0,1)
      const liningUp=b.d>285&&b.d<620&&rel.d>540&&Math.abs(diff(b.a-rel.a,TAU))<.92
      if(liningUp){
        aim=b.a-side*Math.asin(Math.min(.92,wanted/b.d));gas=true;break
      }
      if(b.d<340&&closing>0){
        const safe=112+85*clamp((155-dist(s.vx,s.vy))/85,0,1)*clamp((b.d-110)/210,0,1)
        if(miss>safe)continue
        aim=b.a-side*1.8;gas=true;evade=true;break
      }
    }
    if(b.d<o.r+67+Math.max(0,closing)*.8&&closing>-35){
      aim=b.a+PI+.48;gas=true;evade=true;break
    }
    if(Math.abs(diff(b.a-rel.a,TAU))<Math.asin(Math.min(1,o.r/b.d))&&b.d<rel.d){
      aim=b.a+1.48;gas=true;evade=true
    }
  }
  const hostile=game.shots.filter(p=>i?p.owner===0:p.owner>0)
  const rear=hostile.some(p=>p.id==='w12'&&frame(s,p).d<810)
  if(rear)mem.rearUntil=game.time+3
  const running=!blind&&rel.d>250&&Math.cos(t.angle-rel.a)>.48&&t.vx*Math.cos(rel.a)+t.vy*Math.sin(rel.a)>80
  mem.chase=running&&mem.rearUntil>game.time?(mem.chase||0)+delay:Math.max(0,(mem.chase||0)-delay)
  if(skill&&game.bodies.length){
    const danger=forecast(s,game.bodies)
    if(danger&&danger.time<1.7){
      const b=frame(s,game.bodies.find(o=>o.type===danger.type))
      const sign=Math.sign(s.vx*b.y-s.vy*b.x)||1
      gas=true;aim=b.a-sign*2.26;evade=true
    }
  }
  if(!evade&&mem.chase>[3,1.1,.6][skill]&&!(mem.until>game.time)){
    mem.until=game.time+4.1;mem.chase=0;mem.side=Math.sin(game.time)>0?1:-1
  }
  s.tactic=evade?'clear':'intercept'
  if(!evade&&mem.until>game.time){
    const rem=mem.until-game.time
    if(rem>2.8){aim=rel.a+mem.side*1.94;gas=true;s.tactic='break'}
    else if(rem>1.4){aim=target;gas=false;s.tactic='wait'}
    else if(!blind){aim=Math.atan2(rel.y+t.vy*2,rel.x+t.vx*2)+mem.side*.51;gas=true;s.tactic='flank'}
  }else if(!evade&&skill&&rel.d>600&&!blind&&running&&!route){
    aim=Math.atan2(rel.y+t.vy*1.45,rel.x+t.vx*1.45)
  }
  if(!evade&&!blind&&s.build.w[0]==='w12'&&rel.d<510){
    aim=rel.a+PI;gas=rel.d<325;s.tactic='kite'
  }
  if(!evade&&skill&&!s.shield&&s.tactic==='intercept'){
    const danger=hostile.find(p=>{
      const v=frame(p,s),speed=dist(p.vx-s.vx,p.vy-s.vy)||1
      return p.dmg>=12&&v.d<270&&(v.x*(p.vx-s.vx)+v.y*(p.vy-s.vy))>.968*speed*v.d
    })
    if(danger&&s.energy<24){aim=frame(s,danger).a+1.6;gas=true;s.tactic='evade'}
  }
  if(game.opts.behavior===1){aim=rel.a+2.2+.45*Math.sin(game.time);gas=true}
  if(game.opts.behavior===2&&!evade){aim=target;gas=true}
  if(s.id===1&&skill&&!blind&&!evade){
    const inArc=zone(s,rel.a)
    const best=s.armor.indexOf(Math.max(...s.armor))
    const inbound=hostile.find(p=>frame(s,p).d<205&&p.dmg>=12)
    if(inbound&&s.armor[best]>s.armor[zone(s,frame(s,inbound).a)]){
      aim=frame(s,inbound).a-(best+.5)*PI/2;gas=false;s.tactic='shield'
    }else if(rel.d>420&&route&&route.travel<2.3&&game.time%6<2.1){
      aim=target;gas=false;s.tactic='hold'
    }
  }
  let delta=diff(aim-s.angle,TAU)
  const close=s.gear.some(q=>['w15','w7','w8','w3'].includes(q.id))
  if(s.tactic==='intercept'&&!evade&&close&&rel.d>80&&Math.abs(delta)<.64)gas=true
  const input=[gas&&Math.abs(delta)<1.1,false,false]
  // Decide on a bounded turn, then coast until the next observation.
  const rate=s.cfg.r*.06
  const duration=Math.min(delay,Math.abs(delta)/(rate*(s.steerTime>.25?1:.68)))
  if(Math.abs(delta)>.025)input[delta<0?1:2]=true
  mem.turnEnd=game.time+duration
  const inbound=hostile.filter(p=>frame(s,p).d<125)
  const danger=inbound.some(p=>p.dmg>12&&frame(s,p).d<88)
  for(const q of s.gear){
    const off=Math.abs(diff(s.angle-(q.v?target:rel.a),TAU)),d=rel.d
    const aligned=off<.065+20/(d+1)
    let fire=!blind&&d<q.r+15&&aligned
    switch(q.id){
      case 'w1':fire=d<q.r&&(aligned||q.l>=3&&off<.32);break
      case 'w3':fire=d<q.r;break
      case 'w4':{
        const shell=game.shots.find(p=>p.owner===i&&p.id==='w4')
        if(shell)fire=!blind&&frame(shell,t).d<75
        break
      }
      case 'w6':fire=d<q.r;break
      case 'w7':case 'w8':case 'w15':fire=d<q.r+12&&off<.33;break
      case 'w9':fire=(d<310||blind)&&s.energy>38;break
      case 'w10':fire=s.charge?s.charge<1||!aligned&&d<q.r+80:d<650;break
      case 'w11':fire=d<q.r&&off<1;break
      case 'w12':fire=d<q.r&&Math.abs(diff(s.angle-rel.a,TAU))>2.7;break
      case 'a16':fire=inbound.some(p=>frame(s,p).d<=q.r)||d<q.r&&s.energy>44;break
      case 'a11':fire=danger;break
      case 'a1':fire=!s.cloak&&d>335&&s.energy>65;break
      case 'a3':{
        const reserve=Math.max(22,...s.gear.filter(g=>g.id[0]==='w').map(g=>g.e))
        fire=!blind&&d<q.r&&d>120&&s.energy>reserve+q.drain*delay+5&&(d<900||running||s.id===1||game.time%3<1)
        break
      }
      case 'a8':fire=!blind&&d<q.r&&off<.16;break
      case 'a7':fire=d<q.r*.87||inbound.length>=3;break
    }
    if((q.id==='w4'||q.id==='a1')&&s.last[q.key])fire=false
    if(s.energy<8)mem.recover=true
    if(s.energy>35)mem.recover=false
    input[q.key]=fire&&(!mem.recover||s.charge>0||q.id==='a11')
  }
  mem.action=input
  return input
}


// Estimate firing opportunities on the nine nearest copies of the arena.
// This only runs on an observation tick with an actually visible target.
export function interceptRoute(s,t,bodies,range){
 let best=null
 const v=Math.max(50,s.cfg.v*3.25),acc=Math.max(1,s.cfg.a*2.65)
 for(const time of [.75,1.75,3.25,5])for(let i=-1;i<=1;i++)for(let j=-1;j<=1;j++){
   const dx=t.x-s.x+W*i+t.vx*time,dy=t.y-s.y+H*j+t.vy*time
   const d=dist(dx,dy)||1,a=Math.atan2(dy,dx)
   const closing=(s.vx*dx+s.vy*dy)/d
   const travel=Math.max(0,d-range*.85)/v+Math.abs(diff(a-s.angle,TAU))/(s.cfg.r*.06)+Math.max(0,v-closing)/acc*.36
   let cost=travel+Math.abs(travel-time)*.74+Math.max(0,24-s.energy)/s.cfg.regen
   if(best&&cost>best.cost+.5)continue
   for(const o of bodies)if(o.g){
     const b=frame(s,o),along=(dx*b.x+dy*b.y)/d,miss=Math.abs(dx*b.y-dy*b.x)/d
     if(along>0&&along<d){
       if(miss<o.r+47)cost+=3
       else if(o.type===6&&miss<265)cost-=.46
     }
   }
   if(!best||cost<best.cost)best={cost,a,travel}
 }
 return best
}
