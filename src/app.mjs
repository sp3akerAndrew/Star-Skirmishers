const pendingKeys=new Set()
debugLevel=debugNames[getLocal('debug',0)]?+getLocal('debug',0):0
const particles =[],keys=new Set (),main=document.querySelector('main')
let audio

function unlock(){
  if(!window.AudioContext)return
  if(!audio)try{audio=new window.AudioContext();loadSounds()}catch{return}
  if(audio.state==='suspended')audio.resume().catch(()=>{})
}

function tone(hz,to,dur,vol,shape ='triangle'){
  if(!audio||!soundOn||!prefs.sound)return
  const a=audio,o=a.createOscillator(),g=a.createGain(),t=a.currentTime
  o.type=shape;o.frequency.setValueAtTime(hz,t);o.frequency.exponentialRampToValueAtTime(to,t+dur)
  g.gain.setValueAtTime(Math.max(.0001,vol*prefs.sound/100),t);g.gain.exponentialRampToValueAtTime(.0001,t+dur)
  o.connect(g);g.connect(a.destination);o.start();o.stop(t+dur)
}

function mute(){soundOn=!soundOn;tone(540,380,.12,.05)}

let soundOn=true,solo=true,state='home',lastScreen,pausedAt,game,clock=0,accum=0,previous=0,timer=0
let faction=[0,1],fleets,record=[],ledger=[],queue=[],open=[],style=0,seen,hand,advance,deploying=false,capture=null
const defaults=[['KeyW','KeyA','KeyD','KeyF','KeyG','KeyH','KeyT','KeyV','KeyB','Digit1','KeyC','KeyS'],
['ArrowUp','ArrowLeft','ArrowRight','Numpad4','Numpad5','Numpad6','Numpad8','Numpad1','Numpad2','NumpadSubtract','Numpad3','ArrowDown']]
let bindings=clone(defaults)
try{
  const saved=JSON.parse(localStorage.getItem('ss11-bindings'))
  if(saved?.length===2&&saved.every(row=>[10,11,12].includes(row.length)&&row.every(k=>typeof k==='string'))){
    const taken=new Set(saved.flat())
    for(const [i,row] of saved.entries())while(row.length<12){
      const key=[defaults[i][row.length],'KeyZ','KeyX','KeyQ','Digit9','KeyU'].find(k=>!taken.has(k))
      row.push(key);taken.add(key)
    }
    if(!taken.has(undefined)&&taken.size===24&&!['Escape','Tab','KeyM','Backquote'].some(key=>taken.has(key)))bindings=saved
  }
}catch{}

function binding(i,k){
  const code=bindings[i][k]||extraKeys[k-12]||'?'
  const compact={Mouse0:'LMB',Mouse1:'MMB',Mouse2:'RMB',Mouse3:'MB4',Mouse4:'MB5',Space:'SPACE',Backspace:'BKSP',BracketLeft:'LBRK',BracketRight:'RBRK',ControlLeft:'LCTRL',ControlRight:'RCTRL',Semicolon:'SEMI',Backslash:'BSL',Slash:'SL',Period:'DOT',Comma:'CMMA',Quote:'QUOT',Backquote:'TICK',CapsLock:'CAPS',Delete:'DEL',NumpadAdd:'N+',NumpadSubtract:'N-',NumpadEnter:'NENT',NumpadDecimal:'N.',AltLeft:'LALT',AltRight:'RALT'}
  return compact[code]||code.replace(/^Key|^Arrow|^Digit/,'').replace('Numpad','N').replace('ShiftLeft','LSHFT').replace('ShiftRight','RSHFT').toUpperCase()
}

function saveKeys(){extraKeys=availableExtras();try{localStorage.setItem('ss11-bindings',JSON.stringify(bindings))}catch{}}

function bind(code){
  const [i,j]=capture
  for(const row of bindings){
    const k=row.indexOf(code)
    if(k>=0)row[k]=bindings[i][j]
  }
  bindings[i][j]=code;capture=null;saveKeys()
}
const held=k=>keys.has(k)||pendingKeys.has(k)

