import {db,hulls,factions} from './catalog.mjs'
import {clone,purchase,sell,changeLevel} from './fleet.mjs'
import {pilot,wrap,TAU,W,H,dt} from './combat.mjs'
import {protocol} from './protocol.mjs'
// Online duels. The server owns the match. This file shows it with the screens of the local game,
// where side 0 is always you. The server may have seated you on the other side.
const online={link:null,status:'',error:'',busy:false,key:'',seat:0,names:['',''],code:'',forfeitAt:0,sight:null,since:0,sent:0,batch:[],delay:60}
const pilotKey='ss11-online-player'
const mirror=side=>side^online.seat

/** The changes that turn the fleet from the start of the phase into the one in the bay, for the server to repeat. */
export function fleetEdits(from,to){
  const f=clone(from),edits=[]
  const act=(tag,value,ok)=>{if(!ok)throw Error('THIS FLEET CANNOT BE SENT');edits.push({tag,value})}
  const level=(slot,item,up)=>act(up?'AddLevel':'RemoveLevel',{slot,item},changeLevel(f,slot,item,up))
  // Sales first, so that the credits are there for the purchases.
  to.ships.forEach((b,slot)=>{
    const old=f.ships[slot]
    if(old&&!b?.old)act('SellHull',{slot},sell(f,slot))
    else if(old)for(const item of Object.keys(old.paid)){
      // An old level that was sold and bought back has been paid for twice.
      const keep=Math.min(b.paid[item]||0,b.levels[item]||0)
      while((old.levels[item]||0)>keep)level(slot,item,false)
    }
  })
  to.ships.forEach((b,slot)=>{
    if(!b)return
    if(!f.ships[slot])act('BuyHull',{slot,hull:b.id},purchase(f,slot,b.id))
    const s=f.ships[slot]
    for(const item of new Set([...b.w,...b.a,...Object.keys(b.levels)]))while((s.levels[item]||0)<b.levels[item])level(slot,item,true)
    for(const type of ['w','a'])b[type].forEach((item,i)=>{
      const list=s[type],j=list.indexOf(item)
      if(i===j)return
      act('SwapKeys',{slot,first:list[i],second:item},j>i);[list[i],list[j]]=[list[j],list[i]]
    })
    const name=b.name.toUpperCase().replace(/[^A-Z0-9 -]/g,'').slice(0,14)
    if(name!==s.name)act('Rename',{slot,name},true)
  })
  if(f.cash!==to.cash)throw Error('THIS FLEET CANNOT BE SENT')
  return edits
}

function onlineToken(value){
  // One player per tab, so two windows on the same computer can play each other. A reload keeps the player.
  try{
    if(value===undefined)return sessionStorage.getItem(pilotKey)
    sessionStorage.setItem(pilotKey,value)
  }catch{}
}

function openOnline(){
  mode='online';solo=true;options={};matchLen=5;online.error='';online.key=''
  go('online')
  if(!online.link)onlineConnect()
}
function onlineConnect(){
  online.link?.close()
  online.status='connecting';online.error=''
  online.link=spacetime.connect({...onlineServer,token:onlineToken(),onToken:onlineToken,onChange:onlineSync,
    onStatus:status=>{online.status=status;if(status==='failed'){online.link.close();online.link=null;if(online.key){online.key='';mode='online';go('online')}}}})
}
function closeOnline(){
  const link=online.link
  online.link=null;online.status='';online.key='';online.sight=null
  if(!link)return
  // Give the goodbye a moment to leave, then hang up.
  if(link.match())link.call('leaveMatch').catch(()=>{}).finally(()=>link.close())
  else link.close()
}
/** Calls the server. Its refusals are written for players, so they can be shown as they are. */
async function onlineCall(reducer,args){
  if(online.busy||!online.link)return false
  online.busy=true;online.error=''
  try{await online.link.call(reducer,args);return true}
  catch(e){online.error=String(e?.message||e).toUpperCase().slice(0,70);tone(180,90,.2,.05);return false}
  finally{online.busy=false}
}

