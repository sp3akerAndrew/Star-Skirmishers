// Chrome can show the canvas without waiting for the rest of the page, so key presses are seen sooner.
const cv=document.querySelector('canvas'),shown=cv.getContext('2d',{alpha:false,desynchronized:true})
// Such a canvas would also show half drawn pictures, so each picture is made out of sight first.
const direct=shown.getContextAttributes?.()?.desynchronized
const ctx=direct?Object.assign(document.createElement('canvas'),{width:cv.width,height:cv.height}).getContext('2d'):shown
ctx.imageSmoothingEnabled=false
const white='#fff6dd',ice='#a6e4ff',cold='#519bc8',red='#ff603a',gold='#ffc54c',dark='#060b14',sky='#030529',edge='#415677'
const glyphs ={
  A:'0e11111f111111',B:'1e11111e11111e',C:'0f10101010100f',D:'1e11111111111e',E:'1f10101e10101f',F:'1f10101e101010',G:'0f10101711110f',H:'1111111f111111',I:'1f04040404041f',J:'0702020212120c',K:'11121418141211',L:'1010101010101f',M:'111b1515111111',N:'11191915131311',O:'0e11111111110e',P:'1e11111e101010',Q:'0e11111115120d',R:'1e11111e141211',S:'0f10100e01011e',T:'1f040404040404',U:'1111111111110e',V:'11111111110a04',W:'11111115151b11',X:'11110a040a1111',Y:'11110a04040404',Z:'1f01020408101f',
  0:'0e11131519110e',1:'040c040404040e',2:'0e11010204081f',3:'1e01010e01011e',4:'02060a121f0202',5:'1f10101e01011e',6:'0e10101e11110e',7:'1f010204080808',8:'0e11110e11110e',9:'0e11110f01010e','/':'01010204081010','-':'0000001f000000','+':'0004041f040400','<':'02040810080402','>':'08040201020408','.':'00000000000606',':':'00040400040400','!':'04040404040004','?':'0e110102040004','=':'00001f001f0000'}

function rect(x,y,w,h,color){
  ctx.fillStyle=color;ctx.fillRect(Math.round(x),Math.round(y),Math.round(w),Math.round(h))
}

function letters(c,str,x,y,color,size,slant,wide){
  for(let ch of str){
    let v=glyphs[ch]
    if(v)for(let row=0;row<7;row++){
      const mask=parseInt(v.slice(row*2,row*2+2),16)
      c.fillStyle=typeof color==='string'?color:color[row]
      for(let i=0;i<5;i++)if(mask&(16>>i))c.fillRect(Math.round(x+i*size+(6-row)*slant),Math.round(y+row*size),Math.round(size+wide),Math.round(size))
    }
    x+=size*6
  }
}
// Text is drawn once and kept as an image, because a menu holds thousands of these small squares.
const texts=new Map(),maxTexts=600
function label(str,x,y,color =white,size=1,align='center',slant=0,wide=0){
  let w=(str.length*6-1)*size
  x=Math.floor(x-(align==='center'?w/2:align==='right'?w:0))
  const m=ctx.getTransform()
  // Turned or unevenly scaled text would come out slightly different as an image.
  if(!str||m.b||m.c||m.a%1||m.d%1||m.e%1||m.f%1||size%1)return letters(ctx,str,x,y,color,size,slant,wide)
  const key=[str,color,size,slant,wide].join('|')
  let im=texts.get(key)
  if(!im){
    im=document.createElement('canvas')
    im.width=Math.ceil(str.length*6*size+6*slant+wide)+1;im.height=7*size
    letters(im.getContext('2d'),str,0,0,color,size,slant,wide)
    // Timers and counters make new texts all the time. Drop the oldest.
    if(texts.size>=maxTexts)texts.delete(texts.keys().next().value)
    texts.set(key,im)
  }
  ctx.drawImage(im,x,Math.round(y))
}

function sprite(i,x,y,w,h,r=0){
  ctx.save();ctx.translate(Math.round(x),Math.round(y));ctx.rotate(r)
  ctx.drawImage(sprites[i],-Math.round(w/2),-Math.round(h/2),Math.round(w),Math.round(h));ctx.restore()
}

function panel(x,y,w,h,line,fill=dark){
  rect(x+2,y,w-4,h,line);rect(x,y+2,w,h-4,line);rect(x+2,y+1,w-4,h-2,fill);rect(x+1,y+2,w-2,h-4,fill)
}

function star(x,y,n,col){
  rect(x-n,y,n*2+1,1,col);rect(x,y-n,1,n*2+1,col);rect(x,y,1,1,white)
}
const dots=Array.from({length:590},()=>[Math.random()*640,Math.random()*360,Math.random()])

