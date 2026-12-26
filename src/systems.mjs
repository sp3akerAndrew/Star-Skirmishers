let rumble=0,noiseBank,bursts=[]
function noiseSound(freq,duration,level,delay=0,end=75){
  if(!audio||!soundOn||!prefs.sound)return
  const t=audio.currentTime+delay
  if(!noiseBank){
    noiseBank=audio.createBuffer(1,audio.sampleRate*3,audio.sampleRate)
    const samples=noiseBank.getChannelData(0)
    for(let i=0;i<samples.length;i++)samples[i]=Math.random()*2-1
  }
  const source=audio.createBufferSource(),filter=audio.createBiquadFilter(),amp=audio.createGain()
  source.buffer=noiseBank;filter.type='lowpass';filter.Q.value=.8
  filter.frequency.setValueAtTime(freq,t);filter.frequency.exponentialRampToValueAtTime(end,t+duration)
  const v=level*prefs.sound/100
  amp.gain.setValueAtTime(.0001,t);amp.gain.linearRampToValueAtTime(v,t+.006)
  amp.gain.exponentialRampToValueAtTime(.0001,t+duration)
  source.connect(filter);filter.connect(amp);amp.connect(audio.destination)
  source.start(t,Math.random()*.5);source.stop(t+duration)
}
function effects(){
  for(const e of game.events){
    const s=e.ship,k=e.kind
    if(k==='aftermath'){window.onSkirmishAftermath?.(3);continue} // Optional composer cue
    if(k==='charged'){tone(410,1160,.22,.045,'sine');continue}
    if(k==='warp'){
      tone(70,480,s?.jump>1?4.6:.58,.07,'sine')
      noiseSound(2100,.54,.13)
      if(s?.jump&&s.jump<1)bursts.push({...e,left:1,ring:true})
      continue
    }
    if(k==='twins'){noiseSound(5600,.057,.18,0,400);noiseSound(1330,.08,.1,.015,130);continue}
    if(k==='plasma'){tone(790,103,.62,.07,'sawtooth');tone(398,740,.21,.03,'sine');noiseSound(1410,.3,.08);continue}
    if(k==='rocket'){
      noiseSound(4700,.12,.29);noiseSound(2300,1.02,.19,.06,420);tone(110,48,.44,.044);continue
    }
    if(k==='assist'){tone(101,480,.64,.05,'sine');continue}
    if(k==='pop'){noiseSound(4400,.115,.17);tone(131,37,.085,.047);continue}
    if(k==='boom'){noiseSound(1600,.47,.34);tone(165,33,.37,.095);continue}
    if(k==='hum'){noiseSound(860,.19,.07);tone(140,98,.18,.028);continue}
    if(k==='kill'){
      const m=s.cfg.m
      noiseSound(7200,.21,.44);tone(142,32,.85,.28,'sine')
      noiseSound(830,1.2,.83,.02);noiseSound(330,2.24,.9,.13)
      noiseSound(1800,.68,.29,.18);noiseSound(630,1.15,.22,.37)
      rumble=prefs.shake?.32:0
      bursts.push({...e,left:1.4,m})
      const colors=[gold,red,paper,'#aa7955']
      for(const id of [...s.build.w,...s.build.a,...Object.keys(s.build.levels).filter(k=>k==='s5')]){
        const hue=({w1:orange,w2:gold,w11:'#c780ff',w8:'#ff521b',w9:red,w12:orange,a11:ice,s5:ice})[id]
        if(hue)colors.push(hue,hue)
      }
      for(let j=0;j<Math.round(80*m);j++){
        const a=Math.random()*TAU,v=Math.random()*160
        particles.push({x:e.x,y:e.y,vx:Math.cos(a)*v+s.vx*.32,vy:Math.sin(a)*v+s.vy*.32,r:1+Math.random()*m*1.8,color:colors[j%colors.length],left:.16+Math.random()*1.2})
      }
      continue
    }
    if(k==='shield'){noiseSound(560,.33,.35);tone(133,47,.14,.09)}
    else if(k==='crack')noiseSound(7600,.38,.39)
    else if(k==='spark')noiseSound(2700,.1,.076)
    else {noiseSound(3600,.25,.2);noiseSound(760,.26,.24,.04)}
    for(let j=0;j<(k==='shatter'?24:7);j++){
      const a=Math.random()*TAU,v=Math.random()*87
      particles.push({x:e.x,y:e.y,vx:v*Math.cos(a),vy:v*Math.sin(a),r:2,color:k==='shield'?ice:j%2?gold:red,left:.08+Math.random()*.26})
    }
  }
  game.events.length=0
}
function burstArt(sec){
  rumble=Math.max(0,rumble-sec)
  for(const b of bursts){
    b.left-=sec
    if(b.left<=0)continue
    const [x,y]=point(b),u=1.4-b.left,z=camera.z
    ctx.globalAlpha=Math.min(1,b.left*2)
    if(b.ring){circle(x,y,b.left*45,ice);star(x,y,12*b.left,white)}
    else{
      const r=(25+10*b.m)*z
      for(let j=0;j<7;j++){
        const k=u-.05*j
        if(k<=0||k>.66)continue
        const X=x+r*Math.sin(j*4)*j/4,Y=y+r*Math.cos(j*4)*j/4
        const d=(.04+Math.sin(k*4.7))*r*(j? .6:1)
        circle(X,Y,d,red,true);circle(X,Y,d*.75,gold,true);circle(X,Y,d*.45,white,true)
      }
      if(b.ship.build.a.includes('a11'))circle(x,y,r*b.left*1.8,ice)
    }
    ctx.globalAlpha=1
  }
  bursts=bursts.filter(b=>b.left>0)
}
function shieldDial(s,x,y,r){
  const bounds=s.id===0?[0,PI,TAU]:s.id===1?[0,PI/2,PI,PI*1.5,TAU]:[0,1.95,TAU-1.95,TAU]
  for(let j=0;j<s.armor.length;j++){
    const n=s.armor[j],c=n<=0?'#475460':n<=1?red:n<s.cfg.shield?gold:'#4dc9ff'
    for(let a=bounds[j]+.09;a<bounds[j+1]-.08;a+=.04)rect(x+r*Math.sin(a),y-r*Math.cos(a),2,2,c)
  }
  hullArt(s.id,faction[s.team?1:0],x+1,y+1,r*1.36)
}
function skyArt(g){
  if(!prefs.stars||!g.sky)return
  ctx.save()
  const hue=['','#4376d2','#db4833','#ffc67b','#7ca8d6'][g.sky]
  ctx.globalAlpha=.19
  for(let j=1;j<14;j++){
    ctx.globalAlpha=.012
    circle(411,75,j*14,hue,true)
  }
  if(g.sky===3){ctx.globalAlpha=.18;circle(411,75,9,hue,true)}
  else for(let i=0;i<520;i++){
    const a=i*.71,r=i*.24
    ctx.globalAlpha=.09+.15*Math.sin(i)**2
    const q=g.sky===1?5*r/125+i%2*PI+Math.sin(i)*.36:a
    rect(410+Math.cos(q)*r,76+Math.sin(q)*r*.3-r*Math.cos(q)*.4,1,1,hue)
  }
  ctx.restore()
}
function cockpit(g){
  rect(540,0,100,360,'#070c16');rect(540,0,1,360,edge)
  const sand=g.opts.practice
  label(sand?'SANDBOX':mode==='academy'?'ACADEMY':'SKIRMISH '+(record.length+1)+'/'+matchLen,590,9,paper)
  for(let i=0;i<(sand?1:2);i++){
    const s=g.ships[i],y=23+i*149,c=side(i),bot=i&&solo
    panel(545,y,91,sand?294:145,c,'#0c1624')
    label(pilotName(i)+' '+teamName(i),549,y+6,c,1,'left')
    if(!sand)label(String(result(record,matchLen).score[i]),632,y+6,white,1,'right')
    if(bot){
      if(!hidden(s)){hullArt(s.id,faction[1],591,y+67,57);label(shipTitle(s.build),590,y+113,c)}
      else label('SIGNAL LOST',590,y+75,dim)
      continue
    }
    const meter=(name,Y,max,current,color)=>{
      label(name,548,Y,white,1,'left')
      for(let j=0;j<Math.ceil(max/4);j++){
        const x=571+j+(name==='BAT'?Math.floor(j/4):0)
        rect(x,Y+(name==='HP'?2:0),1,name==='HP'?4:7,j*4<current?color:'#364457')
      }
    }
    meter('HP',y+18,s.cfg.hp,s.hp,'#65ed71')
    meter('BAT',y+28,s.cfg.bat,s.energy,'#ff493a')
    shieldDial(s,562,y+54,13)
    const mines=s.gear.find(q=>q.id==='w9')
    const available=mines?Math.max(0,mines.n-g.shots.filter(p=>p.owner===i&&p.id==='w9'&&!p.dead).length):0
    label(mines?'FREE '+available:s.build.kills+' KILLS',582,y+43,gold,1,'left')
    label(s.hp<=0?'LOST':s.jump?'IN JUMP':s.cloak?'CLOAK':s.shield?'BARRIER':s.charge>=1?'CHARGED':s.rest?'FIRING':g.reserves(i).length?'JUMP '+binding(i,9).slice(0,3):'READY',582,y+56,ice,1,'left')
    s.gear.forEach((q,j)=>{
      const pos=y+71+9*j,col=(s.cool[q.id]||s.energy<q.e)?'#858ca1':q.id[0]==='w'?white:ice
      label(binding(i,q.key).slice(0,4),549,pos,gold,1,'left')
      label(shortName(q.id).slice(0,10),632,pos,col,1,'right')
    })
    label(shipTitle(s.build),590,y+(sand?258:135),c)
    if(sand){label('KILLS '+(g.destroyed||0),590,295,gold);label('ESC  REFIT',590,306,ice)}
  }
  label(mode==='online'?'MENU':'PAUSE',590,330,dim)
}
