// Plays online fights in the built game against a stand-in for the server, with updates that arrive late or in bursts,
// and checks that the player's own ship and laser follow the keys. Time is simulated, so results are always the same.
import {readFileSync} from 'node:fs'
import assert from 'node:assert/strict'
import {build} from 'esbuild'
import {duel,diff,TAU,frame} from '../src/combat.mjs'
import {fleet,purchase,changeLevel} from '../src/fleet.mjs'

const stub={name:'stub',setup(b){
  b.onResolve({filter:/^spacetimedb\/server$/},()=>({path:'stub',namespace:'stub'}))
  b.onLoad({filter:/.*/,namespace:'stub'},()=>({contents:'export const t=new Proxy({},{get:()=>()=>({default(){return this}})})'}))
}}
const bundle=await build({entryPoints:['spacetimedb/src/sight.ts'],bundle:true,write:false,format:'esm',plugins:[stub]})
const {snapshotFor}=await import('data:text/javascript;base64,'+Buffer.from(bundle.outputFiles[0].text).toString('base64'))

const page=process.argv[2]||'Star_Skirmishers_1.11.html'
const program=readFileSync(page,'utf8').split('<script type=module>')[1].split('</script>')[0]
const random=seed=>()=>((seed=Math.imul(seed^seed>>>15,seed|1),seed^=seed+Math.imul(seed^seed>>>7,seed|61),(seed^seed>>>14)>>>0)/4294967296)

const noop=()=>{},Async=(async()=>{}).constructor
async function open(link){
  const paint={addColorStop:noop},kinds={measureText:()=>({width:1}),createLinearGradient:()=>paint,createRadialGradient:()=>paint,
    getImageData:(x,y,w,h)=>({data:new Uint8ClampedArray(4*w*h)}),createImageData:(w,h)=>({data:new Uint8ClampedArray(4*w*h)})}
  const context=new Proxy({},{get:(_,k)=>kinds[k]||noop,set:()=>true})
  const canvas=()=>({width:1280,height:720,style:{},getContext:()=>context,getBoundingClientRect:()=>({left:0,top:0,width:1280,height:720})})
  const main=canvas(),window={},store={getItem:()=>null,setItem:noop},page={now:0,next:null}
  const document={createElement:canvas,querySelector:q=>q==='canvas'?main:{classList:{toggle:noop},remove:noop},querySelectorAll:()=>[]}
  const args={window,document,localStorage:store,sessionStorage:store,requestAnimationFrame:f=>{page.next=f},performance:{now:()=>page.now},Image:class{set src(_){queueMicrotask(()=>this.onload?.())}decode=async()=>{}},link}
  const game=await new Async(...Object.keys(args),program+'\n;draw=noop=>{};spacetime={connect:link};allowLogging=true;openOnline();return {see:()=>({state,game,online,journal,lag:lagReport()})}')(...Object.values(args))
  return Object.assign(page,{window,see:game.see,frame(ms){page.now+=ms;page.next(page.now)}})
}