function field(x,y,t){
  rect(0,0,640,360,'#020414')
  for(let [u,v,i] of dots){
    let a=wrap(u-x*(.015+i*.025),640),b=wrap(v-y*(.015+i*.025),360)
    let j=i+Math.sin(t*2+u)*.045
    if(j>1.014)star(a,b,1,'#4265a2')
    else rect(a,b,1,1,j>.975?white:j>.91?'#85b8e4':j>.59?'#2d4877':'#101b34')
  }
}
let targets =[],mx=-2,my=-2

function hot(x,y,w,h,fn){
  targets.push({x,y,w,h,fn});return mx>=x&&mx<x+w&&my>=y&&my<y+h
}
let camera={x:0,y:0,z:1}

// Close combat uses the midpoint. At long range follow one pilot along each
// axis, so the midpoint has zero influence when the signed separation wraps.
function viewport(game,seconds){
  const s=game.ships[0]
  const reset=camera.game!==game
  camera.game=game
  if(game.opts.practice){
    // Track the nearest equivalent coordinates. Wrapping the camera itself
    // moves the parallax background by an entire map in a single frame.
    camera.x=reset?s.x:camera.x+diff(s.x-camera.x,W)
    camera.y=reset?s.y:camera.y+diff(s.y-camera.y,H)
    camera.z=.50
    return
  }
  const visible=game.ships.filter(q=>q.hp>0&&!q.exited&&(!hidden(q)||solo&&q.team===0))
  const obscured=visible.length<2&&game.ships.every(q=>q.hp>0&&!q.exited)
  const cloakZoom=.30*3000/W
  if(!visible.length){
    if(obscured)camera.z+=(cloakZoom-camera.z)*(1-Math.exp(-seconds*4))
    return
  }
  const [a,b=a]=visible
  let target=obscured?cloakZoom:1.12,limit=1.12
  for(const [key,size,span,pad,screen] of [['x',W,430,70,540],['y',H,268,64,360]]){
    const sep=diff(b[key]-a[key],size),distance=Math.abs(sep),ratio=distance/size
    const choice='anchor'+key
    // Lock the slower pilot for this pass. Never change focus mid-crossing.
    if(reset||ratio<=.20)camera[choice]=null
    if(ratio>.20&&camera[choice]==null)
      camera[choice]=Math.abs(a['v'+key])<=Math.abs(b['v'+key])?0:1
    const u=clamp((ratio-.20)/.27,0,1)
    const weight=u*u*(3-2*u),offset=sep*(1-weight)/2
    const focus=camera[choice]?b[key]-offset:a[key]+offset
    const lag=diff(camera[key]-focus,size)
    camera[key]=reset?focus:camera[key]-lag*(1-Math.exp(-seconds*8))
    // Ease from the combat zoom to the full axis. A smooth lower bound
    // avoids a sudden zoom stop as the crossing ship approaches the edge.
    const fit=span/(distance*(1+weight)+pad),wide=screen/size
    const blend=Math.max(0,.045-Math.abs(fit-wide))
    target=Math.min(target,Math.max(fit,wide)+blend*blend/.18)
    const far=Math.max(Math.abs(diff(a[key]-camera[key],size)),Math.abs(diff(b[key]-camera[key],size)))
    const margin=18*(1-weight)
    limit=Math.min(limit,(screen/2-margin)/Math.max(1,far))
  }
  const rate=target<camera.z?8:4.1
  camera.z=reset?target:Math.min(limit,camera.z+(target-camera.z)*(1-Math.exp(-seconds*rate)))
}