function readKeys(i){
  const row=bindings[i].map((k,j)=>held(k)||solo&&held(bindings[1][j])||held(i+'touch'+j))
  if(i||solo)for(let j=0;j<2;j++){
    const code=['KeyK','KeyL'][j]
    if(!bindings.some(r=>r.includes(code))&&held(code))row[j+3]=true
  }
  if(mode==='sandbox')row.push(...extraKeys.map(held))
  return row
}

const spareKeys=['KeyQ','KeyE','KeyR','KeyY','KeyU','KeyI','KeyO','KeyP','KeyJ','KeyN','KeyX','KeyZ','KeyC','Space',
  ...'ABCDEFGHIJKLMNOPQRSTUVWXYZ'.split('').filter(c=>!['K','L','M'].includes(c)).map(c=>'Key'+c),
  ...'1234567890'.split('').map(n=>'Digit'+n),'Comma','Period','Slash','Minus','Equal','Semicolon']
function availableExtras(){return Array.from(new Set(spareKeys)).filter(k=>!bindings.some(r=>r.includes(k))).slice(0,17)}
let extraKeys=availableExtras()
// Something on the screen may have changed.
let redraw=true
function go(next){
  redraw=true
  if(['results','over','online','home'].includes(next))sendLog()
  if(next==='launch'||next==='home'||next==='fight'&&state!=='pause'){bursts=[];rumble=0}
  if(next==='home'){if(mode==='online')closeOnline();mode='standard';matchLen=5;options={};returnRange=false;modal='';game=null;training=null}
  state=next;targets=[];keys.clear();pendingKeys.clear();accum=0
  // The online fight does not wait, so a key held since the countdown counts at once.
  if(mode==='online'&&next==='fight')for(const code of pressed)keys.add(code)
  main.classList.toggle('live',state==='fight'&&solo)
  note.hidden=state!=='report'
  // After the click that led here, which would move the focus away again.
  if(state==='report')setTimeout(()=>note.focus())
}

function controls(){lastScreen=state==='fight'?(mode==='academy'?'lesson':'pause'):state;if(state==='fight')pausedAt='fight';capture=null;go('controls')}

let selections=[0,-1],drafts=[],releaseQueue=[],replacementSlots={}
function choose(vsCpu){solo=vsCpu;selections=[0,solo?-1:1];go('choose')}
function leaveChoice(){if(mode==='online')return pause();go(mode!=='standard'?'config':solo?'skill':'local')}
function pickSide(i,n){selections[i]=n;tone(260+i*120,370+80*n,.07,.025)}
function startSelected(){if(mode==='online')return onlinePick();start(...selections)}

function start(first,second=solo?-1:1){
  selections=[first,second]
  modal='';intel=[{},{}];faction=[first,second===-1?Math.floor(Math.random()*4):second];record=[];ledger=[]
  fleets=[0,1].map(i=>fleet(options.cap,options.slots,false,faction[i]))
  if(mode==='sandbox'){
    fleets[0]=fleet(99999,1,options.free,first);fleets[0].cash=99999;startBay(0);return
  }
  style=Math.floor(Math.random()*strategies.length);seen=new Set()
  nextRound()
}

function nextRound(){
  game=null;open=[]
  fleets.forEach((f,i)=>f.cash+=!ledger.length&&mode==='custom'?options.credits:income(ledger,i))
  if(solo)buildCPU(fleets[1],style,ledger.length+1,seen,levelAI)
  if(solo)open[1]=fleets[1].ships.findIndex(Boolean)
  queue=solo?[0]:record.length%2?[1,0]:[0,1]
  drafts=[];replacementSlots={};nextPilot()
}

function nextPilot(){
  if(!queue.length){go('ready');return}
  const i=queue.shift()
  handoff(i,()=>startBay(i),'DESIGN BAY')
}

function handoff(i,fn,where){
  if(solo)return fn()
  hand={i,fn,where};go('pass')
}

function deployScreen(i,mid){
  dock=i;deploying=mid
  selectShip(mid?game.reserves(i)[0].slot:fleets[i].ships.findIndex(Boolean))
  go('deploy')
}

