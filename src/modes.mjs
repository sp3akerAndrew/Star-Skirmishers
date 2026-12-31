let previousOptions,returnRange=false
function cancelConfig(){if(returnRange){options=previousOptions;returnRange=false;go('pause')}else go('modes')}
let mode='standard',levelAI=1,matchLen=5,options={},configPage=0,libraryPage=0
const difficulty=['EASY','NORMAL','HARD']
const getLocal=(key,fallback)=>{try{return JSON.parse(localStorage.getItem('ss11-'+key))??fallback}catch{return fallback}}
function storeLocal(k,v){try{localStorage.setItem('ss11-'+k,JSON.stringify(v));return true}catch{return false}}
const prefs=getLocal('prefs',{sound:70,music:60,shake:true,stars:true,scale:100})
let plans=getLocal('plans111',getLocal('plans',Array(10).fill(null))),intel=[{},{}],inputName=''
function modeMenu(title,sub,actions,back='home'){
  shadeTitle(title,sub)
  const offset=360-actions.length*39
  actions.forEach(([text,f],j)=>button(text,310,offset+j*82,660,61,f,j?paper:ice,3))
  if(back)button('BACK',490,603,300,44,()=>go(back))
}
function localMenu(){
  modeMenu('LOCAL PLAY','STANDARD MATCH   /   FIVE SKIRMISHES',[
    ['PLAYER VS PLAYER',()=>standard(false)],['PLAYER VS CPU',()=>go('skill')]])
}
function standard(cpu){mode='standard';options={};matchLen=5;choose(cpu)}
function skillScreen(){
  modeMenu('CPU PILOT','SAME CREDITS AND HULLS ON EVERY DIFFICULTY',difficulty.map((v,i)=>[v,()=>{levelAI=i;standard(true)}]),'local')
}
function modesMenu(){
  modeMenu('OTHER GAME MODES','SET YOUR OWN RULES OR TRY A BUILD ON THE RANGE.',[
    ['CUSTOM SKIRMISH',()=>configure('custom')],['SANDBOX',()=>configure('sandbox')]])
}
function configure(m){
  returnRange=false;mode=m
  options=m==='sandbox'?{bots:1,fixed:1,moving:1,behavior:3,planet:true,moon:false,rocks:4,invincible:true,infinite:false,respawn:true,free:false,skill:1}
    :{opponent:1,credits:1000,cap:2000,slots:6,rounds:1,skill:1,rocks:8,moon:0}
  go('config')
}
function setting(obj,key,title,x,y,max,values=null,step=1,min=0){
  const val=obj[key],bool=typeof val==='boolean'
  const adjust=d=>{
    let n=val+d*step
    obj[key]=bool?!val:n>max?min:n<min?max:n
    if(obj===prefs){storeLocal('prefs',prefs);displaySize()}
  }
  txt(title,x,y+13,dim)
  button('-',x+279,y,40,39,()=>adjust(-1))
  label(bool?val?'ON':'OFF':values?values[val]:String(val),x+395,y+13,white,2)
  button('+',x+474,y,40,39,()=>adjust(1))
}
function configScreen(){
  const sb=mode==='sandbox'
  shadeTitle(sb?'SANDBOX':'CUSTOM SKIRMISH',sb?'UNLIMITED CREDITS / SIMULTANEOUS ENEMIES / ESC TO REFIT':'FIRST ROUND BUDGET PER PILOT. LATER ROUNDS USE STANDARD INCOME.')
  const items=sb?[
   ['bots','ENEMY SHIPS',10],['fixed','FIXED TARGETS',20],['moving','MOVING TARGETS',20],
   ['behavior','ENEMY BEHAVIOR',3,['PASSIVE','EVASIVE','AGGRESSIVE','NORMAL']],['skill','CPU SKILL',2,difficulty],['rocks','ASTEROIDS',50],
   ['planet','PLANET'],['moon','MOON'],['invincible','INVULNERABLE'],['infinite','INFINITE BATTERY'],['respawn','RESPAWN ALL'],['free','LIFT SLOT LIMITS']
  ]:[['opponent','OPPONENT',1,['PLAYER 2','CPU']],['credits','STARTING CREDITS',7500,null,100,400],['cap','SHIP LIMIT',5000,null,100,400],['slots','FLEET SLOTS',10,null,1,1],
     ['rounds','SKIRMISHES',9,null,2,1],['skill','CPU SKILL',2,difficulty],['rocks','ASTEROIDS',50],['moon','MOON',2,['25%','ON','OFF']]]
  const half=items.length/2
  items.forEach(([k,name,...args],j)=>setting(options,k,name,93+575*Math.floor(j/half),194+(j%half)*(sb?58:75),...args))
  if(!options.planet&&sb)options.moon=false
  const current=returnRange&&fleets[0].ships[0]
  const over=current&&!options.free&&(current.w.length>capacity(current.id)||current.a.length>abilitySlots(current.id))
  label(over?'REMOVE EXTRA EQUIPMENT IN REFIT OR LIFT SLOT LIMITS.':sb?'NO DUPLICATE WEAPONS. EXTRA SLOTS USE ADDITIONAL KEYS.':'CAP INCLUDES THE HULL. SPARE CREDITS CARRY OVER.',640,562,over?gold:dim,2)
  button('BACK',199,602,300,53,cancelConfig)
  button(returnRange?'RESTART RANGE':'CHOOSE FACTION',588,602,489,53,over?null:()=>{if(returnRange){const f=fleets[0];f.free=options.free;levelAI=options.skill;returnRange=false;sandboxLaunch();return}levelAI=options.skill;matchLen=options.rounds||1;choose(sb||!!options.opponent)},ice,3)
}
function displaySize(){
  if(main.style)main.style.transform='scale('+prefs.scale/100+')'
}
function settings(){
  shadeTitle('SETTINGS','PREFERENCES ARE STORED ON THIS DEVICE.')
  button('CONTROLS AND KEYBINDINGS',315,194,650,54,controls,ice,3)
  ;[['sound','EFFECTS VOLUME',100,null,10],['music','MUSIC VOLUME',100,null,10],['shake','SCREEN SHAKE'],['stars','DEEP SKY ART'],['scale','DISPLAY SIZE %',100,null,5,70]].forEach(([k,n,...args],i)=>setting(prefs,k,n,380,274+55*i,...args))
  label('MUSIC LEVEL RESERVED FOR A FUTURE SOUNDTRACK.',640,567,dim,2)
  button('BACK',455,609,370,44,()=>go('home'))
}
function worldOptions(){
  if(mode==='custom')return {rocks:options.rocks,moon:[undefined,true,false][options.moon]}
  return {}
}
function sandboxLaunch(){
  const teams=[fleets[0]]
  const o=options
  for(let j=0;j<o.bots+o.fixed+o.moving;j++){
    const f=fleet(2000,1,false,faction[1]);f.cash=1000
    if(j<o.bots)buildCPU(f,(j*5+5)%strategies.length,1,new Set(),levelAI)
    else purchase(f,0,1)
    teams.push(f)
  }
  game=duel(teams,teams.map(()=>0),Math.random()*4294967296,{...o,practice:true})
  for(const s of game.ships){
    if(!s.team){s.invincible=o.invincible;continue}
    if(s.team>o.bots){
      s.dummy=true;s.moving=s.team>o.bots+o.fixed
      s.vx=s.moving?74:0;s.vy=0
      if(s.team===o.bots+1){
        const p=game.ships[0]
        for(let k=0;k<24;k++){
          const a=p.angle+k*TAU/24,pos={x:wrap(p.x+255*Math.cos(a),W),y:wrap(p.y+255*Math.sin(a),H)}
          if(game.bodies.some(b=>frame(b,pos).d<b.r+65)||game.ships.some(b=>b!==s&&frame(b,pos).d<95))continue
          Object.assign(s,pos);p.angle=a;break
        }
      }
    }
  }
  particles.length=0;camera.z=.49;go('fight')
}
function sandboxInputs(first){
  return game.ships.map((s,i)=>!i?first:s.dummy||!options.behavior?[]:autopilot(game,i,levelAI))
}
function sandboxPause(){
  modeMenu('RANGE PAUSED','YOUR DESIGN REMAINS AVAILABLE UNTIL YOU LEAVE THE RANGE.',[
    ['RESUME',pause],['REFIT SHIP',()=>go('bay')],['RESTART RANGE',sandboxLaunch],['RANGE SETTINGS',()=>{previousOptions={...options};returnRange=true;go('config')}]],null)
  button('EXIT TO MENU',475,601,330,48,()=>go('home'),orange)
}
function shipTitle(b){return b.name||hulls[b.id].name}
function deployView(){
 const f=fleets[dock],c=factions[faction[dock]].color
 deepSpace()
 txt(deploying?'SEND A RESERVE':'CHOOSE LEAD SHIP',36,28,c,4)
 txt(teamName(dock)+' / P'+(dock+1)+' / SKIRMISH '+(record.length+1),1241,35,paper,2,'right')
 const page=Math.floor(shipIndex/4),pages=Math.ceil(f.ships.length/4)
 for(let k=0;k<4;k++){
   const j=4*page+k,x=29+k*308,b=f.ships[j],s=deploying?game.teams[dock][j]:null
   const ready=b&&(!s||game.reserves(dock).includes(s))
   const hover=ready&&hot(x,91,296,463,()=>shipIndex=j)
   panel(x,91,296,463,hover?white:shipIndex===j?c:edge,shipIndex===j?'#163047':'#0b131e')
   if(!b){label(j>=f.ships.length?'LOCKED':'EMPTY',x+148,310,edge,2);continue}
   const destroyed=s&&s.hp<=0
   if(destroyed){ctx.save();ctx.globalAlpha=.55}
   label((j+1)+' '+shipTitle(b),x+148,107,ready?white:dim,2)
   hullArt(b.id,faction[dock],x+148,168,68,destroyed)
   label(ready?investment(b)+' CR / '+b.kills+(b.kills===1?' KILL':' KILLS'):destroyed?'':'EXITING',x+148,211,ready?c:red,2)
   if(!destroyed)honors(b,faction[dock],x+20,143)
   if(s&&s.hp>0){txt('HP '+Math.ceil(s.hp),x+14,173,white);ctx.save();ctx.scale(2,2);shieldDial(s,(x+253)/2,85,13);ctx.restore()}
   let y=248
   for(const id of [...b.w,...b.a,...lists[2].filter(id=>b.levels[id])]){
     txt(id==='w6'?'AUTOCANNON':id==='a14'?'SUPERCHARGE':db[id].name,x+14,y,destroyed?'#a5acb6':id[0]==='w'?white:id[0]==='a'?ice:gold)
     txt('L'+b.levels[id],x+280,y,destroyed?'#a5acb6':c,2,'right');y+=21
   }
   if(destroyed){
     ctx.restore()
     rect(x+12,200,272,36,'#20262f')
     label('DESTROYED',x+148,211,'#bcc1cb',2)
   }
 }
 for(let i=0;i<f.ships.length;i++){
   const b=f.ships[i],ok=b&&(!deploying||game.reserves(dock).includes(game.teams[dock][i]))
   button(String(i+1),35+i*74,564,64,37,ok?()=>shipIndex=i:null,i===shipIndex?c:paper)
 }
 txt('PAGE '+(page+1)+'/'+pages,1230,574,dim,2,'right')
 const b=f.ships[shipIndex],gear=pilot(b,dock).gear
 txt('THRUST '+binding(dock,0)+'   TURN '+binding(dock,1)+' / '+binding(dock,2)+'   JUMP '+binding(dock,9),35,612,dim)
 for(const [k,keys] of [b.w,b.a].entries()){
   const text=keys.map(id=>binding(dock,gear.find(q=>q.id===id).key).slice(0,5)+' '+shortName(id)).join('  ')
   txt(text,35,639+k*25,k?ice:white,text.length>73?1:2)
 }
 button('SELECT',940,611,309,62,dispatch,c,3)
}
function remember(g){
  if(mode==='sandbox'||mode==='academy')return
  for(const s of g.ships){
    const log=intel[1-s.team],k=s.slot
    const report=log[k]?.hull===s.id&&log[k]?.name===shipTitle(s.build)?log[k]:(log[k]={name:shipTitle(s.build),hull:s.id,ids:new Set()})
    for(const q of s.gear)if(s.shown?.has(q.id))report.ids.add(q.id)
  }
}
function openPlans(){modal='plans';libraryPage=0;until=0}
let candidate=null
function planPreview(plan){
 const f=clone(fleets[dock]),i=shipIndex
 if(!plan||!hulls[plan.id])return {error:'INVALID HULL'}
 const levels={},weapons=[],abilities=[],notes=[]
 if(plan.fac===undefined)notes.push('LEGACY PLAN / HULL AND LEVELS MIGRATED')
 for(let k of [...plan.w,...plan.a,...lists[2]]){
   let l=plan.levels[k]||0
   if(k===gift(plan)&&gift({fac:f.fac})!==k&&l===1)l=0
   if(!l)continue
   if(k==='w16'){k='a16';notes.push('POINT DEFENSE MOVES TO ABILITIES')}
   if(!db[k]||!Number.isInteger(l)||l<1)return {error:'INVALID UPGRADE'}
   if(l>4)notes.push(db[k].name+' V TO IV')
   levels[k]=Math.min(4,l)
   if(k[0]==='w')weapons.push(k)
   if(k[0]==='a')abilities.push(k)
 }
 if(!weapons.length)notes.push('ADD A WEAPON BEFORE DEPLOYMENT')
 const prev=f.ships[i]
 if(prev&&prev.id!==plan.id)sell(f,i)
 const cash=f.cash
 f.cash=9999999
 if(!f.ships[i])purchase(f,i,plan.id)
 const b=f.ships[i]
 if(gift(b))levels[gift(b)]=Math.max(1,levels[gift(b)]||0)
 let error=''
 for(const k of Object.keys(b.levels))while(b.levels[k]>(levels[k]||0))if(!changeLevel(f,i,k,false))return {error:'CANNOT REMOVE SYSTEM'}
 const cap=f.cap;f.cap=9999999;f.free=true
 for(const [k,l] of Object.entries(levels))while((b.levels[k]||0)<l)if(!changeLevel(f,i,k))return {error:'INVALID LEVEL'}
 b.w=weapons;b.a=abilities;b.name=plan.name||''
 f.cap=cap;f.free=fleets[dock].free;f.cash=cash-(9999999-f.cash)
 if(!f.free&&weapons.length>capacity(b.id))error='TOO MANY WEAPONS'
 else if(!f.free&&abilities.length>abilitySlots(b.id))error='TOO MANY ABILITIES'
 else if(investment(b)>cap)error='OVER CAP BY '+(investment(b)-cap)+' CR'
 else if(f.cash<0)error='NEED '+(-f.cash)+' MORE CR'
 return {f,b,error,notes,cost:investment(b)}
}
function planLoad(p){candidate=planPreview(p);modal='review'}
function applyPlan(){
 if(candidate.error)return
 snapshot();fleets[dock]=candidate.f;modal='';swapKey='';notifyPilot('BLUEPRINT APPLIED / UNDO TO REVERT')
}
function bayOverlay(f,b,c){
  panel(154,67,972,576,c,'#091322')
  if(modal==='review'){
    const {b,f,error,notes=[],cost}=candidate
    label('REVIEW BLUEPRINT',640,106,c,3)
    if(b){
      label(shipTitle(b)+'  /  '+cost+' CR  /  '+f.cash+' CR LEFT',640,169,white,2)
      label('WEAPONS '+b.w.length+' / '+capacity(b.id)+'     ABILITIES '+b.a.length+' / '+abilitySlots(b.id),640,213,paper,2)
      notes.slice(0,8).forEach((t,i)=>label(t,640,260+i*23,gold,2))
    }
    label(error||'READY TO APPLY / ORIGINAL PLAN UNCHANGED',640,473,error?red:jade,2)
    button('APPLY',210,559,222,47,error?null:applyPlan,c)
    button('BACK',901,559,174,47,()=>modal='plans')
    return
  }else if(modal==='name'){
    label('NAME THIS SHIP',640,167,c,4)
    label('UP TO 14 CHARACTERS / CLEAR TO USE HULL TYPE',640,238,dim,2)
    panel(344,294,592,84,c)
    label(inputName+(Math.sin(clock*6)>0?'-':''),640,321,white,4)
    button('CLEAR',305,451,250,56,()=>inputName='')
    button('SAVE',711,451,250,56,saveName,c,3)
  }else if(modal==='intel'){
    label('OBSERVED ENEMY EQUIPMENT',640,110,c,3)
    const reports=Object.values(intel[dock])
    if(!reports.length)label('NO SIGHTINGS THIS MATCH',640,280,dim,2)
    reports.forEach((v,i)=>{
      const y=147+i*40
      hullArt(v.hull,faction[1-dock],223,y+10,35)
      txt(v.name,263,y+6,white)
      const ids=[...v.ids].map(shortName)
      txt(ids.slice(0,9).join(' / ')||'NO CONFIRMED EQUIPMENT',451,y+3,dim,1)
      if(ids.length>9)txt(ids.slice(9).join(' / '),451,y+16,dim,1)
    })
  }else if(modal==='demo'){
    label(db[pick].name+' / LEVEL 1',640,125,c,3)
    demo(pick,209,183,862,267)
    txt(tactics[pick],640,486,white,2,'center')
  }else{
    label('BLUEPRINTS / '+(libraryPage+1)+' OF 2',640,108,c,3)
    label('LOAD REFITS THIS SLOT. NORMAL COSTS AND RESALE RULES APPLY.',640,152,dim,2)
    for(let j=0;j<5;j++){
      const i=j+5*libraryPage,p=plans[i],y=193+j*69
      txt(i+1,188,y+11,dim)
      if(p){
        hullArt(p.id,faction[dock],264,y+17,47);txt(shipTitle(p),320,y+10,white);txt((planPreview(p).cost??'-')+' CR',523,y+10,c)
      }else txt('EMPTY',320,y+10,edge)
      button(p?'OVERWRITE':'SAVE',690,y,154,39,b?()=>{plans[i]=clone(b);notifyPilot(storeLocal('plans111',plans)?'SAVED ON DEVICE':'SAVED FOR THIS SESSION ONLY')}:null)
      button('LOAD',863,y,104,39,p?()=>planLoad(p):null,c)
      button('DELETE',979,y,119,39,p?()=>{plans[i]=null;storeLocal('plans111',plans)}:null)
    }
    button('PAGE',212,563,137,44,()=>libraryPage=1-libraryPage)
    if(clock<until)label(notice,629,581,gold,2)
  }
  button('BACK',909,563,167,44,()=>modal='')
}
function saveName(){snapshot();fleets[dock].ships[shipIndex].name=inputName.trim();modal=''}