// One projection per object, including the exact frame of a wrap.
function point(s){
 return [Math.round(270+diff(s.x-camera.x,W)*camera.z),Math.round(180+diff(s.y-camera.y,H)*camera.z)]
}
function chargeHue(u){return u>=1?'#238cff':u>=.5?'#d37aff':'#ff831f'}
function shipSprite(f,id,x,y,w,h,rotation=0,gray=false){
 const idx=(gray?31:17)+4*hullOrder.indexOf(id)+f,im=sprites[idx]
 sprite(idx,x,y,w*im.width/hulls[id].w,h*im.height/hulls[id].h,rotation)
}
// Sprite coordinates in the unrotated art: aft ports, left edge ports
// (mirrored on the right), and forward ports. Each row matches art/17..28.
const nozzles=[
 [[[6,58],[9,58],[12,58]],[[2,18],[1,38]],[[7,0],[11,0]]],
 [[[7.5,58],[14.5,58]],[[6,18],[1,43]],[[8,8],[14,8]]],
 [[[9,58],[13,58]],[[1,22],[4,41]],[[6,3],[16,3]]],
 [[[8,52],[14,52]],[[2,25],[0,44]],[[9,5],[13,5]]],
 [[[26.5,37],[37.5,37]],[[5,22],[0,28]],[[24,12],[40,12]]],
 [[[20,38],[32,38],[44,38]],[[3,24],[0,30]],[[25,15],[39,15]]],
 [[[14,34],[50,34]],[[1,19],[5,25]],[[19,13],[45,13]]],
 [[[7,37],[49,37]],[[0,20],[1,28]],[[6,7],[50,7]]],
 [[[20,50],[25,50],[30,50]],[[1,19],[0,31]],[[13,4],[37,4]]],
 [[[20,50],[25,50],[30,50]],[[0,18],[0,31]],[[14,3],[36,3]]],
 [[[22,50],[28,50]],[[1,18],[0,30]],[[14,13],[36,13]]],
 [[[21,42],[27,42]],[[3,12],[2,34]],[[11,2],[37,2]]]
]
function jetArt(s,fac,time,z){
 const idx=4*hullOrder.indexOf(s.id)+fac,im=sprites[17+idx]
 const [aft,edgePorts,nose]=nozzles[idx],w=im.width,h=im.height
 const left=-Math.round(w*z/2),top=-Math.round(h*z/2),sw=Math.round(w*z),sh=Math.round(h*z)
 const colors=['#64baff','#ff602d','#9beb3d','#bc69ff'],outer=colors[fac]
 function jet(x,y,a,power,aux){
   ctx.save()
   ctx.translate(left+x*sw/w,top+y*sh/h);ctx.rotate(a)
   const strength=aux ? .68 : 1
   const width=Math.max(.86,z*(aux?3:s.id===0?2.4:4))
   if(aux&&z>.39){
     ctx.fillStyle='#45546b';ctx.fillRect(-width*.68,-2*z,width*1.36,2.8*z)
     ctx.fillStyle=outer;ctx.fillRect(-width*.42,-z,width*.84,1.4*z)
   }
   if(power){
     const length=Math.max(2.2,z*strength*(15+2.8*(s.build.levels.s1||0)+2*Math.sin(time*41+x)+Math.sin(79*time+y))*(s.omni&&s.build.levels.a13===4?1.35:1))
     for(const [size,reach,c] of [[1,1,outer],[.72,.72,fac===1?'#ffbd3c':factions[fac].color],[.46,.42,'#fffde6']]){
       const d=Math.max(.6,width*size)
       ctx.fillStyle=c
       ctx.fillRect(-d/2,-.9,d,length*reach*.63+1)
       ctx.fillRect(-d*.29,length*reach*.6,d*.58,length*reach*.4)
     }
   }
   ctx.restore()
 }
 if(s.thrust&&!s.jump)for(const [x,y] of aft)jet(x,y,0,true,false)
 if(s.build.levels.a13){
   for(const [x,y] of nose)jet(x,y,PI,s.drive<0,true)
   for(const [x,y] of edgePorts){
     jet(x,y,PI/2,s.strafe>0,true)
     jet(w-x,y,-PI/2,s.strafe<0,true)
   }
 }
}
function pilotArt(s,time){
  if(s.exited)return
  if(hidden(s)){
    const own=solo&&!s.team
    if(own||s.build.levels.a1<4&&Math.sin(time*12)>-.4){
      const [x,y]=point(s)
      ctx.save();ctx.globalAlpha=own?.62:.18

      shipSprite(faction[s.team?1:0],s.id,x,y,s.cfg.w*camera.z,s.cfg.h*camera.z,s.angle+PI/2,own)
      ctx.restore()
    }
    return
  }
  const integrity=s.hp/s.cfg.hp*100
  const [x,y]=point(s),z=camera.z,h=s.cfg.h*z,w=s.cfg.w*z
  if(x<-45||x>585||y<-45||y>405)return
  // A short double wake follows the actual drift, even if the pilot turns to fire.
  if(s.wake>0){
    const v=Math.hypot(s.vx,s.vy)||1,u=s.vx/v,w=s.vy/v
    for(let j=1;j<=18;j++){
      const k=(j+(time*32)%1)/19
      const d=(Math.min(s.cfg.h,s.cfg.w)*.31+v*.32*k)*z
      ctx.globalAlpha=Math.min(1,s.wake*3)*(1-k)
      for(let side of [-1,1]){
        const spread=side*(2+4*(1-k))*z
        rect(x-u*d+w*spread,y-w*d-u*spread,2,2,j<6?white:faction[s.team?1:0]?'#ffac45':'#7ae4ff')
      }
    }
    ctx.globalAlpha=1
  }
  if(s.burn)star(x+3,y,4,red)
  if(s.dummy){circle(x,y,12,orange);circle(x,y,6,ice);star(x,y,3,red);return}
  if(s.jump){
    for(let i=0;i<6;i++){
      const a=time*4+i*PI/3,r=20+s.jump*3
      star(x+r*Math.sin(a),y+r*Math.cos(a),3,ice)
    }
    circle(x,y,8+6*s.jump,ice);label(s.jump.toFixed(1),x,y-h/2-12,white)}
  if(s.spin){
    for(let j=0;j<3;j++){
      const a=time*7+j*TAU/3,d=6+Math.max(w,h)*.5
      star(x+Math.cos(a)*d,y+Math.sin(a)*d,2,ice)
    }
  }
  if(s.shield||s.guard)circle(x,y,Math.max(w,h)*.61+2,s.guard?gold:ice)

  if(integrity<26)for(let j=0;j<5;j++){
    const k=(time*1.5+j*.2)%1
    ctx.globalAlpha=1-k
    rect(x-s.vx*.18*k-2*Math.sin(7*k),y-s.vy*.18*k-10*k,4,4,integrity<11&&k<.35?red:'#767480')
  }
  ctx.globalAlpha=1
  ctx.save();ctx.translate(x,y);ctx.rotate(s.angle+PI/2)
  if(s.ram){
    const reach=s.gear.find(q=>q.id==='w15').r*z*Math.min(1,s.ram*9)
    ctx.save();ctx.scale(.68*z,1)
    rect(-4,-reach,8,reach,'#4e5c6f');rect(-2,-reach,3,reach,'#cedae2')
    for(const u of [-5,4])rect(u,-reach*.76,2,reach*.68,'#879bb1')
    rect(-9,-reach-3,18,6,'#7b8c98');rect(-9,-reach-4,18,2,white);rect(-4,-reach,8,2,gold);ctx.restore()
  }
  if(s.charge){
    circle(0,-h/2,3+9*z*s.charge,chargeHue(s.charge),true)
    circle(0,-h/2,2+6*z*s.charge,s.charge===1?'#ffffff':s.charge>=.5?'#ffe5ff':gold,true)
  }
  const fac=faction[s.team?1:0],trim=factions[fac].color
  if(s.thrust||s.build.levels.a13)jetArt(s,fac,time,z)
  shipSprite(fac,s.id,0,0,w,h)
  if(fac===3&&s.id===1&&z<.65){
    const b=-Math.round(24*z)
    rect(-1,b,2,2,'#fff4ff');rect(-2,b+2,4,1,'#d87bff')
  }
  if(s.build.w.includes('w6')){
    ctx.save();ctx.rotate(s.turret-s.angle-PI/2);ctx.scale(z,z)
    const recoil=(s.cool.w6||0)>.15?2:0
    circle(0,0,6,'#263341',true);circle(0,0,5,'#8392a1',true);circle(0,0,4,'#384759',true)
    rect(-3,-3,8,2,trim);rect(-3,2,8,2,trim);rect(1-recoil,-1,13,3,'#84919c')
    rect(2-recoil,-1,11,1,white);rect(6-recoil,-2,3,5,'#536378');rect(12-recoil,-2,3,5,trim);ctx.restore()
  }
  if(s.flash>0){ctx.globalAlpha=.6;rect(-2,-2,5,5,white);ctx.globalAlpha=1}
  for(let i=0;i<(integrity<11?7:integrity<26?5:integrity<51?3:integrity<76?1:0);i++){
    let u=(i%2?1:-1)*w*.11,v=((i*7)%15-5)*z
    rect(u,v,3,3,'#342a30');if(integrity<52&&Math.sin(time*34+i)>.4)rect(u,v,2,2,i%2?gold:red)
  }
  ctx.restore()
  if(x>=0&&x<=540&&y>=0&&y<=360&&(state==='fight'||state==='resolve')&&!s.dummy&&mode!=='academy'){
    const mark=pilotName(s.team),y0=clamp(y-Math.max(w,h)*.56-16,2,345),x0=clamp(x,13,526)
    const width=mark.length*6+5
    rect(x0-width/2,y0,width,11,'#010518ce');label(mark,x0,y0+2,side(s.team))
    rect(x0-2,y0+11,5,1,side(s.team));rect(x0,y0+12,1,1,side(s.team))
  }
  for(let i=0;i<s.lit.length;i++){
    const power=s.lit[i]*4
    if(power<=0)continue
    let bounds=s.id===0?[0,PI,TAU]:s.id===1?[0,PI/2,PI,1.5*PI,TAU]:[0,1.95,TAU-1.95,TAU]
    ctx.globalAlpha=power*(s.armor[i]<2?.65+.34*Math.sin(time*89):1)
    for(let a=bounds[i];a<=bounds[i+1];a+=.022){
      let u=(w/2+5)*Math.sin(a),v=-(h/2+4)*Math.cos(a)
      const r=s.angle+PI/2,X=x+u*Math.cos(r)-v*Math.sin(r),Y=y+v*Math.cos(r)+u*Math.sin(r)
      rect(X-1,Y-1,3,3,'#1761ee');rect(X,Y,1,1,'#b4fdff')
    }
    ctx.globalAlpha=1
  }
}