function dispatch(){
  if(mode==='online')return onlineDispatch()
  if(mode==='academy'&&deploying){if(game.replace(0,shipIndex))passLesson();return}
  if(deploying){
    replacementSlots[dock]=shipIndex
    const next=game.need.find(i=>!(i in replacementSlots))
    if(next!==undefined)return askReplacement(next)
    go('resumeReady')
  }else{
    drafts[dock]={undo:undoList,base,slot:shipIndex}
    open[dock]=shipIndex;nextPilot()
  }
}

function askReplacement(i){
 if(solo&&i===1){
   replacementSlots[1]=game.reserves(1)[0].slot
   return replacement()
 }
 handoff(i,()=>deployScreen(i,true),'REINFORCEMENT')
}
function replacement(){
 const i=game.need.find(i=>!(i in replacementSlots))
 if(i!==undefined)return askReplacement(i)
 if(!solo||0 in replacementSlots)return go('resumeReady')
 resumeBattle()
}
function resumeBattle(){
 for(const i of [...game.need])game.replace(i,replacementSlots[i])
 replacementSlots={};launch()
}
function editDraft(i){
 handoff(i,()=>{
   startBay(i);base=drafts[i].base;undoList=drafts[i].undo;selectShip(drafts[i].slot)
 },'SHIP DESIGN')
}
function readyScreen(){
 const mid=state==='resumeReady'
 const back=mid?'CHANGE SELECTION':'GO BACK TO SHIP DESIGN'
 shadeTitle(mid?'REINFORCEMENTS READY':'SKIRMISH '+(record.length+1)+' READY',mid?'NO PURCHASES DURING BATTLE':'FLEET PURCHASES COMMIT WHEN THE SKIRMISH BEGINS.')
 const begin=()=>{
   if(mid)return resumeBattle()
   fleets.forEach(commit)
   game=duel(fleets,open,Math.floor(Math.random()*4294967296),worldOptions())
   particles.length=0;launch()
 }
 button(mid?'RESUME BATTLE':'BEGIN SKIRMISH',308,240,664,74,begin,ice,4)
 const who=mid?game.need.filter(i=>!solo||!i):solo?[0]:[0,1]
 who.forEach((i,j)=>button((solo?'':'P'+(i+1)+' / ')+back,308,366+j*85,664,58,()=>mid?askReplacement(i):editDraft(i),paper,3))
}

function launch(){
  camera={x:0,y:0,z:1};timer=2.5;go('launch')
}

function finished(){
  for(const k of game.seen[0])seen.add(k)
  const intelCPU=game.intel[1]
  if(game.winner===0&&intelCPU.hull===0&&(intelCPU.far>=15||intelCPU.closing>4&&intelCPU.taken>intelCPU.dealt))seen.add('outranged')
  ledger.push(game.winner)
  if(game.winner>=0)record.push(game.winner)
  go('results')
}

function nextOutcome(){
  if(mode==='online')return onlineNext()
  if(state!=='results')return
  const r=result(record,matchLen)
  if(r.complete)choose(solo)
  else nextRound()
}

function shadeTitle(title,subtitle){
  deepSpace();panel(38,35,1204,650,'#748596','#060b14df')
  label(title,640,75,white,4,'center',0,1)
  label(subtitle,640,127,dim,2)
  rect(97,167,1086,1,edge)
}

