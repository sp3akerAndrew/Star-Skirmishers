const lessons=[
 ['FLIGHT','Turn around and thrust to brake.'],
 ['GUNNERY','Use Twin Guns, then Fusion.'],
 ['BATTERY','Drain your battery and recharge it.'],
 ['GRAVITY','Clear a rock and skim the planet.'],
 ['DEFENSE','Turn your shields and zap a missile.'],
 ['DESIGN','Arm a ship with 1,000 credits.'],
 ['HYPERJUMP','Jump out and deploy a reserve.'],
 ['FIRST DUEL','Defeat a rookie pilot.']
]
let training=null,completed=getLocal('academy',[])
function academyMenu(){
  shadeTitle('2264 FLIGHT ACADEMY','SELECT ANY LESSON / ESC FOR TRAINING OPTIONS / TAB FOR KEYS')
  lessons.forEach(([title,sub],i)=>{
    const x=86+568*(i%2),y=191+Math.floor(i/2)*98
    const over=hot(x,y,537,84,()=>lessonStart(i))
    panel(x,y,537,84,over?white:edge,over?'#214365':'#101d2f')
    txt('0'+(i+1)+'  '+title,x+18,y+15,completed.includes(i)?jade:ice,3)
    if(completed.includes(i))txt('PASS',x+460,y+18,jade)
    txt(sub,x+20,y+51,paper,2)
  })
  button('BACK',228,604,300,47,()=>go('home'))
  button('FLIGHT GUIDE',718,604,331,47,()=>go('guide'),ice)
}
function outfit(id,seq){
  const f=fleet(9999);f.cash=9999;purchase(f,0,id)
  for(const k of seq.split(' ').filter(Boolean))changeLevel(f,0,k)
  return f
}
function place(s,x,y,a=0,vx=0,vy=0){
  Object.assign(s,{x,y,angle:a,vx,vy,steerTime:0,assist:0,wake:0,locked:false,approach:false})
}
function lessonStart(i){
  if(i>=8){go('academy');return}
  mode='academy';solo=true;record=[];faction=[0,1];dock=0;matchLen=1;modal=''
  training={i,stage:0,passed:false,failed:false,secs:0}
  particles.length=0
  if(i===5){fleets=[fleet(2000,1)];fleets[0].cash=1000;startBay(0);return}
  const left=outfit(i===4?1:2,i===4?'a16 s7 s7':i===7?'w14 w2 s7 s4 s1':'w14 w2')
  const right=outfit(i===7?0:1,i===4?'w1':i===7?'w2':'w14')
  if(i===6){purchase(left,1,2);changeLevel(left,1,'w1')}
  fleets=[left,right]
  game=duel(fleets,[0,0],99,{planet:i===3,moon:false,rocks:0})
  const [s,t]=game.ships
  place(s,900,955);place(t,1170,955,PI)
  if(i!==7)t.dummy=true
  if(i===1)t.hp=24
  if(i===3){
    place(s,980,805);place(t,1550,805);t.dummy=true
    game.bodies.push({x:1160,y:805,type:9,hp:24,r:17,g:0,vx:0,vy:0})
  }
  if(i===4){place(t,1290,955,PI);s.invincible=true}
  if(i===6){place(t,1180,955,PI);t.dummy=false;left.ships[0].name='CADET'}
  if(i===7){t.hp=55;place(t,1325,955,PI)}
  camera.z=.78;go('fight')
}
function passLesson(){
  const i=training.i
  if(!completed.includes(i))completed.push(i)
  storeLocal('academy',completed)
  training.passed=true;tone(330,670,.25,.06);go('lesson')
}
function lessonScreen(){
  const {i,passed,failed}=training
  const next=()=>lessonStart(i+1)
  modeMenu(passed?'LESSON COMPLETE':failed?'TRY AGAIN':'TRAINING PAUSED',lessons[i][0]+' / '+(i+1)+' OF 8',[
    [passed?i===7?'GRADUATE':'NEXT LESSON':failed?'RETRY':'RESUME',passed?next:failed?()=>lessonStart(i):()=>go(i===5?'bay':game.need.length?'deploy':'fight')],
    ['RESTART LESSON',()=>lessonStart(i)],['SKIP LESSON',next]
  ],'academy')
}
function trainStep(input){
  const u=training,[s,t]=game.ships,i=u.i
  u.secs+=dt
  const ai=i===7?autopilot(game,1,0):[]
  if(i===6)ai[3]=game.time>1.6&&game.time%1.7<.03
  if(i===4){
    if(!game.shots.length&&game.time>=(u.next||0)){
      const a=frame(t,s).a
      game.shots.push({x:t.x,y:t.y,vx:175*Math.cos(a),vy:175*Math.sin(a),owner:1,id:'w1',r:5,l:1,age:0,max:1,hp:1,dmg:7,life:5,remaining:780})
      u.next=game.time+2.7
    }
    input[0]=false
  }
  if(i===3&&u.stage===0)input[0]=false
  if(i===1){
    if(!u.stage)input[4]=false
    else input[3]=false
  }
  game.step([input,ai])
  const v=dist(s.vx,s.vy)
  if(i===0){
    if(!u.stage&&v>120){u.stage=1;u.heading=s.angle}
    if(u.stage===1&&Math.abs(diff(s.angle-u.heading,TAU))>2.5)u.stage=2
    if(u.stage===2&&v<65&&input[0])return passLesson()
  }
  if(i===1&&t.hp<=0){
    if(u.stage)return passLesson()
    u.stage++;t.hp=25;t.down=false;game.after=null;game.losses=[];game.done=false;game.shots.length=0;s.energy=100
    place(s,900,955);place(t,1170,955,PI)
  }
  if(i===2){if(s.energy<25)u.stage=1;if(u.stage&&s.energy>=75)return passLesson()}
  if(i===3){
    if(!game.bodies.some(o=>!o.g)&&!u.stage){
      u.stage=1;place(s,1130,775,0,160)
    }
    if(s.wake>0)return passLesson()
  }
  if(i===4){
    if(!u.stage&&s.armor.some(v=>v<4))u.stage=1
    if(u.stage===1&&s.armor.filter(v=>v<4).length>1)u.stage=2
    if(u.stage===2&&game.events.some(e=>e.kind==='spark'))return passLesson()
  }
  if(i===6&&game.need.includes(0)&&s.hp>0)return deployScreen(0,true)
  if(i===7&&t.hp<=0&&s.hp>0)return passLesson()
  if(game.done||s.hp<=0){u.failed=true;go('lesson')}
}
function trainingHUD(){
  const {i,stage}=training,k=j=>binding(0,j)
  const messages=[
    [k(0)+' THRUST TO ACCELERATE',k(1)+' OR '+k(2)+' TURN TO FACE BACKWARD',k(0)+' BRAKE BY THRUSTING AGAINST DRIFT'],
    [k(3)+' FIRE TWIN GUNS AT THE DRONE',k(4)+' NOW USE FUSION'],
    [k(3)+' HOLD TO EMPTY THE RED BATTERY','RELEASE FIRE AND RECHARGE TO 75'],
    [k(4)+' BREAK THE ROCK WITH FUSION',k(0)+' THRUST EAST NEAR THE PLANET / LOOK FOR A WAKE'],
    ['LET A MISSILE HIT YOUR FRONT SHIELD',k(1)+' OR '+k(2)+' TURN A FRESH SECTOR TOWARD THE NEXT SHOT',k(7)+' ZAP THE NEXT MISSILE WHEN CLOSE'],
    [],['HOLD '+k(9)+' FOR 0.4 S / DRIFT FOR THE REST OF THE 5 S JUMP'],
    [k(3)+' TWIN GUNS / '+k(4)+' FUSION / DEFEAT THE ROOKIE']
  ]
  panel(105,18,874,62,edge,'#051326eb')
  label('ACADEMY 0'+(i+1)+' / '+lessons[i][0],542,27,gold,2)
  label(messages[i][stage],542,55,white,2)
}
const tactics={
 w1:'Lead the target until guidance unlocks at level 3.',
 w2:'Close the gap before firing this heavy bolt.',
 w3:'Hold while circling. It can track behind your ship.',
 w4:'Tap again near a target to detonate the shell.',
 w6:'Circle an opponent while the gun tracks independently.',
 w7:'Shoot point blank to land more pellets.',
 w8:'Follow a slow target through a turn to keep it burning.',
 w9:'Lay a trap along a likely route past the planet.',
 w10:'Release on blue for a full charge or fire early.',
 w11:'Force slow ships to turn. Old plasma deals half damage.',
 w12:'Punish a pursuer. Turn back when it breaks away.',
 w13:'Keep your nose on the target. There is no flight delay.',
 w14:'Use short bursts to strip directional shields.',
 w15:'Strike after a flyby for more closing speed.',
 a16:'Zap a missile or a small rock. Beams get through.',
 a1:'Break a guidance lock. Firing a weapon reveals you.',
 a3:'Pull a light ship closer or spoil its flyby.',
 a7:'Time the wave to clear incoming fire.',
 a8:'Spin an opponent to interrupt a firing pass.',
 a11:'Hold just before impact. Release to recover energy.'
}
let preview=null
function demo(id,x,y,w,h){
  const now=clock%3.8
  if(!preview||preview.key!==id||now<preview.last){
    const g=duel([outfit(0,id),outfit(2,'w1')],[0,0],337,{planet:false,rocks:0})
    const [a,b]=g.ships
    const distance=({w15:90,w8:100,w3:155,w7:182,a7:150,w9:165})[id]||305
    place(a,100,400,['w12','w9'].includes(id)?PI:0,id==='w15'?65:0)
    place(b,100+distance,400,PI,id==='w9'?-60:0,id==='w11'?41:0)
    a.invincible=b.invincible=true
    preview={g,key:id,last:0}
  }
  const p=preview,g=p.g
  p.last=now
  while(g.time<now&&!g.done&&!g.need.length){
    const a=[],b=[],t=g.time
    a[id[0]==='a'?7:3]=t>.3&&(id==='w10'?t<2.5:id==='w4'?t<.42||t>.95&&t<1.03:id==='a16'?t>.85&&t<1.25:id==='w9'?t<.5:t<2.55)
    b[3]=['a16','a11','a7'].includes(id)&&t>.42&&t<.6
    g.step([a,b]);g.events.length=0
  }
  panel(x,y,w,h,edge,'#01050e')
  ctx.save();ctx.beginPath();ctx.rect(x+2,y+2,w-4,h-4);ctx.clip()
  ctx.translate(x+w/2,y+h/2);ctx.scale(w/425,w/425);ctx.translate(-270,-180)
  const old=camera;camera={x:250,y:400,z:1}
  paintWorld(g,true);camera=old;ctx.restore()
}