function battle(game,sec){
  viewport(game,sec);field(camera.x,camera.y,game.time)
  ctx.save();ctx.beginPath();ctx.rect(0,0,540,360);ctx.clip()
  if(rumble&&prefs.shake)ctx.translate(Math.round(Math.sin(clock*143)*rumble*8),Math.round(Math.cos(clock*138)*rumble*8))
  skyArt(game)
  paintWorld(game,false)
  burstArt(sec);ctx.restore();cockpit(game)
  if(game.time<1&&game.after===null&&state==='fight'&&mode!=='academy')label('ENGAGE',270,14,white,2)
  hazardHUD(game)
  if(game.after!==null){
    const lost=game.losses.filter(o=>game.time-o.at<=3.01)
    lost.forEach((q,i)=>{
      const text=pilotName(q.team)+' '+teamName(q.team)+' '+hulls[q.id].name+' LOST'
      const y=20+i*13
      rect(165,y-2,210,11,'#050910db');label(text,270,y,side(q.team))
    })
  }
  if(game.opts.practice){
    if(game.ships[0].hp<=0)label(game.opts.respawn?'REBUILDING':'ESC TO REFIT',270,164,gold,2)
    for(const s of game.ships.slice(1))if(s.hp>0&&!hidden(s)){
      const [x,y]=point(s)
      if(x<6||x>534||y<6||y>354)rect(clamp(x,4,532),clamp(y,4,352),3,3,s.dummy?orange:red)
    }
  }
}
function paintWorld(game,mini){
  const z=camera.z
  for(let b of game.bodies){
    let [x,y]=point(b),d=b.r*z*2
    sprite(b.type===6&&game.theme?12+game.theme:b.type,x,y,d,d*(b.g?1:.83),b.g?0:b.x/200+game.time*.13)
  }
  for(let p of game.shots){
    let [x,y]=point(p),a=Math.atan2(p.vy,p.vx)
    ctx.save();ctx.translate(x,y);ctx.rotate(a)
    if(p.id==='w9'){
      const size=Math.max(.41,z*.87)
      ctx.scale(size,size)
      const rim=['#71d6ff','#ff4235','#92eb43','#c876ff'][faction[p.owner?1:0]]
      const lit=Math.sin(p.age*(p.chase?24:8))>0?1:0
      for(let j=0;j<4;j++){
        rect(-2,-8,4,5,rim);rect(-1,-8,2,2,white);ctx.rotate(PI/2)
      }
      circle(0,0,6,rim,true);circle(0,0,4,'#102333',true)
      rect(-2,-2,4,4,lit?'#ff2821':'#7b1315')
      if(lit)rect(-1,-1,2,2,'#ff8277')
      if(p.chase)rect(-10,-1,4+lit*2,2,gold)
    }else if(p.id==='w17'){
      ctx.scale(Math.max(.35,z),Math.max(.35,z))
      rect(-32,-1,29,2,'#ff6b2a');rect(-19,-1,18,2,gold)
      rect(-6,-3,10,6,'#b36936');rect(-4,-2,11,4,'#ffe394');rect(2,-1,7,2,white)
    }else if(p.id==='w11'){
      const R=Math.max(3,z*(6+13*Math.max(0,1-p.age/p.life)))
      circle(0,0,R,p.faded?'#7c48bf66':'#c258ff77',true);circle(0,0,R*.72,p.faded?'#673394':'#ba57ff',true)
      circle(0,0,R*.38,p.faded?'#ac73db':white,true)
    }else if(p.id==='a8'){
      for(let j=0;j<14;j++)rect(5-j,Math.sin(j*1.5+clock*36)*2,2,2,j%3?'#32fbff':white)
    }else if(p.id==='w10'||p.id==='w4'){
      circle(0,0,Math.max(3,p.r*z),p.id==='w10'?chargeHue(p.chargeFraction??0):p.id==='w4'?ice:p.faded?'#572d8c':'#cc64ff',true);circle(0,0,Math.max(1,p.r*z*.55),p.faded?'#9450bf':white,true)
      if(p.id==='w4'&&game.ships.some(s=>s.team!==p.owner&&!hidden(s)&&frame(s,p).d<85))circle(0,0,8,white)
    }else if(p.id==='w1'||p.id==='w12'){
      const aft=p.id==='w12'
      ctx.scale(Math.max(.42,z),Math.max(.42,z));rect(-23-Math.random()*3,-1,21,2,aft?gold:'#3aaaff');rect(-10,0,7,1,white)
      rect(-6,-2,3,5,aft?orange:red);rect(-5,-1,10,3,'#687886')
      rect(-5,-1,10,2,aft?'#aebac7':white);rect(3,-1,2,3,aft?orange:red)
      rect(5,-1,2,3,white);rect(7,0,2,1,white)
    }else if(p.id==='w2'){
      let r=Math.max(3,p.r*z)
      rect(-r*3,-1,r*3,3,red);rect(-2*r,-2,r*2,4,gold)
      for(let j=-r;j<=r;j++){let w=Math.sqrt(r*r-j*j);rect(-w,j,2*w,1,'#ff7626')}
      rect(-r*.78,-r*.78,1.56*r,1.56*r,gold);rect(-r*.5,-r*.5,r,r,white)
    }else if(p.id==='w7'){
      const radius=Math.max(1.35,p.r*z)
      rect(-radius*2.6,-.5,2*radius,1,side(p.owner))
      circle(0,0,radius,side(p.owner),true)
      circle(0,0,Math.max(.8,radius*.60),white,true)
    }else if(p.id==='w14'){rect(-2,0,3,1,side(p.owner));rect(0,0,1,1,white)}else{rect(-4,0,6,2,side(p.owner));rect(0,0,3,2,white)}
    ctx.restore()
  }
  for(const l of game.lines){
    const [x,y]=point(l)
    if(l.flame){
      ctx.save();ctx.translate(x,y);ctx.rotate(l.a)
      const reach=l.d*z,phase=game.time-l.left
      for(let i=0;i<67;i++){
        const f=(i*.618034+phase*2.85+1)%1
        const a=l.spread*Math.sin(i*8.3+phase*15)*(.68+.31*Math.cos(i*2.67))
        const w=Math.max(1,Math.round(z*(10-8*f)*(1+.34*Math.cos(phase*38+i))))
        ctx.globalAlpha=(.92-.65*f)*l.left/.025
        rect(reach*f*Math.cos(a),reach*f*Math.sin(a)-w/2,w*1.6,w,f<.27?'#fff6a1':f<.58?'#ffd23a':f<.8?'#ff7717':'#ff3714')
      }
      ctx.restore();continue
    }
    ctx.globalAlpha=l.left/.075
    ctx.save();ctx.translate(x,y);ctx.rotate(l.a);rect(0,-l.width/2,l.d*z,l.width,l.color);ctx.restore()
  }
  ctx.globalAlpha=1
  for(const w of game.waves)if(w.r>0){
    const [x,y]=point(w),r=w.r*z
    if(w.id==='a12'){
      const progress=w.r/w.max
      ctx.save()
      // A hot pressure front with irregular tongues of fire and radial sparks.
      ctx.globalAlpha=(1-progress)**.45
      ctx.lineWidth=Math.max(2,z*11*(1-progress))
      circle(x,y,r,'#ff281a')
      ctx.lineWidth=Math.max(1,2*z);circle(x,y,r*.98,'#ffb142')
      for(let i=0;i<94;i++){
        const a=i*TAU/94,seed=Math.sin(47*i+1)**2
        const d=r*(.74+.24*seed)
        ctx.save();ctx.translate(x,y);ctx.rotate(a)
        const reach=(.05+seed*.26)*r,thick=Math.max(1,z*(1-progress)*(3+seed*7))
        rect(d-reach,-thick/2,reach,thick,i%3?'#e54115':'#ff7514')
        rect(d-reach*.6,-thick*.27,reach*.6,Math.max(1,thick*.54),i%4?'#ffae24':'#ffed92')
        if(i%3===0)rect(d+4*z,-1,Math.max(1,reach*.14),1,'#fff1a1')
        ctx.restore()
      }
      if(progress<.47)circle(x,y,(.47-progress)*w.max*z*.6,'#fff7cc',true)
      ctx.restore()
    }else if(w.visual)circle(x,y,r,red)
    else {ctx.save();ctx.lineWidth=Math.max(2,z*12);circle(x,y,r,'#307cee77');ctx.lineWidth=2;circle(x,y,r,ice);ctx.restore()}
  }
  for(let s of game.ships)if(s.hp>0)pilotArt(s,game.time)
  if(!mini)for(let p of particles){
    const [x,y]=point(p)
    ctx.globalAlpha=Math.min(1,p.left*5);rect(x,y,p.r,p.r,p.color)
  }
  ctx.globalAlpha=1
  
}
Object.assign(glyphs,{'%':'11120204080911',',':'00000000000604',"'":'04040800000000','(':'02040808080402',')':'08040202020408','*':'00150e1f0e1500'})
const names=factions.map(f=>f.name),side=i=>i?'#ffab50':'#7cdeff',teamName=i=>names[faction[i?1:0]]
const pilotName=i=>mode==='online'?i?'FOE':'YOU':i?solo?'CPU':'P2':'P1'
const fullName=i=>mode==='online'?online.names[i]:pilotName(i)
const dim='#a0afc2',jade='#87f79e',paper='#e6d8b9',orange='#ffb452'