function chooseView(){
 deepSpace()
 txt('CHOOSE FACTIONS',46,39,white,5)
 txt((mode==='sandbox'?'SANDBOX':mode==='custom'?'CUSTOM':'STANDARD')+'  /  '+(mode==='online'?'ONLINE DUEL':solo?'VS CPU  '+difficulty[levelAI]:'LOCAL DUEL'),1230,54,paper,2,'right')
 txt(mode==='online'?'YOUR OPPONENT SEES YOUR FACTION ONCE BOTH ARE CHOSEN.':'PICK ONE FLEET PER ROW. BOTH PILOTS CAN FLY THE SAME FACTION.',48,100,dim)
 for(const [i,f] of factions.entries()){
   const x=46+i*300,c=f.color,cx=x+144
   panel(x,139,288,302,edge,'#060d1ee8');rect(x+2,139,284,4,c)
   const scale=i===0?.62:.79
   logo(i,cx-(i===0?207:158)*scale,177-32*scale,scale)
   const light=ctx.createRadialGradient(cx,277,4,cx,277,129)
   light.addColorStop(0,c+'25');light.addColorStop(1,c+'00');rect(x+4,200,280,151,light)
   for(let k=0;k<45;k++)rect(x+11+(k*83)%265,208+(k*53)%136,2,2,k%4?edge:dim)
   hullArt(0,i,x+44,270,113);hullArt(2,i,x+131,275,108);hullArt(1,i,x+234,273,88)
   rect(x+16,355,256,1,edge)
   label('+ '+db[f.free].name+' I',cx,375,jade,2)
   label(f.cost,cx,406,'#ffa684',2)
   for(let j=0;j<(mode==='online'?1:2);j++){
     const y=455+j*64,on=selections[j]===i,hue=side(j)
     const over=hot(x,y,288,53,()=>pickSide(j,i))
     panel(x,y,288,53,over?white:on?hue:edge,on?hue:over?'#233952':'#0a1425')
     const color=on?dark:over?white:dim
     txt(j?solo?'CPU':'P2':mode==='online'?'YOU':'P1',x+16,y+20,on?dark:hue)
     txt(f.name,x+76,y+20,color)
     if(on)label('<',x+260,y+16,dark,3)
   }
 }
 button(mode==='online'?'MENU':'BACK',46,606,155,54,leaveChoice,paper,3)
 if(mode==='online'){
   label(names[selections[0]],717,625,white,2)
   button('PICK FACTION',924,601,309,64,startSelected,ice,3)
   txt('LEFT / RIGHT  CHOOSE     ENTER  CONTINUE',47,693,dim)
   return
 }
 if(solo)button(selections[1]<0?'CPU RANDOM  ON':'RANDOMIZE CPU',220,606,295,54,()=>pickSide(1,-1),selections[1]<0?orange:paper,3)
 label(names[selections[0]]+' VS '+(names[selections[1]]||'RANDOM'),717,625,white,2)
 button('DESIGN FLEET',924,601,309,64,startSelected,ice,3)
 txt('A / D  P1     LEFT / RIGHT  '+(solo?'CPU     R  RANDOM':'P2')+'     ENTER  CONTINUE',47,693,dim)
}

function passView(){
  const {i,fn,where}=hand
  shadeTitle('PASS TO PILOT '+(i+1),'SKIRMISH '+(record.length+1)+' / '+where)
  const f=faction[i]
  logo(f,640-(f?237:311),261,1.5)
  label('OTHER PILOT, LOOK AWAY UNTIL THE NEXT HANDOFF.',640,433,dim,2)
  button('PILOT '+(i+1)+' READY',407,516,466,76,fn,side(i),4)
}

function resultsView(){
  const {score,winner,offer,complete}=result(record,matchLen),draw=game.winner<0
  const match=!draw&&winner>=0&&(offer||complete)
  const title=draw?'SKIRMISH TIED':match?fullName(winner)+' WINS THE MATCH':fullName(game.winner)+' WINS THE SKIRMISH'
  const sub=draw?'BOTH FLEETS LOST / NO POINT AWARDED / RETURN TO DESIGN BAY':'SKIRMISH '+record.length+' / '+fullName(game.winner)+' / '+teamName(game.winner)+' VICTORY'
  shadeTitle(title,sub)
  for(let i=0;i<2;i++){
    const x=i?904:376
    logo(faction[i],x-(faction[i]?158:207),207)
    label(fullName(i),x,284,side(i),2);label(String(score[i]),x,311,side(i),12)
    if(!complete)label('NEXT GRANT  +'+income(ledger,i)+' CR',x,439,white,2)
  }
  label('-',640,331,paper,6)
  for(let k=0;k<matchLen;k++){
    const x=613-34*(matchLen-1)+68*k,i=record[k]
    panel(x,491,54,14,edge,i==null?dark:factions[faction[i]].color)
    if(i!=null&&faction[0]===faction[1])label(pilotName(i),x+27,494,dark)
  }
  if(ledger.length>record.length)label('TIES '+(ledger.length-record.length),640,521,dim,2)
  const text=draw?'NEXT SKIRMISH':complete?'PLAY AGAIN':offer?'CONTINUE FIGHTING':'NEXT SKIRMISH'
  button(text,141,560,578,65,nextOutcome,ice,4)
  button(offer&&!draw?'END MATCH':'MAIN MENU',760,560,380,65,()=>go('home'),paper,3)
  if(match&&!complete)label('THE WINNER IS DECIDED. YOU CAN STILL PLAY THROUGH ROUND '+matchLen+'.',640,648,gold,2)
}

