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
// The recorded sounds, decoded in the background so that the first shot does not hold up the picture.
const soundFX=new Map(),recentFX=new Map()
let fxBus
function loadSounds(){
  // Effects have a compressor of their own, so that shots stay sharp when many sound at once.
  fxBus=audio.createDynamicsCompressor()
  fxBus.threshold.value=-12;fxBus.ratio.value=5;fxBus.attack.value=.002;fxBus.release.value=.145
  fxBus.connect(audio.destination)
  const left=Object.keys(soundBank)
  const next=()=>{
    const name=left.shift()
    if(!name)return
    const text=atob(soundBank[name]),bytes=new Uint8Array(text.length)
    for(let i=0;i<bytes.length;i++)bytes[i]=text.charCodeAt(i)
    delete soundBank[name]
    audio.decodeAudioData(bytes.buffer).then(sound=>soundFX.set(name,sound)).catch(e=>console.warn('SOUND',name,e)).then(()=>setTimeout(next))
  }
  next()
}
const crowded=new Set(['sector','barrier','break'])
function sampleFX(name,level=1,pitch=1){
  if(!audio||!soundOn||!prefs.sound||!soundFX.has(name))return
  const now=audio.currentTime
  if(now-(recentFX.get(name)??-1)<(crowded.has(name)?.095:.019))return
  recentFX.set(name,now)
  const source=audio.createBufferSource(),volume=audio.createGain()
  source.buffer=soundFX.get(name)
  source.playbackRate.value=pitch*(.977+Math.random()*.046)
  volume.gain.value=level*prefs.sound*.008
  source.connect(volume);volume.connect(fxBus);source.start()
}
// Weapons with a sound of their own for a hit.
const hitSounds=new Set(Object.keys(soundBank).filter(name=>name.endsWith('hit')))
function effects(){
  for(const e of game.events){
    const s=e.ship,k=e.kind
    if(k==='aftermath'){window.onSkirmishAftermath?.(3);continue} // Optional composer cue
    if(k==='fire'||k==='windup'||k==='full'||k==='charged'||k==='release'||k==='disrupt'||k==='uncloak'){
      if(e.chargeFraction!=null)sampleFX(k==='fire'?e.item:k,.44+.56*e.chargeFraction,k==='full'?1:1.24-.28*e.chargeFraction)
      else sampleFX(k==='fire'?e.item:k)
      if(k==='fire'&&e.item==='w17'&&prefs.shake)rumble=Math.max(rumble,.16)
      continue
    }
    if(k==='scuttle'){sampleFX('w17hit',.82,.71);continue}
    if(k==='warp'){
      tone(70,480,s?.jump>1?4.6:.58,.07,'sine')
      noiseSound(2100,.54,.13)
      if(s?.jump&&s.jump<1)bursts.push({...e,left:1,ring:true})
      continue
    }
    if(k==='assist'){noiseSound(670,.58,.27,0,1670);continue}
    if(k==='detonate'||k==='blast'){
      const big=['w17','w9','w1','w10','w12'].includes(e.item)
      if(k==='detonate')sampleFX(hitSounds.has(e.item+'hit')?e.item+'hit':'rock',.89*(.42+.58*(e.chargeFraction??1)))
      bursts.push({...e,left:.38,impact:true,size:big?19:e.item==='w4'?12:9})
      for(let j=0;j<(big?17:9);j++){
        const a=Math.random()*TAU,v=32+Math.random()*119
        particles.push({x:e.x,y:e.y,vx:v*Math.cos(a),vy:v*Math.sin(a),r:Math.random()*1.5+1,color:j%4===0?white:j%2?gold:orange,left:.08+Math.random()*.3})
      }
      continue
    }
    if(k==='kill'){
      const m=s.cfg.m
      sampleFX('wreck',1.08,clamp(1.19-m*.14,.78,1.1))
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
    const impact=({shield:'sector',barrier:'barrier',crack:'break',shatter:'rock',spark:'w14hit'})[k]
    if(k==='hit'&&e.chargeFraction!=null)sampleFX('w10hit',.42+.58*e.chargeFraction,1.22-.27*e.chargeFraction)
    else sampleFX(impact||(hitSounds.has(e.item+'hit')?e.item+'hit':'crash'),k==='spark'?.48:k==='shield'||k==='barrier'?.68:k==='crack'?.75:1)
    for(let j=0;j<(k==='shatter'?24:7);j++){
      const a=Math.random()*TAU,v=Math.random()*87
      particles.push({x:e.x,y:e.y,vx:v*Math.cos(a),vy:v*Math.sin(a),r:2,color:k==='shield'||k==='barrier'?ice:j%2?gold:red,left:.08+Math.random()*.26})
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
    if(b.impact){
      const t=1-b.left/.38,r=b.size*Math.max(.43,z)
      circle(x,y,r*(.4+t),t<.55?gold:orange)
      circle(x,y,r*.92*Math.sin(Math.PI*Math.sqrt(t)),red,true)
      if(t<.6)circle(x,y,r*(1-t/.6),t<.18?white:gold,true)
    }else if(b.ring){circle(x,y,b.left*45,ice);star(x,y,12*b.left,white)}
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
function mineMeter(gear,deployed,y){
  const left=Math.max(0,gear.n-deployed)
  const color=left===0?red:left<=2?gold:jade
  rect(547,y,87,18,'#060e19')
  label('MINES LEFT',549,y+2,white,1,'left')
  label(String(left),632,y+2,color,2,'right')
  for(let j=0;j<gear.n;j++){
    const x=Math.floor(j*60/gear.n),end=Math.floor((j+1)*60/gear.n)
    rect(549+x,y+12,end-x-1,4,j<left?color:'#354153')
  }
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
      else label('VISION LOST',590,y+75,dim)
      continue
    }
    const fraction=clamp(s.hp/s.cfg.hp,0,1)
    const warn=s.breakFlash?gold:s.blockFlash?'#51bdff':fraction<.15?red:fraction<.30?orange:'#65ed71'
    const healthY=y+18
    label('HP',548,healthY,s.majorFlash?red:white,1,'left')
    const trail=Math.max(0,(s.trailUntil||0)-g.time)
    const ghost=s.hp+Math.max(0,(s.trailHP||0)-s.hp)*Math.min(1,trail/.48)
    if(s.majorFlash&&Math.sin(s.majorFlash*38)>0)rect(569,healthY-1,65,9,white)
    for(let j=0;j<62;j++){
      const units=j*s.cfg.hp/62,prev=(j-1)*s.cfg.hp/62
      const notch=j&&Math.floor(units/10)!==Math.floor(prev/10)
      rect(571+j,healthY,1,7,units<s.hp?warn:units<ghost?white:'#354153')
      if(notch)rect(571+j,healthY,1,4,dark)
    }
    label('BAT',548,y+28,white,1,'left')
    for(let j=0;j<Math.ceil(s.cfg.bat/4);j++)
      rect(571+j+Math.floor(j/4),y+28,1,7,j*4<s.energy?'#ff493a':'#364457')
    const mines=s.gear.find(q=>q.id==='w9')
    const deployed=mines?activeMines(g.shots,s.team).length:0
    if(mines)mineMeter(mines,deployed,y+37)
    shieldDial(s,562,y+(mines?67:54),mines?11:13)
    label(s.build.kills+' KILLS',582,y+(mines?57:43),gold,1,'left')
    label(s.hp<=0?'LOST':s.jump?'IN JUMP':s.spin?'JAM '+Math.ceil(s.spin):s.cloak?'CLOAK':s.shield?'BARRIER':s.charge>=1?'CHARGED':s.rest?'FIRING':g.reserves(i).length?'JUMP '+binding(i,9).slice(0,3):'READY',582,y+(mines?69:56),ice,1,'left')
    s.gear.forEach((q,j)=>{
      const pos=y+(mines?80+8*j:71+9*j),col=s.spin&&q.id[0]==='a'?red:(s.cool[q.id]||s.energy<q.e)?'#858ca1':q.id[0]==='w'?white:ice
      label(s.spin&&q.id[0]==='a'?'OFF':binding(i,q.key).slice(0,4),549,pos,gold,1,'left')
      // A reserve with a smaller launcher may inherit more mines than it can lay.
      const over=q===mines&&deployed>q.n
      let name=over?'MINES '+deployed+'/'+q.n:shortName(q.id).slice(0,10)
      if(q.id==='a12'){
        label('SD',578,pos,s.armed?red:ice,1,'left')
        for(let n=0;n<3;n++){
          const x=600+n*12,ink=n<s.armed?'#ff3326':'#5bfb80'
          rect(x-1,pos-1,10,9,'#1c324b');rect(x,pos,8,7,ink)
          rect(x+1,pos+1,4,1,white)
        }
        return
      }
      if(q.id==='a13'&&s.omni)name='OMNI ON'
      if(q.id==='a14'){
        if(s.lockTicks)name='DRAIN '+Math.ceil(s.lockTicks/120)+'S'
        else if(s.boostTicks)name='+'+s.boost+'% '+Math.ceil(s.boostTicks/120)+'S'
      }
      label(name,632,pos,over?gold:q.id==='a14'&&s.lockTicks?red:q.id==='a14'&&s.boostTicks||q.id==='a13'&&s.omni?jade:col,1,'right')
    })
    if(!sand||s.gear.length<23)label(shipTitle(s.build),590,y+(sand?264:mines?136:135),c)
    if(sand){label('ESC  REFIT',590,303,ice)}
  }
  label(mode==='online'?'MENU':'PAUSE',590,330,dim)
}
