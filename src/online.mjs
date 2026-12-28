import {db,hulls,factions} from './catalog.mjs'
import {clone,purchase,sell,changeLevel} from './fleet.mjs'
import {duel,pilot,wrap,diff,dist,clamp,frame,hidden,TAU,W,H,dt} from './combat.mjs'
import {maxLead} from './protocol.mjs'
import {version} from './version.mjs'
// Online duels. The server owns the match. This file shows it with the screens of the local game,
// where side 0 is always you. The server may have seated you on the other side.
const online={link:null,status:'',error:'',busy:false,key:'',seat:0,names:['',''],code:'',forfeitAt:0,sight:null,since:0,batch:[],delay:0,margin:8}
const pilotKey='ss11-online-player'
const mirror=side=>side^online.seat

// The last minutes of online fights, kept in this browser only. It can be saved as a file from the menu of an online
// match, to compare the keys that were pressed with the ones the server used. Times are in milliseconds.
const journal={keys:[],steps:[],news:[],events:[],frames:[]}
// 0 keeps the log and reports failed checks in it. 1 also shows the connection on screen. 2 also logs every frame and
// writes events to the browser's console. The choice is remembered in this browser.
const debugNames=['OFF','ON SCREEN','FULL']
let debugLevel=0
function nextDebug(){debugLevel=(debugLevel+1)%3;storeLocal('debug',debugLevel)}
const logged=(list,...entry)=>{const all=journal[list];all.push([Math.round(performance.now()*10)/10,...entry]);if(all.length>30000)all.splice(0,5000)}
const actions=['thrust','left','right','weapon 1','weapon 2','weapon 3','weapon 4','ability 1','ability 2','jump','ability 3']
/** change: 0 released, 1 pressed, 2 still held although the game had let go of it. Only keys of the game are kept. */
function logKey(code,change){
  if(mode!=='online'||!['launch','fight'].includes(state))return
  const k=bindings.map(row=>row.indexOf(code)).find(k=>k>=0)
  if(k!==undefined)logged('keys',actions[k],change,state)
}
function logEvent(...event){
  if(mode!=='online'||!['launch','fight'].includes(state))return
  logged('events',...event)
  if(debugLevel>1)console.info('ONLINE',...event)
}
const failures=new Map()
/** Checks something that must always be true. It only logs, at most once a second for each rule, and never stops the fight. */
function ensure(ok,rule,...details){
  const now=performance.now()
  if(ok||now-(failures.get(rule)??-1000)<1000)return
  failures.set(rule,now);logEvent('CHECK FAILED',rule,...details)
  console.warn('CHECK FAILED',rule,...details)
}
function saveJournal(){
  const text=JSON.stringify({about:{version,saved:new Date().toISOString(),now:performance.now(),seat:online.seat,code:online.code,actions,
    keys:'time, action, 0 released / 1 pressed / 2 held but ignored, screen',steps:'time, step, keys as bits. Only changes.',
    news:'time, server step, keys the server used for the step before, keys sent for it (null if none), steps played ahead, server time in seconds',events:'time, event, details',
    frames:'time, step, server step, x, y, angle, keys as bits, own beams, correction. Only at debug level FULL.'},...journal})
  const a=document.createElement('a')
  a.href=URL.createObjectURL(new Blob([text],{type:'application/json'}));a.download='star-skirmishers-log.json';a.click()
  setTimeout(()=>URL.revokeObjectURL(a.href),10000)
}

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
  // One player per tab, so two windows on the same computer can play each other. A reload keeps the player. Servers don't accept each other's players.
  try{
    if(value===undefined)return sessionStorage.getItem(pilotKey+onlineServer.uri)
    sessionStorage.setItem(pilotKey+onlineServer.uri,value)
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
    if(online.key){online.key='';online.sight=null;online.error='YOU WERE AWAY FOR TOO LONG. THE MATCH IS OVER.';go('online')}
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
  const same=key===online.key
  // During a fight the next frame does this, so that news arriving in a burst is worked through only once.
  if(online.sight&&!(same&&state==='fight'))onlinePredict()
  if(same){if(state==='launch'&&online.sight.countdown<=0)go('fight');return}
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
  if(m.phase==='over'){online.result={winner:m.winner===undefined?-1:mirror(m.winner),ending:m.ending};return go('over')}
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

// A fight in the browser has three parts. online.sight is the latest news from the server, always a little old.
// online.sim is the same simulation the server runs. It starts from that news and repeats the keys sent since
// then, so your own ship and shots react at once. game is what the drawing code shows: positions from the
// simulation, but HP, hits, shields and destroyed ships from the server.
const keyList=mask=>Array.from({length:11},(_,k)=>!!(mask>>k&1))
const lossKey=l=>l.side+':'+l.at
// What the player hears at once. The server's report of the same thing is skipped.
const instant=new Set(['charged','twins','plasma','rocket','assist','pop','boom','hum','warp'])
const tough={hp:1e6,invincible:true,down:false}

/** Takes in one snapshot. onlinePredict then brings the simulation up to date with the latest one. */
function onlineSight(row,mine){
  const now=performance.now()
  if(!online.sight||!game?.online||row.step<online.sight.step){
    game={online:true,opts:{},seen:[new Set(),new Set()],events:[],done:false,winner:-1,ships:[]}
    const foe={ships:[{id:0,fac:faction[1],name:'',kills:0,levels:{},w:[],a:[]}]}
    online.sim=duel([mine.base,foe],[row.me.slot,0],1)
    Object.assign(online,{sight:null,played:null,lead:null,step:null,at:row.step,heard:row.step,keys:new Map(),mask:0,batch:[],shown:[],slip:[],foeKeys:[],news:[],paths:new Map()})
    online.blown=new Set(row.losses.map(lossKey))
  }
  const old=online.sight,replaced=game.ships[0]?.slot!==row.me.slot
  ensure([row.me.x,row.me.y,row.me.vx,row.me.vy,row.me.angle,row.me.hp,row.me.energy].every(Number.isFinite),'the server sends numbers',row.step)
  online.lead=serverLead(online.lead,row.sent-now/1000,old?(now-online.since)/1000:0)
  // The step that was due when the server's clock stood at zero. It changes only if the fight itself was held up.
  online.zero=row.step-(Math.max(0,row.countdown)+row.sent)*120
  // If the server had to play a step without its keys, send them a little earlier from now on.
  const sent=online.keys.get(row.step-1)
  online.margin=sent!==undefined&&sent!==row.me.keys?Math.min(30,online.margin+2):Math.max(8,online.margin-.005)
  // Once keys have arrived they are played as sent. Late ones cost a few steps, so this points to the connection.
  ensure(sent===undefined||sent===row.me.keys,'the server plays the keys that were sent',row.step,sent,row.me.keys)
  logged('news',row.step,row.me.keys,sent??null,(online.step??row.step)-row.step,row.sent)
  for(const step of online.keys.keys())if(step<row.step-1)online.keys.delete(step)

  const team=mine.base.ships.map((b,slot)=>{
    if(!b)return null
    const r=row.reserves.find(r=>r.slot===slot),s=pilot({...b,kills:r?.kills??b.kills},0,slot)
    return Object.assign(s,r?{hp:r.hp,armor:[...r.armor]}:{hp:0})
  })
  const me=team[row.me.slot],foe=onlineFoe(row.foe,game.ships[1])
  if(!replaced)me.warning=game.ships[0].warning
  Object.assign(game,{
    theme:row.theme,sky:row.sky,need:row.need.map(mirror),ships:[me,foe],teams:[team,[]],
    reserves:i=>i?[]:team.filter(p=>p&&p!==me&&row.reserves.some(r=>r.slot===p.slot))
  })
  if(row.foe.tag==='visible')remember(game)
  online.sight=row;online.since=now;online.news.push(row)
}

/** Starts the simulation from the latest news and repeats everything up to where it was. */
function onlinePredict(){
  const row=online.sight,old=online.played
  if(row===old)return
  online.played=row
  const [me,foe]=game.ships,{keys:used,kills,cool,hp,...own}=row.me,sim=online.sim
  const visible=row.foe.tag==='visible',wasVisible=old?.foe.tag==='visible',replaced=old?.me.slot!==own.slot
  sim.teams[0].forEach((p,slot)=>{if(p)p.hp=row.reserves.some(r=>r.slot===slot)?1:0})
  const s=Object.assign(sim.teams[0][own.slot],own,tough,{armor:[...own.armor],lit:[...own.lit],
    cool:Object.fromEntries(me.gear.map((q,i)=>[q.id,cool[i]])),last:keyList(used),ramReady:false,igniter:{x:0,y:0,team:1,slot:0,power:0}})
  s.exited=own.exited||hp<=0
  const steps=visible&&wasVisible?row.step-old.step:0,turned=steps>0?diff(row.foe.value.angle-old.foe.value.angle,TAU)/(steps*dt):0
  const turning=Math.abs(turned)>.3&&steps<30&&!foe.jump?Math.sign(turned):0
  online.foeKeys=[visible&&foe.thrust,turning<0,turning>0]
  sim.follow({
    time:row.time,ships:[s,{...foe,...tough,gear:[],cool:{},armor:[...foe.armor],lit:[...foe.lit],burn:0,spin:0,steerDir:turning,steerTime:.28,exited:!visible}],
    // The moon and the smallest rocks share a type. Only the moon is this large.
    bodies:row.bodies.map(b=>({...b,hp:Infinity,spin:row.moonSpin,g:b.type===6?1210000:b.type===7&&b.r===22?105000:0})),
    shots:row.shots.map(p=>({...p,owner:mirror(p.side),slot:p.side===online.seat?own.slot:0,l:p.side===online.seat?me.gear.find(q=>q.id===p.id)?.l??1:1,
      remaining:p.left,hp:1,max:1,dmg:0,detect:0})),
    waves:row.waves.map(w=>({...w,owner:mirror(w.side),v:w.speed,dmg:0}))
  })
  const to=Math.min(online.at,online.step??online.at)
  online.at=row.step
  simulate(Math.min(to,row.step+maxLead))
  // Where the new prediction differs from the old one, glide there instead of jumping.
  online.slip=[!replaced,visible&&wasVisible].map((same,i)=>{
    const last=online.shown[i],p=sim.ships[i]
    if(!same||!last||to<row.step)return {x:0,y:0,angle:0}
    const slip={x:diff(last.x-p.x,W),y:diff(last.y-p.y,H),angle:diff(last.angle-p.angle,TAU)}
    if(!i)ensure(dist(slip.x,slip.y)<60,'your ship is where it was predicted',row.step,Math.round(slip.x),Math.round(slip.y))
    return dist(slip.x,slip.y)>160?{x:0,y:0,angle:0}:slip
  })
  for(const news of online.news.splice(0))for(const e of news.events){
    const who=mirror(e.side)
    if(e.kind==='kill'||e.kind==='aftermath'||e.own&&!who&&instant.has(e.kind)&&!news.me.exited)continue
    // A cloaked ship can be heard but not placed. Its sparks land out of view.
    let {x,y}=e.place||{x:wrap(camera.x+W/2,W),y:camera.y}
    // Ships are drawn ahead of the news, so their hits move along with them.
    const real=who?visible&&news.foe.tag==='visible'&&news.foe.value:news.me,p=sim.ships[who]
    if(e.place&&real&&['hit','shield','crack'].includes(e.kind)){x+=diff(p.x-real.x,W);y+=diff(p.y-real.y,H)}
    game.events.push({kind:e.kind,x,y,t:who,ship:e.jumping?{jump:4.6}:null})
  }
  onlineShow(0)
}

function simulate(to){
  const sim=online.sim,[s]=sim.ships
  for(;online.at<to;online.at++){
    sim.need=[]
    sim.step([keyList(online.keys.get(online.at)??online.mask),online.foeKeys])
    if(online.at>=online.heard){
      online.heard=online.at+1
      for(const e of sim.events)if(e.ship===s&&instant.has(e.kind)&&!s.exited)game.events.push(e)
    }
    sim.events.length=0
  }
}

/**
 * Enemy shots become known a little after they were fired, and by then the simulation has them well on their way. This
 * draws such a shot from the muzzle, a little faster than it really is, until it has caught up. Only the picture
 * changes: the server decides what is hit, and a shot has caught up before it can reach you.
 */
const catchUp=.25
function enemyShots(){
  const [me,foe]=game.ships,visible=online.sight.foe.tag==='visible',count=new Map()
  for(const [key,path] of online.paths)if(online.at-path.at>600)online.paths.delete(key)
  return online.sim.shots.map(p=>{
    if(!p.owner)return p
    // The simulation makes new shots for every snapshot. The step it was fired in tells which one this is.
    const birth=p.id+':'+(online.at-Math.round(p.age/dt)),n=count.get(birth)||0,key=birth+':'+n
    count.set(birth,n+1)
    let path=online.paths.get(key)
    if(!path){
      path={x:0,y:0,at:online.at,time:0};online.paths.set(key,path)
      const v=dist(p.vx,p.vy),near=frame(me,p),reach=(near.d-45)/(dist(p.vx-me.vx,p.vy-me.vy)||1)
      if(visible&&v>50&&p.age<.6){
        // The enemy ship has moved on as well since it fired. Fragments start where their shell burst.
        let start={x:p.x-p.vx*p.age,y:p.y-p.vy*p.age}
        if(p.id!=='shard'){
          start.x+=foe.vx*p.age;start.y+=foe.vy*p.age
          if(frame(foe,start).d>60)start={x:foe.x+26*p.vx/v,y:foe.y+26*p.vy/v}
        }
        path.x=diff(start.x-p.x,W);path.y=diff(start.y-p.y,H);path.time=clamp(reach*.8,0,catchUp)
      }
    }
    const left=path.time?1-(online.at-path.at)*dt/path.time:0
    return left>0?{...p,x:wrap(p.x+path.x*left,W),y:wrap(p.y+path.y*left,H)}:p
  })
}

/** Puts the simulation and the server's news together for the drawing code. */
function onlineShow(sec){
  const row=online.sight,sim=online.sim,[me,foe]=game.ships,fade=Math.exp(-sec/.1)
  const fallen=row.losses.filter(l=>!online.blown.has(lossKey(l)))
  for(const l of fallen)online.blown.add(lossKey(l))

  const {armor,lit,flash,reveal,hp}=row.me,s=sim.ships[0]
  Object.assign(me,s,{armor:[...armor],lit:[...lit],flash,reveal,invincible:false,exited:row.me.exited,
    // Your ship leaves when the server says so, not when the prediction does.
    jump:s.exited&&!row.me.exited&&hp>0?.01:s.jump,hp})
  me.build.kills=row.me.kills
  if(row.foe.tag==='visible'){const {x,y,vx,vy,angle}=sim.ships[1];Object.assign(foe,{x,y,vx,vy,angle})}
  else if(row.foe.tag==='destroyed')foe.hp=0
  else if(row.foe.tag==='escaped')foe.exited=true
  ;[me,foe].forEach((p,i)=>{
    const slip=online.slip[i]
    if(i&&row.foe.tag!=='visible')return
    for(const k in slip)slip[k]*=fade
    p.x=wrap(p.x+slip.x,W);p.y=wrap(p.y+slip.y,H);p.angle=wrap(p.angle+slip.angle,TAU)
    online.shown[i]={x:p.x,y:p.y,angle:p.angle}
  })
  const recent=performance.now()-online.since<100,real=row.foe.tag==='visible'&&row.foe.value
  Object.assign(game,{
    time:sim.time,bodies:sim.bodies,shots:enemyShots(),waves:sim.waves,
    after:row.after??null,
    losses:row.losses.map(l=>({team:mirror(l.side),id:l.hull,at:l.at})),
    lines:[...sim.lines.filter(l=>!l.owner),...recent?row.lines.filter(l=>l.side!==online.seat).map(l=>({...l,
      x:l.x+(real?foe.x-real.x:0),y:l.y+(real?foe.y-real.y:0),a:l.angle,d:l.length,flame:l.spread!==undefined})):[]]
  })
  for(const l of fallen){
    const who=mirror(l.side),p=game.ships[who]
    // A ship that was cloaked had no known position until now.
    if(hidden(p))Object.assign(p,row.events.find(e=>e.kind==='kill'&&e.side===l.side)?.place,{cloak:0})
    game.events.push({kind:'aftermath'},{kind:'kill',x:p.x,y:p.y,t:p.team,ship:p})
  }
  if(state==='fight')effects()
  else game.events.length=0
}

/**
 * How far the server's clock is ahead of this one, from the times a snapshot was sent and received. A snapshot can
 * only be late, never early, so the largest value is the best one. A held-up connection must not look like a slower
 * server, or keys would be sent for the wrong steps. It sinks slowly, in case the connection has become slower for good.
 */
export const serverLead=(lead,seen,since)=>lead===null?seen:Math.max(seen,lead-Math.min(since,1)*.01)

/** The step to send keys for next: normally the same one, but moved when it is far from the aim, and never too far past the last news. */
export function keyStep(step,aim,last){
  if(step===null||Math.abs(aim-step)>30)step=Math.max(last,Math.round(aim))
  return Math.min(step,last+maxLead)
}

function onlineFight(sec){
  if(online.status!=='ready'||!online.sight)return
  onlinePredict()
  const row=online.sight
  if(sec>.05)logEvent('slow picture',Math.round(sec*1000))
  if(!row.need.length){
    // Play ahead of the server by the time keys take to arrive, plus some spare.
    const now=performance.now(),aim=online.zero+(online.lead+(now+(online.delay||100))/1000)*120+online.margin
    // The first keys were sent on a guess of the delay. Once it is known, move there at once.
    const next=keyStep(online.measured?null:online.step,online.measured?Math.max(aim,online.step):aim,row.step),skipped=online.step===null?0:next-online.step
    online.mask=readKeys(0).slice(0,11).reduce((all,down,k)=>down?all|1<<k:all,0)
    online.measured=false
    if(skipped)logEvent('steps moved',online.step,next)
    // After a hitch in the picture, the keys held now stand in for the ones that were not read.
    if(skipped>0&&skipped<=maxLead)while(online.step<next)playKeys()
    else if(skipped||online.step===null){online.step=next;online.batch=[]}
    // Small differences are made up by running slightly faster or slower. The smallest are left alone, for a steady picture.
    const off=aim-online.step
    accum+=sec*(1+(Math.abs(off)<4?0:clamp(off/60,-.1,.1)))
    while(accum>=dt){
      accum-=dt
      online.mask=readKeys(0).slice(0,11).reduce((all,down,k)=>down?all|1<<k:all,0)
      pendingKeys.clear()
      // The server has paused, or its news is held up. It would refuse keys from here on.
      if(online.step>=row.step+maxLead){online.sim.lines.length=0;logEvent('held up',online.step);continue}
      playKeys()
    }
    while(online.batch.length>=4){
      const keys=online.batch.splice(0,60)
      online.link.call('sendInput',{from:online.step-online.batch.length-keys.length,keys}).then(()=>{
        // Like the server's clock: a delay in passing says little about the usual one.
        const took=Math.min(500,performance.now()-now),usual=online.delay
        if(!usual)online.measured=true
        online.delay=!usual?took:usual+(took-usual)*(took<usual?.2:.01)
      }).catch(e=>logEvent('keys refused',String(e?.message||e).slice(0,80)))
    }
    simulate(online.step)
    inspectControls(row,now)
  }
  onlineShow(sec)
  if(debugLevel>1){
    const [s]=game.ships,slip=online.slip[0]
    logged('frames',online.step,row.step,+s.x.toFixed(1),+s.y.toFixed(1),+s.angle.toFixed(3),online.mask,game.lines.filter(l=>!l.owner).length,slip?+dist(slip.x,slip.y).toFixed(1):0)
  }
}
/** Looks for the complaints players had: keys that stick, turns that stall and lasers that stay on. */
function inspectControls(row,now){
  const s=online.sim.ships[0],held=[...keys].filter(k=>!k.includes('touch'))
  ensure(held.every(k=>pressed.has(k)),'no key stays held after it is released',held.join())
  if(online.mask!==online.steady){online.steady=online.mask;online.steadySince=now}
  if(now-online.steadySince<250||s.exited||s.jump||online.step>=row.step+maxLead)return
  const turn=s.spin?1:(online.mask>>2&1)-(online.mask>>1&1)
  ensure(s.steerDir===turn,'the ship turns with the keys',online.step,s.steerDir,turn)
  // The colour of the beam laser in combat.mjs.
  ensure(online.mask>>3&15||!online.sim.lines.some(l=>!l.owner&&l.color==='#64faff'),'no laser without a fire key',online.step)
}
/** Debug level 1 and up, on top of the fight. */
function debugView(){
  if(!debugLevel||state!=='fight'||!online.sight)return
  const row=online.sight,failed=journal.events.filter(e=>e[1]==='CHECK FAILED').at(-1)
  const lines=[
    'ROUND TRIP '+Math.round(online.delay)+' MS   NEWS '+Math.round(performance.now()-online.since)+' MS OLD   AHEAD '+((online.step??row.step)-row.step)+' STEPS',
    'STEP '+row.step+'   KEYS '+online.mask+'   SERVER '+row.me.keys+'   SPARE '+Math.round(online.margin),
    failed?'LAST FAILED CHECK '+Math.round((performance.now()-failed[0])/1000)+' S AGO: '+failed[2].toUpperCase():'NO FAILED CHECKS'
  ]
  panel(200,40,880,62,edge,'#060b14d8')
  lines.forEach((text,i)=>label(text.replace(/[^A-Z0-9 .:/-]/g,''),640,47+i*18,failed&&i===2?gold:dim,1))
}
function playKeys(){
  if(online.mask!==(online.keys.get(online.step-1)??0))logged('steps',online.step,online.mask)
  online.keys.set(online.step++,online.mask);online.batch.push(online.mask)
}

function onlineFoe({tag,value},last){
  const ship=(hull,name='',levels={},w=[])=>pilot({id:hull,fac:faction[1],name,kills:0,levels,w,a:[]},1)
  if(tag==='destroyed'||tag==='escaped')return last||ship(0)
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
    button('CREATE ROOM',310,212,660,72,ready?()=>onlineCall('createRoom',{version,name}):null,ice,4)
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
function joinCode(){onlineCall('joinRoom',{version,name:getLocal('pilot',''),code:entry})}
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
  if(winner<0)shadeTitle('NO RESULT','BOTH PLAYERS LOST THEIR CONNECTION.')
  else shadeTitle(won?'YOU WIN THE MATCH':'YOU LOSE THE MATCH',({left:'THE OTHER PLAYER LEFT.',disconnected:'THE OTHER PLAYER LOST THEIR CONNECTION.',finished:'THE OTHER PLAYER LEFT AFTER THE DECIDING SKIRMISH.'})[ending]||'')
  logo(faction[0],640-(faction[0]?158:207),250)
  label(online.names[0],640,370,ice,3)
  button('MAIN MENU',424,480,432,65,()=>go('home'),ice,3)
  button('SAVE KEY LOG',424,570,432,44,saveJournal,paper,2)
}
/** Shown on top of whichever screen is open. */
function onlineBanner(){
  debugView()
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