function controlsView(){
  shadeTitle('CONTROLS',capture?'PRESS A KEY OR MOUSE BUTTON. ESC CANCELS. DUPLICATES SWAP.':'SELECT A CONTROL THEN PRESS A KEY OR MOUSE BUTTON. SOLO ACCEPTS BOTH LAYOUTS.')
  label('PILOT 1',649,188,ice,2);label('PILOT 2',955,188,orange,2)
  ;['THRUST','TURN LEFT','TURN RIGHT','WEAPON 1','WEAPON 2','WEAPON 3','WEAPON 4','ABILITY 1','ABILITY 2','JUMP','ABILITY 3','OMNI REVERSE'].forEach((t,j)=>{
    const y=209+j*30
    txt(t,193,y+8,paper)
    for(let i=0;i<2;i++){
      const selected=capture&&capture[0]===i&&capture[1]===j
      button(selected?'KEY / CLICK':binding(i,j),524+i*306,y,250,28,()=>capture=[i,j],selected?gold:i?orange:ice)
    }
  })
  if(mode==='sandbox'&&options.free)label('EXTRA WEAPONS  '+extraKeys.slice(0,11).map((_,i)=>binding(0,i+12)).join(' ')+'    EXTRA ABILITIES  '+extraKeys.slice(11).map((_,i)=>binding(0,i+23)).join(' '),640,582,gold,1)
  button('BACK',181,606,240,47,()=>go(lastScreen))
  button('DEFAULT KEYS',494,606,278,47,()=>{capture=null;bindings=clone(defaults);saveKeys()})
  button('SOUND '+(soundOn?'ON':'OFF'),845,606,245,47,mute)
}

function guide(){
  shadeTitle('FLIGHT GUIDE','WIN THREE SKIRMISHES. DESTROY EVERY ENEMY SHIP TO WIN ONE.')
  ;[
  ['01  BUILD','HULL 250 CR / LEVELS 100, 200, 300, 400. ORTUS TURNS 5% SLOWER.','BUY ANOTHER HULL IN A FREE SLOT OR PUT THE REST INTO YOUR FIRST SHIP.'],
  ['02  REFIT','SAVE UNSPENT CREDITS. UNDO DRAFT PURCHASES FOR FREE. BEGIN SKIRMISH LOCKS PURCHASES.','REFITTING LATER RETURNS HALF. ALL SHIPS REPAIR BETWEEN SKIRMISHES.'],
  ['03  FLY','THRUST TO ACCELERATE. RELEASE TO COAST. FACE BACKWARD AND THRUST TO SLOW DOWN.','EDGE ICONS WARN OF PLANET OR MOON. ORANGE FORECASTS IMPACT. RED MEANS 1 S.'],
  ['04  FIGHT','RED CELLS SHOW ENERGY. GREEN CELLS SHOW HULL STRENGTH.','BOTH FLEETS WIPED OUT WITHIN 3 S = TIE. EACH SIDE GETS 1000 CR.'],
  ['05  ESCAPE','WITH A RESERVE, HOLD JUMP FOR 0.4 S. YOU DRIFT UNTIL 5 S TOTAL.','PASSIVE SHIELDS STILL WORK. AN ESCAPED SHIP KEEPS ITS DAMAGE UNTIL NEXT ROUND.']
  ].forEach(([a,b,c],j)=>{txt(a,111,196+j*82,ice);txt(b,147,219+j*82,white);txt(c,147,240+j*82,dim)})
  button('BACK',313,612,288,43,()=>go('home'));button('CONTROLS',674,612,288,43,controls,ice)
}