function circle(x,y,r,color,fill=false){
  if(!(r>0))return
  ctx.beginPath();ctx.arc(x,y,r,0,TAU)
  if(fill){ctx.fillStyle=color;ctx.fill()}else{ctx.strokeStyle=color;ctx.stroke()}
}

function shortName(id){
  return ({w17:'HOWITZER',w1:'MISSILE',w2:'FUSION',w3:'AUTO LASER',w4:'FRAG',w6:'TURRET',w7:'SCATTER',w8:'FLAME',w9:'MINES',w10:'CHARGE',w11:'PLASMA',w12:'REAR',w13:'BEAM',w14:'TWINS',w15:'RAM',a16:'PT DEF',a1:'CLOAK',a3:'TRACTOR',a7:'REPULSOR',a8:'DISRUPT',a11:'BARRIER',a12:'DETONATE',a13:'OMNI',a14:'SUPERCHG'})[id]
}

function txt(t,x,y,col=white,size=2,align='left'){label(String(t).toUpperCase(),x,y,col,size,align)}

function button(t,x,y,w,h,fn,col=paper,size=2){
  const over=fn&&hot(x,y,w,h,fn),base=!fn?'#283340':over?'#fff6de':col,d=Math.min(7,Math.floor(h/6))
  rect(x+4,y+h-3,w-8,6,'#020306')
  rect(x+d,y,w-2*d,h,base);rect(x,y+d,w,h-2*d,base)
  for(let i=0;i<d;i++)rect(x+d-i,y+i,w-2*d+2*i,h-i*2,base)
  rect(x+d,y,w-2*d,2,'#ffffff73');rect(x+d,y+h-4,w-2*d,4,'#00000045')
  rect(x,y+d,3,h-2*d,'#ffffff4c');rect(x+w-3,y+d,3,h-2*d,'#00000036')
  label(t,x+w/2,y+Math.floor((h-size*7)/2)-1,fn?'#070c15':dim,size,'center',0,size>2?1:0)
}

