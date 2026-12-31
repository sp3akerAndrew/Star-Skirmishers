'use strict'
const {createCanvas,Image}=require('@napi-rs/canvas'),fs=require('fs'),assert=require('node:assert/strict')
const cvs=createCanvas(1280,720);cvs.style={};cvs.getBoundingClientRect=()=>({left:0,top:0,width:1280,height:720})
let cb,t=0,soundNodes=0,decoded=0
const data=new Map()
const oldScheme=[['KeyW','KeyA','KeyD','KeyF','KeyG','KeyH','KeyT','KeyV','KeyB','KeyC'],['ArrowUp','ArrowLeft','ArrowRight','Numpad4','Numpad5','Numpad6','Numpad8','Numpad1','Numpad2','Numpad3']]
data.set('ss11-bindings',JSON.stringify(oldScheme))
const localStorage={getItem:k=>data.get(k)??null,setItem:(k,v)=>data.set(k,v)}
function check(...args){assert(args.every(Number.isFinite))}
const ramp={setValueAtTime:check,exponentialRampToValueAtTime:(v,t)=>{check(v,t);assert(v>0)},linearRampToValueAtTime:check}
function soundNode(){soundNodes++;return {start:check,stop:check,connect(){},frequency:ramp,gain:ramp,playbackRate:{},Q:{}}}
class AudioContext{
 sampleRate=44100
 currentTime=0
 createOscillator=soundNode
 createGain=soundNode
 createBufferSource=soundNode
 createBiquadFilter=soundNode
 createDynamicsCompressor(){return {threshold:{},ratio:{},attack:{},release:{},connect(){}}}
 decodeAudioData=async bytes=>{assert(bytes.byteLength>44);decoded++;return {}}
 createBuffer(n,len){return {getChannelData:()=>new Float32Array(len)}}
}
const document={createElement:()=>createCanvas(1,1),querySelector:s=>s==='canvas'?cvs:{classList:{toggle(){}},remove(){}},querySelectorAll:()=>[]},window={AudioContext},requestAnimationFrame=f=>cb=f
const test=fs.readFileSync('Star_Skirmishers_1.13.html','utf8').split('<script type=module>')[1].split('</script>')[0]
const render=(ms=16)=>cb(t+=ms)
const save=f=>{render();if(process.env.SS_CAPTURE)fs.writeFileSync('/tmp/'+f+'.png',cvs.toBuffer('image/png'))}
const assertState=(x,y)=>assert.equal(x,y)
const press=code=>{window.onkeydown({code,preventDefault(){}});render();window.onkeyup({code})}
const tap=(clientX,clientY)=>{cvs.onpointerdown({clientX,clientY,button:0});render()}
eval('(async()=>{'+test+`
assert.equal(bindings[0][9],'KeyC');assert.equal(bindings[1][9],'Numpad3')
assert.equal(new Set(bindings.flat()).size,24)
bindings=clone(defaults);saveKeys()
capture=[0,10];bind('KeyQ');assert(!extraKeys.includes('KeyQ'));assert.equal(extraKeys.length,17)
// Mouse buttons can be bound, and count while they are held.
capture=[0,3];cvs.onmousedown({button:2,preventDefault(){}});assert.equal(bindings[0][3],'Mouse2');assert.equal(capture,null)
state='fight';solo=true;cvs.onmousedown({button:2,clientX:300,clientY:300,preventDefault(){}});assert(readKeys(0)[3])
pendingKeys.clear();window.onmouseup({button:2,preventDefault(){}});assert(!readKeys(0)[3]);state='home'
bindings=clone(defaults);saveKeys()
save('ssHome');tap(197,405);tap(469,397);tap(550,360);save('ssChoice');assert.equal(state,'choose')
tap(756,473);tap(1050,526);save('ssChoice2');tap(1099,630);save('ssHull')
tap(573,484);save('ssBay')
tap(573,542);tap(1166,656);tap(814,447);save('ssDeploy')
tap(1100,637);save('ssReady');tap(648,286);tick(2.55);save('ssBattle')
assert.equal(state,'fight')
game.ships[1].hp=0;tick(.02);save('ssAfter')
press('Escape');const remaining=game.after;tick(8);assert.equal(game.after,remaining);press('Escape')
tick(3.01);assert(game.done||game.need.length||game.ships[1].hp>0);save('ssResult')
go('home');choose(false);start(3,3)
for(const i of [0,1]){
 assert.equal(state,'pass');assert.equal(hand.i,i);hand.fn();render()
 tap(573,484);press('Enter');press('ArrowDown');press('Enter');press('Minus')
 assert.deepEqual(fleets[i].ships[0].w,['w14'])
 assert(purchase(fleets[i],1,1));assert(changeLevel(fleets[i],1,'w1'))
 tap(1166,656);tap(814,447);assert.equal(state,'deploy');dispatch()
}
assert.equal(state,'ready');save('ssLocal')
tap(576,391);assert.equal(state,'pass');assert.equal(hand.i,0);hand.fn()
assert(!fleets[0].ships[0].old);assert.equal(fleets[0].cash,300)
deployScreen(0,false);dispatch();render();tap(648,286);assert(fleets[1].ships[0].old)
tick(2.51);save('ssSame');game.ships.forEach(s=>s.hp=0);tick(.02);tick(3.02)
for(const i of [0,1]){assert.equal(state,'pass');assert.equal(hand.i,i);hand.fn();assert(deploying);dispatch()}
save('ssReinforce');assert.equal(state,'resumeReady');tap(608,388);assert.equal(state,'pass')
hand.fn();assert.equal(state,'deploy');dispatch();render();tap(648,286);tick(2.52)
assert(game.ships.every(s=>s.slot===1));game.ships.forEach(s=>s.hp=0);tick(3.05)
assert.equal(state,'results');save('ssTie');assert.equal(record.length,0);assert.deepEqual(ledger,[-1])
nextOutcome();for(const i of [0,1]){assert.equal(hand.i,i);hand.fn();assert.equal(state,'bay');assert.equal(fleets[i].cash,1300);deployScreen(i,false);dispatch()}
assert.equal(state,'ready')
go('home');configure('custom');Object.assign(options,{slots:10,credits:7500});choose(true);start(1,0)
let fl=fleets[0]
for(let i=0;i<10;i++){
 purchase(fl,i,1);for(const k of ['w6','a8','a1','a16'])changeLevel(fl,i,k)
 fl.ships[i].name='LONG NAME 1234'
}
selectShip(9);for(const k of ['w14','w1','w2'])changeLevel(fl,9,k)
save('ssTen');deployScreen(0,false);save('ssRoster');selectShip(9);save('ssRoster2')
startBay(0);const old={id:2,name:'VANGUARD',levels:{w16:5,a1:1,a8:1},w:['w16'],a:['a1','a8']}
const orig=JSON.stringify(old);planLoad(old);save('ssLegacy')
assert(candidate.error.includes('ABILITIES'));assert.equal(candidate.b.levels.a16,4);assert.equal(candidate.b.id,2)
assert.equal(JSON.stringify(old),orig);modal=''
for(let k of lists.flat()){tab=db[k].tab;pick=k;draw(.01)}
go('home');configure('sandbox');Object.assign(options,{free:true,bots:10,fixed:20,moving:20,rocks:50,moon:true})
choose(true);start(3,2);fl=fleets[0];purchase(fl,0,1)
for(const k of lists.flat())while((fl.ships[0].levels[k]||0)<4)assert(changeLevel(fl,0,k))
selectShip(0);save('ssUnlimited');sandboxLaunch()
assert.equal(game.ships.length,51);assert.equal(new Set(game.ships[0].gear.map(q=>q.key)).size,24)
tick(.62);save('ssRange');press('Tab');save('ssKeys');press('Tab');assert.equal(state,'pause');press('Escape');press('Escape')
assert.equal(state,'bay')
go('home');go('academy');save('academy11')
for(let i=0;i<8;i++){
 lessonStart(i);save('training'+i)
 if(i===5){tap(601,479);tap(573,542);tap(1102,640);assert(training.passed);continue}
 if(i===0){for(let n=0;n<90;n++)trainStep([true]);game.ships[0].angle=PI;for(let n=0;n<96&&!training.passed;n++)trainStep([true])}
 if(i===1||i===2)for(let j=0;j<1800&&state==='fight';j++)trainStep([false,false,false,!training.stage,i===1])
 if(i===3)for(let j=0;j<1400&&state==='fight';j++)trainStep([true,false,false,false,!training.stage])
 if(i===4)for(let j=0;j<1500&&state==='fight';j++){
  if(training.stage===1)game.ships[0].angle=PI
  trainStep([false,false,false,false,false,false,false,training.stage===2&&game.shots.some(p=>frame(game.ships[0],p).d<115)])
 }
 if(i===6){for(let j=0;j<610&&state==='fight';j++){const a=[];a[9]=true;trainStep(a)}if(state==='deploy')dispatch()}
 if(i===7)for(let j=0;j<7200&&state==='fight';j++)trainStep(autopilot(game,0,2).slice())
 assert(training.passed,'lesson '+i);console.log(i,training.stage,state,training.passed,game.ships.map(s=>s.hp))
}
assert.equal(completed.length,8)
go('home');configure('sandbox');Object.assign(options,{bots:0,fixed:0,moving:0,rocks:0,moon:false});choose(true);start(2,1)
purchase(fleets[0],0,0);changeLevel(fleets[0],0,'w8');sandboxLaunch()
const flyer=game.ships[0]
place(flyer,900,965,0,400);save('ssOrange');assert(flyer.warning.hit.time>1&&flyer.warning.hit.time<2.5)
tick(.8);save('ssRed');assert(game.soundLatch)
const priorChirp=game.chirp
tick(.1);assert.equal(game.chirp,priorChirp)
go('home');choose(false);start(1,1)
for(const i of [0,1]){hand.fn();purchase(fleets[i],0,0);changeLevel(fleets[i],0,'w1');deployScreen(i,false);dispatch()}
render();tap(648,286);tick(2.52);game.ships[1].hp=0;tick(3.1);assert.equal(state,'results')
assert.deepEqual(record,[0]);tick(5);assert.deepEqual(record,[0]);nextOutcome()
assert.equal(fleets[0].cash,1750);assert.equal(fleets[1].cash,1650)
assert(soundNodes>0);await new Promise(done=>setTimeout(done,1500));assert(decoded>50,decoded+' sounds')
console.log('PASS bundled flows and eight lessons')
})()`).catch(e=>{console.error(e);process.exitCode=1})