function pause(){
  if(mode==='academy'){go('lesson');return}
  if(state==='pause')go(pausedAt)
  else {pausedAt=state;go('pause')}
}

function pauseView(){
  if(mode==='sandbox'&&pausedAt==='fight')return sandboxPause()
  if(mode==='academy')return lessonScreen()
  shadeTitle(mode==='online'?'MATCH MENU':'PAUSED',mode==='online'?'THE MATCH GOES ON WHILE THIS IS OPEN.':'STAR SKIRMISHERS / 2264')
  button('RESUME',424,213,432,62,pause,ice,3)
  button('CONTROLS',424,302,432,62,controls,paper,3)
  button('SOUND '+(soundOn?'ON':'OFF'),424,391,432,62,mute,paper,3)
  button('QUIT MATCH',424,480,432,62,()=>go('quit'),paper,3)
  if(mode==='online'){button('DEBUG '+debugNames[debugLevel],424,556,432,40,nextDebug,paper,2)}
  label('ESC  RESUME     TAB  CONTROLS     M  SOUND',640,608,dim,2)
}

function quitView(){
  shadeTitle('LEAVE MATCH?',mode==='online'?'LEAVING NOW FORFEITS THE MATCH.':'THIS ENDS THE CURRENT MATCH FOR BOTH SIDES.')
  button('RESUME',431,277,418,65,()=>go(pausedAt),ice,3)
  button('QUIT TO MENU',431,395,418,65,()=>go('home'),paper,3)
}

function splash(){
  deepSpace();label('SKIRMISH '+(record.length+1),640,177,paper,5)
  const pair=fullName(0)+' '+teamName(0)+'  /  '+fullName(1)+' '+teamName(1)
  label(pair,640,260,white,pair.length>60?2:3)
  label(String(Math.ceil(timer)),640,368,gold,15)
  label((mode==='online'?'ESC  MENU':'ESC  PAUSE')+'     TAB  CONTROLS',640,583,dim,2)
}