function deepSpace(){
  ctx.save();ctx.scale(2,2);field(clock*35,clock*-9,clock);ctx.restore()
  const v=ctx.createRadialGradient(890,685,15,900,685,875)
  v.addColorStop(0,'#16475275');v.addColorStop(.5,'#211e3b50');v.addColorStop(1,'#00000a50')
  rect(0,0,1280,720,v)
}

function insignia(id,x,y,k=1){
  if(id<2){
    // Use the original star and rising sun from their wordmarks.
    ctx.save();ctx.globalCompositeOperation='lighten'
    if(id===0)ctx.drawImage(sprites[10],44,5,103,64,x-13*k,y-8*k,26*k,16*k)
    else ctx.drawImage(sprites[11],56,7,123,57,x-13*k,y-6*k,26*k,12*k)
    ctx.restore();return
  }
  const rows=id===2?[
    '.....x.....','....xxx....','....xxx....','.xx..x..xx.','x..x.x.x..x',
    'x...xxx...x','.....x.....','...xxxxx...','....xxx....','.....x.....','.....x.....'
  ]:[
    '.....x.....','....x.x....','...x...x...','..x.....x..','.x.......x.',
    'xxxxxxxxxxx','.x...x...x.','..x..x..x..','...x.x.x...','....xxx....','.....x.....'
  ]
  rows.forEach((row,j)=>[...row].forEach((c,i)=>{if(c!=='.')rect(x+(i-5)*k,y+(j-5)*k,k,k,c==='o'?white:factions[id].color)}))
}
function logo(id,x,y,k=1){
  if(id>=2){
    // Draw the crest and lettering on integral pixel boundaries at every UI scale.
    const step=Math.max(1,Math.round(5*k)),height=11*step
    const col=Math.round(x+(60*k-height)*.5),row=Math.round(y+(65*k-height)*.5)
    insignia(id,col+5*step,row+5*step,step)
    ctx.drawImage(sprites[id+27],Math.round(x+72*k),Math.round(y),Math.round(244*k),Math.round(64*k))
    return
  }
  ctx.save();ctx.globalCompositeOperation='lighten'
  const width=id?316:414
  ctx.drawImage(sprites[10+id],id?46:41,5,width,65,x,y,width*k,65*k)
  ctx.restore()
}