function onlineSync(rows){
  const link=online.link
  if(!link||mode!=='online')return
  const m=link.match(),seats=link.seats()
  if(!m||!seats.length){
    // The server removed this player, most likely after 30 seconds without a connection.
    if(online.key){online.key='';online.sight=null;online.error='YOU WERE AWAY FOR TOO LONG AND FORFEITED.';go('online')}
    return
  }
  online.seat=seats.find(s=>s.me).side
  const [me,foe]=[true,false].map(mine=>seats.find(s=>s.me===mine))
  online.names=[me.name,foe?.name||online.names[1]];online.code=m.code
  if(!foe?.away)online.forfeitAt=0
  else if(!online.forfeitAt)online.forfeitAt=clock+30
  record=m.history.map(mirror)
  if(m.phase!=='lobby')faction=[me.faction??0,foe?.faction??faction[1]]
  const mine=link.fleet()
  let part=''
  if(m.phase==='fight'){
    for(const row of rows)onlineSight(row,mine)
    if(!online.sight&&link.sight())onlineSight(link.sight(),mine)
    if(!online.sight)return
    const need=online.sight.need.map(mirror)
    part=need.includes(0)?'choose':need.length?'wait':'fly'
  }
  const key=[m.phase,m.history.length,m.replaying,part].join()
  // The countdown stands still while the menu is open, so follow the server when it has started.
  if(key===online.key){if(state==='launch'&&online.sight.countdown<=0)go('fight');return}
  const before=online.key
  online.key=key;online.error='';online.batch=[]
  if(m.phase!=='fight')online.sight=null
  if(m.phase==='lobby')return go('lobby')
  if(m.phase==='factions'){
    intel=[{},{}];record=[];game=null;selections=[me.faction??0,1]
    return go(me.ready?'waiting':'choose')
  }
  // The other fleet stays empty here, because the server never sends it.
  if(mine)fleets=[mine.draft,{...clone(mine.base),ships:mine.base.ships.map(()=>null)}]
  if(m.phase==='design'){
    if(me.ready){shipIndex=mine.lead;return go('waiting')}
    // Both fleets are gone: show that before the replay.
    if(m.replaying&&before.startsWith('fight')){game.winner=-1;return go('results')}
    return onlineDesign(m.replaying)
  }
  if(m.phase==='results'){
    game??={};game.winner=record.at(-1)
    return go(me.ready?'waiting':'results')
  }
  if(m.phase==='over'){online.result={winner:mirror(m.winner),ending:m.ending};return go('over')}
  if(part==='choose'){dock=0;deploying=true;selectShip(online.sight.reserves[0].slot);return go('deploy')}
  if(part==='wait')return go('waiting')
  timer=online.sight.countdown
  if(timer>0)go('launch')
  else go('fight')
}

function onlineDesign(replay){
  if(replay)return deployScreen(0,false)
  const draft=fleets[0],start=online.link.fleet().base
  startBay(0);base=start
  if(draft.ships.some(Boolean))modal=''
}
/** Leaves the wait screen to change a design that was already sent. */
async function onlineRethink(){
  const m=online.link?.match()
  if(!m||!await onlineCall('unready'))return
  const slot=shipIndex
  if(m.replaying)deployScreen(0,false)
  else onlineDesign(false)
  if(fleets[0].ships[slot])selectShip(slot)
}
async function onlineDispatch(){
  if(deploying){if(await onlineCall('chooseReplacement',{slot:shipIndex})&&state==='deploy')go('waiting');return}
  const m=online.link?.match(),lead=shipIndex
  let edits
  try{edits=m.replaying?[]:fleetEdits(online.link.fleet().base,fleets[0])}catch(e){online.error=e.message;return}
  if(await onlineCall('submitFleet',{edits,lead})&&state==='deploy')go('waiting')
}
async function onlinePick(){if(await onlineCall('pickFaction',{faction:selections[0]})&&state==='choose')go('waiting')}
async function onlineNext(){
  if(game.winner<0)return onlineDesign(true)
  if(await onlineCall('nextSkirmish')&&state==='results')go('waiting')
}

