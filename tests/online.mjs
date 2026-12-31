import assert from 'node:assert/strict'
import {keyStep} from '../src/online.mjs'
import {maxLead} from '../src/protocol.mjs'

// Plays `seconds` of a fight at some frame rate, with news from the server only when `news(time)` says so.
function play({fps,seconds,delay,news}){
  let step=null,last=0,most=0,capped=0
  for(let frame=0;frame<seconds*fps;frame++){
    const t=frame/fps
    if(news(t))last=Math.max(last,Math.floor((t-delay/2)*120))
    // The server's clock goes on while it is silent, so the aim does too.
    step=keyStep(step,t*120+delay*60+8,last)
    for(let n=Math.round((frame+1)*120/fps)-Math.round(frame*120/fps);n--;)if(step<last+maxLead)step++;else capped++
    most=Math.max(most,step-last)
  }
  return {most,capped,step}
}
const always=()=>true,pause=t=>t<2||t>7
for(const fps of [20,30,60,144,240]){
  for(const delay of [0,.05,.15,.5]){
    const steady=play({fps,seconds:10,delay,news:always})
    assert.equal(steady.capped,0,`${fps} fps with ${delay} s of delay is never held back`)
    const silent=play({fps,seconds:10,delay,news:pause})
    assert.ok(silent.most<=maxLead,`${fps} fps stays within reach of the server during a pause`)
    assert.ok(silent.capped>0)
    assert.ok(Math.abs(silent.step-steady.step)<=30,'the pause leaves no lasting offset')
  }
}
console.log('PASS keys stay within reach of the server')