function home(){
  deepSpace()
  sprite(6,1194,852,1110,1108,-.08)
  const shade=ctx.createLinearGradient(822,353,1090,758)
  shade.addColorStop(0,'#02031100');shade.addColorStop(.42,'#02021760');shade.addColorStop(1,'#01010aea')
  rect(0,280,1280,440,shade)
  const chrome=['#edffff','#cee6f5','#b7ddff','#6ba9d6','#fef9da','#f3b458','#e77332']
  label('STAR',61,113,white,8,'left',2,2)
  label('SKIRMISHERS',46,194,'#582e27',12,'left',3,2)
  label('SKIRMISHERS',46,187,chrome,12,'left',3,2)
  for(let i=0;i<2;i++){
    ctx.save()
    ctx.translate(i?1028:738,(i?239:412)+Math.sin(clock*.86+3*i)*5)
    ctx.rotate(i?4.21:1.05)
    for(let k=1;k<46;k++){
      const a=(1-k/46)
      ctx.globalAlpha=a*a
      const w=(5+Math.cos(k*2+clock*25))*a
      rect(-w*3,62+k*3,6*w,4,i?red:'#177aff');rect(-w,62+k*3,2*w,4,i?gold:ice)
      if(k<19)rect(-2,62+k*3,5,3,white)
    }
    ctx.globalAlpha=1;shipSprite(i,0,0,0,55,145);ctx.restore()
  }
  ;[['ONLINE DUEL','online'],['LOCAL PLAY','local'],['OTHER GAME MODES','modes'],['TUTORIAL','academy'],['SETTINGS','settings']].forEach(([name,dest],i)=>{
    button(name,53,318+i*70,449,55,()=>dest==='online'?openOnline():go(dest),i<2?ice:paper,3)
  })
  feedbackMenu()
  rect(0,680,1280,40,'#030612');rect(30,680,1220,2,paper)
  txt('2264',39,693,paper);txt('V 1.13',1240,693,paper,2,'right')
  if(hot(515,683,250,37,mute))rect(539,689,202,24,edge)
  label('M / SOUND '+(soundOn?'ON':'OFF'),640,694,dim,2)
}