// A fight as the drawing code expects it. Only the parts the server sends are real.
function onlineSight(row,mine){
  const old=online.sight,build=(b,i)=>b&&{...b,kills:row.reserves.find(r=>r.slot===i)?.kills??b.kills}
  if(!old||!game?.online||row.step<old.step)game={online:true,opts:{},seen:[new Set(),new Set()],events:[],done:false,winner:-1,ships:[]}
  const team=mine.base.ships.map((b,slot)=>{
    if(!b)return null
    const s=pilot(build(b,slot),0,slot),r=row.reserves.find(r=>r.slot===slot)
    return Object.assign(s,r?{hp:r.hp,armor:[...r.armor]}:{hp:0})
  })
  const {cool,keys:used,kills,...own}=row.me,s=team[row.me.slot]
  Object.assign(s,own,{armor:[...own.armor],lit:[...own.lit],cool:Object.fromEntries(s.gear.map((q,i)=>[q.id,cool[i]])),warning:game.ships[0]?.slot===own.slot?game.ships[0].warning:null})
  s.build.kills=kills
  const [planet]=row.bodies.filter(b=>b.type===6)
  Object.assign(game,{
    time:row.time,theme:row.theme,sky:row.sky,after:row.after??null,need:row.need.map(mirror),
    losses:row.losses.map(l=>({team:mirror(l.side),id:l.hull,at:l.at})),
    ships:[s,onlineFoe(row.foe,game.ships[1])],teams:[team,[]],
    reserves:i=>i?[]:team.filter(p=>p&&p!==s&&row.reserves.some(r=>r.slot===p.slot)),
    bodies:row.bodies.map(b=>({...b,g:b.type===6?1210000:b.type===7?105000:0,spin:row.moonSpin})),
    shots:row.shots.map(p=>({...p,owner:mirror(p.side)})),
    waves:row.waves.map(w=>({...w,owner:mirror(w.side)})),
    lines:row.lines.map(l=>({...l,a:l.angle,d:l.length,flame:l.spread!==undefined}))
  })
  if(row.foe.tag==='visible')remember(game)
  for(const e of row.events){
    // A cloaked ship can be heard but not placed. Its sparks land out of view.
    const {x,y}=e.place||{x:wrap(camera.x+W/2,W),y:camera.y},who=mirror(e.side)
    game.events.push({kind:e.kind,x,y,t:who,ship:e.kind==='kill'?game.ships[who]:e.jumping?{jump:4.6}:null})
  }
  if(state==='fight')effects()
  else game.events.length=0
  online.sight=row;online.since=performance.now()
}
function onlineFoe({tag,value},last){
  const ship=(hull,name='',levels={},w=[])=>pilot({id:hull,fac:faction[1],name,kills:0,levels,w,a:[]},1)
  if(tag==='destroyed')return Object.assign(last||ship(0),{hp:0})
  if(tag==='escaped')return Object.assign(last||ship(0),{exited:true})
  if(tag==='cloaked')return Object.assign(ship(last?.id??0,'',{a1:4}),{cloak:1})
  if(tag==='flicker')return Object.assign(ship(value.hull,'',{a1:1}),{x:value.x,y:value.y,angle:value.angle,cloak:1})
  const {hull,name,engine,damage,lit,used,turret,reach,...seen}=value
  const s=Object.assign(ship(hull,name,{s1:engine},turret===undefined?[]:['w6']),seen,{turret:turret??0,slot:hull+name,shown:new Set(used)})
  s.gear=used.map(id=>({id,r:id==='w15'?reach:0}))
  // The server sends a stage of damage, not the HP. Any value within the stage draws the same smoke.
  s.hp=s.cfg.hp*[1,.7,.4,.2,.05][damage]
  s.lit=Array(s.cfg.sectors).fill(0);s.armor=Array(s.cfg.sectors).fill(2)
  for(const l of lit){s.lit[l.sector]=l.glow;if(l.weak)s.armor[l.sector]=1}
  return s
}