function keyAction(code){
  redraw=true
  if(state==='bay'&&modal==='name'&&code!=='Tab'&&code!=='Escape'){
    if(code==='Enter')saveName()
    else if(code==='Backspace')inputName=inputName.slice(0,-1)
    else if(inputName.length<14)inputName+=/^Key[A-Z]$/.test(code)||/^Digit[0-9]$/.test(code)?code.at(-1):code==='Space'?' ':code==='Minus'?'-':''
    return
  }
  if(capture){if(code==='Escape'||code==='Tab')capture=null;else if(code!=='KeyM'&&code!=='Backquote'&&code)bind(code);return}
  if(mode==='online'&&onlineKey(code))return
  if(code==='KeyM'){mute();return}
  if(code==='Tab'){if(state==='controls')go(lastScreen);else controls();return}
  if(code==='Enter'||code==='NumpadEnter'){
    if(state==='results')return nextOutcome()
    if(state==='resumeReady')return resumeBattle()
  }
  if(state==='choose'){
    if(code==='Escape')return leaveChoice()
    if(code==='Enter')return startSelected()
    if(code==='KeyR'&&solo)pickSide(1,-1)
    for(const [k,key] of ['KeyA','KeyD','ArrowLeft','ArrowRight'].entries())if(key===code){
      const i=mode==='online'?0:k>>1;pickSide(i,(Math.max(0,selections[i])+(k%2?1:3))%4)
    }
    return
  }
  if(state==='bay'&&code==='KeyL'&&(!modal||modal==='levels')&&fleets[dock].ships[shipIndex]){modal=modal?'':'levels';return}
  if(state==='bay'&&!modal){
    if(code==='ArrowLeft'||code==='ArrowRight'){tab=(tab+(code==='ArrowLeft'?2:1))%3;pick=lists[tab][0];swapKey=''}
    if(code==='ArrowUp'||code==='ArrowDown'){const a=lists[tab];pick=a[(a.indexOf(pick)+(code==='ArrowUp'?-1:1)+a.length)%a.length]}
    if(code==='Enter'||code==='Minus'||code==='NumpadSubtract')edit(pick,code==='Enter')
  }
  if(code==='Escape'){
    if(state==='bay'&&modal)modal=''
    else if(state==='controls')go(lastScreen)
    else if(state==='config'&&returnRange)cancelConfig()
    else if(['local','report','guide','settings','academy','online','choose','modes','config','skill'].includes(state))go('home')
    else if(state==='lesson')go('academy')
    else if(state==='fight'&&mode==='sandbox')go('bay')
    else if(state==='fight'&&mode==='academy')go('lesson')
    else if(state==='quit')go('pause')
    else if(state==='over')go('home')
    else if(!['home','resolve','results','lobby'].includes(state))pause()
    return
  }
  if(state==='home'){
    if(code==='Enter')go('local')
    if(code==='Space')go('modes')
  }
  if(state==='fight'&&code==='Backquote'){pause();return}
  if(state==='fight'){keys.add(code);pendingKeys.add(code)}
}
// What is really held down. Unlike keys, a change of screen does not empty it.
const pressed=new Set()
window.onkeydown=e=>{
  // The report box does its own typing.
  if(e.target===note&&e.code!=='Escape'&&e.code!=='Tab')return
  pressed.add(e.code)
  if(!e.repeat)logKey(e,1)
  else if(state==='fight'&&!keys.has(e.code))logKey(e,2)
  if(e.metaKey||e.code==='F11'||e.code==='F12')return
  if((e.ctrlKey||e.altKey)&&state!=='fight'&&!capture)return
  e.preventDefault()
  if(e.repeat)return
  unlock();keyAction(e.code)
}
window.onkeyup=e=>{keys.delete(e.code);pressed.delete(e.code);logKey(e,0)}
window.onblur=()=>{keys.clear();pendingKeys.clear();pressed.clear();logEvent('focus lost');if(mode!=='online'&&['launch','fight'].includes(state))pause()}

function pointer(e){
  const old=underneath(),b=cv.getBoundingClientRect()
  mx=(e.clientX-b.left)*1280/b.width;my=(e.clientY-b.top)*720/b.height
  if(underneath()!==old)redraw=true
}
const underneath=()=>targets.findLast(t=>mx>=t.x&&mx<t.x+t.w&&my>=t.y&&my<t.y+t.h)
cv.onpointermove=pointer
cv.onpointerleave=()=>{mx=-1;my=-1;redraw=true}
// Mouse events also report a second button pressed while the first is held.
// Menus keep their normal left-click behavior outside binding capture.
cv.oncontextmenu=e=>e.preventDefault()
cv.onauxclick=e=>e.preventDefault()
cv.onmousedown=e=>{
  if(e.button<0||e.button>4)return
  const code='Mouse'+e.button
  if(capture){
    e.preventDefault();bind(code);redraw=true;return
  }
  pointer(e)
  if(state!=='fight'||e.button===0&&underneath())return menuClick(e)
  e.preventDefault();unlock();pressed.add(code);logKey({code,timeStamp:e.timeStamp},1);keys.add(code);pendingKeys.add(code)
}
window.onmouseup=e=>{
  const code='Mouse'+e.button
  // The side buttons would leave the page.
  if(e.button>2)e.preventDefault()
  if(!pressed.delete(code))return
  keys.delete(code);logKey({code,timeStamp:e.timeStamp},0)
}
cv.onpointerdown=e=>{
  if(e.pointerType==='mouse')return
  if(e.pointerType==='touch')e.preventDefault()
  menuClick(e)
}
function menuClick(e){
  if(e.button!==0)return
  pointer(e);unlock()
  const selected=underneath()
  if(selected){redraw=true;targets=[];noiseSound(1200,.046,.06);selected.fn()}
}
for(const b of document.querySelectorAll('[data-k]')){
  const k='0touch'+b.dataset.k
  b.onpointerdown=e=>{e.preventDefault();unlock();b.setPointerCapture(e.pointerId);keys.add(k);pendingKeys.add(k)}
  b.onlostpointercapture=b.onpointerup=b.onpointercancel=()=>keys.delete(k)
}