// Each edge cue is based on the pilot's nearest wrapped copy of the body.
// Cache forecasts between observation frames, never across concealment.
function hazardHUD(g){
 const markers=[]
 for(const s of g.ships){
   if(s.hp<=0||s.exited||solo&&s.team||!solo&&hidden(s)){s.warning=null;continue}
   if(!s.warning||g.time-s.warning.at>=.075){
     s.warning={hit:forecast(s,g.bodies),at:g.time}
   }
   const [sx,sy]=point(s)
   for(const b of g.bodies){
     if(!b.g)continue
     const moon=b.type===7,r=frame(s,b),x=sx+r.x*camera.z,y=sy+r.y*camera.z
     const eta=s.warning.hit?.type===b.type?s.warning.hit.time-(g.time-s.warning.at):Infinity
     const level=eta<=1?3:eta<=2.5?2:1
     const visible=x>=0&&x<=540&&y>=0&&y<=360
     if(level===1&&(r.d>(moon?350:650)||visible))continue
     const u=Math.cos(r.a),v=Math.sin(r.a)
     const len=Math.min(((u>=0?519:21)-clamp(sx,21,519))/(u||.00001),((v>=0?344:16)-clamp(sy,16,344))/(v||.00001))
     let X=clamp(sx+len*u,21,519),Y=clamp(sy+len*v,16,344)
     const near=markers.find(m=>m.moon===moon&&dist(m.X-X,m.Y-Y)<36)
     if(near){near.players.push(s.team);near.level=Math.max(level,near.level)}
     else markers.push({X,Y,moon,level,players:[s.team],a:r.a})
   }
 }
 if(markers.some(m=>m.level===3)){
   if(!g.soundLatch&&g.time>=(g.chirp||0)){tone(970,540,.14,.065,'sine');g.chirp=g.time+1.2}
   g.soundLatch=true
 }else g.soundLatch=false
 const placed=[]
 for(let m of markers.sort((a,b)=>b.level-a.level)){
   let {X,Y,a,moon,level,players}=m
   const bottom=Y>180,right=X>270
   for(let j=0;j<4&&placed.some(([x,y])=>Math.abs(X-x)<43&&Math.abs(Y-y)<32);j++){
     if(Y===16||Y===344)X+=right?-44:44
     else Y+=bottom?-33:33
   }
   placed.push([X,Y])
   const color=[null,'#ffe575','#ff942e','#ff4242'][level]
   const pulse=level===1?1:.72+.28*Math.cos(clock*(level===3?17:6))
   ctx.save();ctx.translate(Math.round(X),Math.round(Y));ctx.globalAlpha=pulse
   rect(-19,-14,39,29,'#020817db')
   ctx.save();ctx.rotate(a);for(let j=0;j<5;j++)rect(10+j,-4+j,1,9-j*2,color);ctx.restore()
   circle(0,-3,moon?4:6,color,true)
   if(moon)circle(2,-5,3,dark,true)
   else {rect(-8,-4,17,2,dark);rect(-8,-3,17,1,color)}
   ctx.globalAlpha=1
   players.forEach((i,j)=>label(pilotName(i),players.length===2?j?8:-8:0,6,side(i)))
   ctx.restore()
 }
}