/** Between snapshots, everything keeps its last motion for up to 100 ms. */
function onlineMotion(sec){
  const late=(performance.now()-online.since)/1000
  if(!game?.online||late>.1||game.need.length)return
  game.time+=sec
  for(const o of [...game.ships,...game.bodies,...game.shots]){o.x=wrap(o.x+o.vx*sec,W);o.y=wrap(o.y+o.vy*sec,H)}
}
function onlineFight(sec){
  onlineMotion(sec)
  if(online.status!=='ready'||!online.sight)return
  accum+=sec
  while(accum>=dt){
    accum-=dt
    online.batch.push(readKeys(0).slice(0,11).reduce((all,down,k)=>down?all|1<<k:all,0))
    pendingKeys.clear()
  }
  if(online.batch.length<4)return
  // Aim for keys to arrive shortly before the server needs them.
  const now=performance.now(),aim=Math.round(online.sight.step+(now-online.since)*.12+online.delay*.12+8)
  if(Math.abs(online.sent-aim)>8)online.sent=aim
  const keys=online.batch.splice(0,60)
  online.link.call('sendInput',{from:online.sent,keys}).then(()=>{online.delay+=(Math.min(500,performance.now()-now)-online.delay)*.1}).catch(()=>{})
  online.sent+=keys.length
}