function tick(sec){
  if(state==='launch'){
    const n=Math.ceil(timer);timer-=sec
    if(timer<=0){sec=-timer;go('fight');tone(418,880,.24,.085)}
    else if(Math.ceil(timer)!==n)tone(300,300,.1,.04)
  }
  if(mode==='online'){if(state==='fight')onlineFight(sec)}
  else if(state==='fight'){
    accum+=sec
    while(accum>=dt-1e-10){
      const first=readKeys(0),second=solo?null:readKeys(1)
      pendingKeys.clear()
      accum-=dt
      logSteps(first)
      if(mode==='academy'){trainStep(first);if(state!=='fight')break}
      else game.step(mode==='sandbox'?sandboxInputs(first):[first,solo?autopilot(game,1,levelAI):second])
      effects()
      if(game.done||game.need.length){remember(game);if(game.done)finished();else replacement();break}
    }
  }
  if(['resolve','fight'].includes(state))for(let j=particles.length-1;j>=0;j--){
    const p=particles[j];p.x+=p.vx*sec;p.y+=p.vy*sec;p.left-=sec
    if(p.left<=0)particles.splice(j,1)
  }
}
const screens={report:reportView,ready:readyScreen,resumeReady:readyScreen,local:localMenu,skill:skillScreen,online:onlineMenu,pilot:pilotEntry,code:codeEntry,lobby:lobbyView,waiting:waitingView,over:overView,settings,modes:modesMenu,config:configScreen,academy:academyMenu,lesson:lessonScreen,home,choose:chooseView,controls:controlsView,bay,deploy:deployView,pass:passView,results:resultsView,launch:splash,pause:pauseView,quit:quitView,guide}

function draw(sec){
  targets=[]
  if(state==='fight'){
    ctx.save();ctx.scale(2,2);battle(game,sec);ctx.restore()
    if(mode==='academy')trainingHUD()
    if(state==='fight'&&hot(1080,645,200,36,pause))rect(1092,650,176,26,'#ffffff35')
  }else screens[state]()
  if(state!=='controls'&&state!=='home'){
    const fighting=['fight','resolve'].includes(state)
    const x=fighting?1090:1086,y=fighting?682:687
    const hover=hot(x,y,185,31,controls)
    panel(x,y,185,30,hover?white:edge,hover?'#264365':'#0c1928')
    label('TAB CONTROLS',x+92,y+9,ice,2)
  }
  if(mode==='online')onlineBanner()
  cv.style.cursor=underneath()?'pointer':'default'
  if(direct)shown.drawImage(ctx.canvas,0,0)
}

// Screens where nothing moves are drawn again only after a change. The design bay, with its slow stars, needs 24 pictures
// a second. Online, news can change any screen.
const stillScreens=new Set(['deploy','pass','ready','resumeReady','results','choose','controls'])
let lastDrawn=-Infinity
function needsDrawing(time){
  if(redraw||mode==='online')return true
  if(state!=='bay')return !stillScreens.has(state)
  return (!modal||['name','demo'].includes(modal))&&time-lastDrawn>=1000/24-1
}
function loop(time){
  const began=performance.now(),gap=time-previous
  if(gap>50)logEvent('slow picture',Math.round(gap))
  // On a slow screen the three seconds after a loss still take three seconds.
  const most=state==='fight'&&mode!=='online'&&game?.after!=null?3:.1
  const sec=Math.min(most,Math.max(0,(time-previous)/1000))
  previous=time;clock+=sec;tick(sec)
  if(needsDrawing(time)){redraw=false;lastDrawn=time;draw(Math.min(sec,.1))}
  measurePicture(gap,began);requestAnimationFrame(loop)
}
displaySize()
document.querySelector('#status').remove()
requestAnimationFrame(loop)