/** way(t) is the delay in ms of something sent at t ms. Nothing overtakes what was sent before it. */
async function play({name,seconds=14,down,up=down,fps=60,hitch=()=>0,attack='',turns=null}){
  const chance=random(7),fleets=[0,1].map(()=>{const f=fleet(2000,6,false,1);f.cash=5000;purchase(f,0,1);for(const k of ['w13','s1'])changeLevel(f,0,k);return f})
  if(attack)for(const k of [attack,'s1','s1'])changeLevel(fleets[1],0,k)
  // How far from the enemy each new shot is first drawn, and the farthest that a shot moves in one frame.
  const first=[];let youngest=0,last=null,leap=0
  // Where the enemy was drawn to point at each step, and how far off that was once the server got there. In degrees.
  const drawn=new Map(),off=[],jolts=[];let turnOff=null
  const server=duel(fleets,[0,0],5),ahead=5e6,starts=2500,queue=new Map(),events=[[],[]]
  let step=0,held=0,missed=0,ticks=0,used=[],refused=0,judged=0,astray=0,turnedAt=0,lastDown=0,lastUp=0,o,row=null
  const mail=[],post=(at,run)=>{mail.push({at,run});mail.sort((a,b)=>a.at-b.at)}
  const arrive=(t,way,last)=>Math.max(last,t+way(t))
  const match={code:'AAAAA',phase:'fight',history:[],replaying:false},stamp=ms=>(ahead+ms)/1000
  const api={
    match:()=>match,seats:()=>[{side:0,me:true,name:'A',faction:1,ready:false,away:false},{side:1,me:false,name:'B',faction:1,ready:false,away:false}],
    fleet:()=>({base:fleets[0],draft:fleets[0],lead:0}),sight:()=>row,losses:()=>new Set(),close:noop,
    call(what,a){return new Promise((yes,no)=>{
      lastUp=arrive(page.now,up,lastUp)
      post(lastUp,t=>{
        const bad=a.from>step+240
        if(bad)refused++;else a.keys.forEach((k,i)=>{if(a.from+i>=step)queue.set(a.from+i,k);else if(i===a.keys.length-1&&t>=starts)queue.set(step,k)})
        lastDown=arrive(t,down,lastDown);post(lastDown,()=>bad?no(Error('KEYS OUT OF RANGE')):yes())
      })
    })}
  }
  const page=await open(options=>{o=options;return api})
  const see=t=>{
    const s=structuredClone(snapshotFor(server,0,[],held,events[0].splice(0)))
    const news={...s,step,at:0,clock:0,sent:stamp(t),countdown:(starts-t)/1000}
    lastDown=arrive(t,down,lastDown);post(lastDown,()=>{row=news;o.onChange([news])})
  }
  o.onStatus('ready');see(0)
  const keys=new Map(),wrong={turn:0,beam:0},slow=[];let frames=0,lastAngle=null,change=0,want={turn:0,fire:false},since=0,plan=600,late=null
  const key=(code,on)=>{if(!!keys.get(code)===on)return;keys.set(code,on);page.window[on?'onkeydown':'onkeyup']({code,repeat:false,timeStamp:page.now,preventDefault:noop})}
  for(let t=0;t<seconds*1000;){
    const ms=1000/fps+hitch(t);t+=ms
    // Everything between two frames, in order.
    for(;;){
      const tick=ticks*33.333,letter=mail[0]?.at??Infinity
      if(Math.min(tick,letter)>t)break
      if(letter<=tick){page.now=letter;const m=mail.shift();m.run(m.at);await 0;await 0;await 0;continue}
      ticks++
      const due=Math.floor((tick-starts)*.12)-step
      if(due<=0)continue
      for(let n=0;n<due;n++){
        const k=queue.get(step);queue.delete(step)
        if(k!==undefined){held=k;missed=0}else if(++missed>30)held=0
        // What the server plays while a turn key has been down, or up, for longer than the news needs.
        if(tick>starts+2000&&tick-turnedAt>400){judged++;if((held>>2&1)-(held>>1&1)!==want.turn)astray++}
        server.step([Array.from({length:11},(_,i)=>!!(held>>i&1)),Array.from({length:11},(_,i)=>turns?i===0||i===1&&turns(step)<0||i===2&&turns(step)>0:!!attack&&(i===4?step%150<20:i===2?attack!=='w6'&&step%400<200:i===0))]);step++
        if(drawn.has(step)){
          const wrong=diff(drawn.get(step)-server.ships[1].angle,TAU)*360/TAU;drawn.delete(step)
          off.push(Math.abs(wrong));if(turnOff!==null)jolts.push(Math.abs(wrong-turnOff));turnOff=wrong
        }
        for(const e of server.events)events[0].push({kind:e.kind,side:e.ship?.team??e.t,own:!!e.ship,jumping:false,place:{x:e.x,y:e.y}})
        server.events.length=0
        for(const s of server.ships){s.hp=s.cfg.hp;s.energy=s.cfg.bat}
        // The autocannon only fires at a ship in range.
        if(attack==='w6')Object.assign(server.ships[1],{x:server.ships[0].x+300,y:server.ships[0].y,vx:0,vy:0})
      }
      see(tick)
    }
    if(t>starts+1500&&t>since+plan){
      {const turn=Math.floor(chance()*3)-1;if(turn!==want.turn)turnedAt=t;want={turn,fire:chance()<.5}};since=t;plan=250+chance()*500;late=null
      key('KeyA',want.turn<0);key('KeyD',want.turn>0);key('KeyF',want.fire)
    }
    page.now=t-ms;page.frame(ms)
    const {state,game,online}=page.see()
    if(state!=='fight'||t<starts+1500)continue
    if(turns)drawn.set(online.step,game.ships[1].angle)
    const enemy=game.shots.filter(p=>p.owner===1)
    const fresh=enemy.filter(p=>p.age<youngest-.02)
    if(last&&fresh.length)first.push(Math.max(...fresh.map(p=>frame(game.ships[1],p).d)))
    if(last)for(const p of enemy)if(!fresh.includes(p)&&last.length)leap=Math.max(leap,Math.min(...last.map(o=>frame(o,p).d)))
    youngest=enemy.length?Math.min(...enemy.map(p=>p.age)):Infinity
    last=enemy.map(({x,y})=>({x,y}))
    const angle=game.ships[0].angle,moved=lastAngle===null?0:diff(angle-lastAngle,TAU);lastAngle=angle
    if(process.env.TRACE===name)console.log(Math.round(t),want.turn,want.fire,moved.toFixed(4),'step',online.step,'news',online.sight.step,'at',online.at,'beam',game.lines.filter(l=>l.owner===0).length)
    // Give each change of keys 100 ms: a beam fades that long.
    if(t-since<100)continue
    frames++
    if(want.turn?Math.sign(moved)!==want.turn||Math.abs(moved)<.004:Math.abs(moved)>.015)wrong.turn++
    if(game.lines.some(l=>l.owner===0)!==want.fire)wrong.beam++
  }
  const {journal,lag}=page.see(),count=action=>journal.filter(e=>e[1]==='key'&&e[2]===action&&e[3]===1).length
  if(turns){
    const mean=a=>a.reduce((x,y)=>x+y,0)/a.length,most=a=>[...a].sort((x,y)=>x-y)[Math.floor(a.length*.95)]
    return {name,frames:off.length,off:+mean(off).toFixed(2),most:+most(off).toFixed(2),jolt:+mean(jolts).toFixed(3)}
  }
  if(attack)return {name,shots:first.length,nearest:Math.round(Math.min(...first)),farthest:Math.round(Math.max(...first)),leap:Math.round(leap)}
  return {name,frames,pressed:count('left')+count('right'),logged:journal.filter(e=>e[1]==='news').length,failed:[...new Set(journal.filter(e=>e[2]==='CHECK FAILED').map(e=>e[3]))].join('; '),turn:wrong.turn,beam:wrong.beam,refused,astray:+(astray/judged*100).toFixed(1),lag}
}