// Screens
let entry=''
const codeLetters='23456789ABCDEFGHJKMNPQRSTUVWXYZ'
const onlineNote=y=>{if(online.error)label(online.error,640,y,red,2)}
function onlineMenu(){
  shadeTitle('ONLINE DUEL','STANDARD MATCH   /   FIVE SKIRMISHES   /   PRIVATE ROOMS')
  const ready=online.status==='ready',name=getLocal('pilot','')
  if(online.status==='failed'){
    label('COULD NOT REACH THE GAME SERVER.',640,262,red,3)
    label('LOCAL PLAY AND THE TUTORIAL WORK WITHOUT IT.',640,312,dim,2)
    button('TRY AGAIN',310,372,660,61,onlineConnect,ice,3)
  }else{
    button('CREATE ROOM',310,212,660,72,ready?()=>onlineCall('createRoom',{version:protocol,name}):null,ice,4)
    button('JOIN ROOM',310,304,660,72,ready?()=>{entry='';online.error='';go('code')}:null,paper,4)
    button('PILOT NAME   '+(name||'NOT SET'),310,396,660,54,()=>{entry=name;go('pilot')},paper,3)
    if(!ready)label('CONNECTING'+'.'.repeat(1+clock*2%3),640,488,dim,2)
  }
  onlineNote(528)
  button('BACK',490,603,300,44,()=>go('home'))
}
function pilotEntry(){
  shadeTitle('PILOT NAME','UP TO 14 CHARACTERS. YOUR OPPONENT SEES IT.')
  panel(344,274,592,84,ice)
  label(entry+(Math.sin(clock*6)>0?'-':''),640,301,white,4)
  button('SAVE',344,412,592,61,savePilot,ice,3)
  button('BACK',490,603,300,44,()=>go('online'))
}
function savePilot(){storeLocal('pilot',entry.trim());go('online')}
function codeEntry(){
  shadeTitle('JOIN ROOM','TYPE THE FIVE-LETTER CODE FROM THE OTHER PLAYER.')
  for(let i=0;i<5;i++){
    panel(400+i*98,188,88,96,i===entry.length?white:edge);label(entry[i]||'',445+i*98,212,ice,7)
  }
  ;[...codeLetters].forEach((c,i)=>button(c,226+(i%11)*76,312+Math.floor(i/11)*60,68,50,()=>typeCode(c),paper,3))
  button('ERASE',226+9*76,432,144,50,entry?()=>typeCode(''):null,paper,2)
  onlineNote(508)
  button('JOIN',344,535,592,55,entry.length===5?joinCode:null,ice,3)
  button('BACK',490,603,300,44,()=>go('online'))
}
function typeCode(c){if(!c)entry=entry.slice(0,-1);else if(entry.length<5&&codeLetters.includes(c))entry+=c}
function joinCode(){onlineCall('joinRoom',{version:protocol,name:getLocal('pilot',''),code:entry})}
function lobbyView(){
  shadeTitle('ROOM READY','GIVE THIS CODE TO THE OTHER PLAYER.')
  label(online.code,640,262,ice,16)
  label('WAITING ON OTHER PLAYER'+'.'.repeat(1+clock*2%3),640,452,paper,3)
  button('LEAVE ROOM',490,560,300,54,()=>{const link=online.link;link?.call('leaveMatch').catch(()=>{});online.key='';go('online')})
}
function waitingView(){
  const phase=online.link?.match()?.phase
  shadeTitle('WAITING ON OTHER PLAYER',({factions:'BOTH FACTIONS ARE SHOWN ONCE BOTH ARE CHOSEN.',design:'THE SKIRMISH BEGINS WHEN BOTH FLEETS ARE READY.',fight:'THE FIGHT STOPS WHILE A RESERVE SHIP IS CHOSEN.',results:'BOTH PLAYERS CONTINUE TOGETHER.'})[phase]||'')
  label(online.names[1]||'THE OTHER PLAYER',640,262,orange,5,'center',0,1)
  label('IS STILL CHOOSING'+'.'.repeat(1+clock*2%3),640,330,paper,3)
  onlineNote(400)
  if(phase==='factions')button('CHANGE FACTION',344,440,592,61,()=>go('choose'),paper,3)
  if(phase==='design')button(online.link.match().replaying?'CHANGE LEAD SHIP':'GO BACK TO SHIP DESIGN',344,440,592,61,onlineRethink,paper,3)
  button('LEAVE MATCH',490,560,300,54,()=>{pausedAt='waiting';go('quit')})
}
function overView(){
  const {winner,ending}=online.result||{},won=winner===0
  shadeTitle(won?'YOU WIN THE MATCH':'YOU LOSE THE MATCH',({left:'THE OTHER PLAYER LEFT.',disconnected:'THE OTHER PLAYER LOST THEIR CONNECTION.',finished:'THE OTHER PLAYER LEFT AFTER THE DECIDING SKIRMISH.'})[ending]||'')
  logo(faction[0],640-(faction[0]?158:207),250)
  label(online.names[0],640,370,ice,3)
  button('MAIN MENU',424,480,432,65,()=>go('home'),ice,3)
}
/** Shown on top of whichever screen is open. */
function onlineBanner(){
  const text=online.status==='lost'?'CONNECTION LOST. RECONNECTING...':
    online.forfeitAt&&!['over','home'].includes(state)?(online.names[1]||'THE OTHER PLAYER')+' LOST CONNECTION. FORFEIT IN '+Math.max(0,Math.ceil(online.forfeitAt-clock)):
    online.error&&['deploy','choose','results'].includes(state)?online.error:''
  if(text){panel(200,6,880,28,red,'#1c0b10f2');label(text,640,13,white,2)}
}
/** Returns true if an online screen used the key. */
function onlineKey(code){
  const letter=/^Key[A-Z]$/.test(code)||/^(Digit|Numpad)[0-9]$/.test(code)?code.at(-1):''
  if(state==='code'){
    if(code==='Escape')go('online')
    else if(code==='Enter'){if(entry.length===5)joinCode()}
    else if(code==='Backspace')typeCode('')
    else if(letter)typeCode(letter)
    return true
  }
  if(state==='pilot'){
    if(code==='Escape')go('online')
    else if(code==='Enter')savePilot()
    else if(code==='Backspace')entry=entry.slice(0,-1)
    else if(entry.length<14)entry+=letter||(code==='Space'?' ':code==='Minus'?'-':'')
    return true
  }
  return false
}