const steady=()=>50,rough=random(3),jitter=()=>40+rough()*40
// Every few seconds, updates trickle in more and more slowly until they are over a second late, and then all at once.
const trickle=t=>{const x=(t-6000)%4000;return t<6000||x>2600?50:50+Math.min(1300,x*.55)}
const outage=t=>{const x=(t-6000)%4000;return t<6000||x>700?50:50+700-x}
// Keys, but not news, need up to a third of a second longer for one second in every four.
const keysLate=t=>t>6000&&t%4000<1000?380:50
const results=[]
for(const c of [
  {name:'steady',down:steady},{name:'jitter',down:jitter},{name:'far away',down:()=>150},
  {name:'trickle',down:trickle,up:steady},{name:'outage',down:outage},{name:'hitches',down:steady,hitch:t=>t>6000&&t%2000<17?250:0},
  {name:'slow keys',down:steady,up:keysLate}
])results.push(await play({seconds:30,...c}))
console.table(results.map(({lag,...r})=>({...r,gap:lag.pictures.usual,answer:lag.connection.usual,slowest:lag.connection.slow})))
const shots=[]
for(const weapon of ['w6','w14','w1','w2','w11'])for(const [name,down] of [['steady',steady],['jitter',jitter],['far away',()=>150]])shots.push(await play({name:weapon+' '+name,seconds:20,down,attack:weapon}))
console.table(shots)
// How well the enemy's turning is foreseen. Each pattern gives its turn key for a step of 1/120 second.
const patterns={
  taps:s=>s%90<12?Math.floor(s/90)%2*2-1:0,
  holds:s=>s%240<150?Math.floor(s/240)%2*2-1:0,
  reversals:s=>Math.floor(s/60)%2*2-1
}
const enemyTurns=[]
for(const [kind,turns] of Object.entries(patterns))for(const [name,down] of [['steady',steady],['jitter',jitter],['far away',()=>150]])enemyTurns.push(await play({name:kind+' '+name,seconds:30,down,turns}))
console.table(enemyTurns)
if(!process.env.MEASURE){
  // A muzzle is up to 35 from the middle of its ship. Late news of a shot from close by leaves little time to show it.
  for(const r of shots){assert.ok(r.shots>5,r.name+': the enemy fires');const near=r.name==='w6 far away';assert.ok(r.farthest<(near?120:70),r.name+': enemy shots start at the enemy ship');assert.ok(r.leap<(near?100:40),r.name+': enemy shots fly without jumps')}
  for(const r of results){
    assert.equal(r.refused,0,r.name+': no keys refused')
    assert.ok(r.pressed>5&&r.logged>100,r.name+': keys and news are in the log')
    // The log sums this up: 60 pictures a second, a key shown with the next one, and the way to the server and back.
    const {pictures,keys,connection}=r.lag
    assert.ok(pictures.count>1400&&pictures.usual===17&&keys.count>=r.pressed&&keys.worst<=(r.name==='hitches'?300:17),r.name+': pictures and keys are measured')
    assert.equal(pictures['over 25']>0,r.name==='hitches',r.name+': only real hitches are slow pictures')
    if(['steady','far away'].includes(r.name))assert.ok(Math.abs(connection.usual-(r.name==='steady'?100:300))<=17,r.name+': the connection is measured')
    if(['steady','jitter','far away'].includes(r.name))assert.equal(r.failed,'',r.name+': no check fails on a good connection')
    // Keys more than a second and a half past the last news are not played, so a very late server still shows.
    assert.ok(r.turn<=r.frames*.03,r.name+': the ship turns with the keys')
    assert.ok(r.astray<=1,r.name+': the server turns the ship with the keys, even if they are late')
    assert.ok(r.beam<=r.frames*.02,r.name+': the laser follows its key')
  }
  // Nobody can foresee a new key, so some error stays. Guessing the turn from the last two angles was 18, 21 and 34 off.
  for(const [name,most] of [['taps steady',14],['taps jitter',16],['taps far away',29]])assert.ok(enemyTurns.find(r=>r.name===name).off<most,name+': short enemy turns are foreseen')
  console.log('PASS the ship and its laser follow the keys when updates are late')
}
