// Bug reports, and the debug log of a fight that is sent if the player allows it. Both go to the game server, into
// tables that other players cannot read. Neither says who sent it.
const about={client:'js',version:'1.11 '+build}

// The log of the current fight, online or against the computer: [ms, kind, ...details], oldest first. Kinds are
//   key: action, 0 released / 1 pressed / 2 held but ignored, screen, ms from the key press until the game handled it
//   step: step, keys the ship flies with from this step on, as bits in the order of `actions`
//   news: server step, keys the server used for the step before, keys sent for it (null if none), steps played ahead,
//     server time in seconds. Four times a second, and whenever those two keys differ.
//   event: name, details
let allowLogging=getLocal('logging',false)===true,journal=[],newsAt=0
const actions=['thrust','left','right','weapon 1','weapon 2','weapon 3','weapon 4','ability 1','ability 2','jump','ability 3']
const maxLog=65536
function toggleLogging(){allowLogging=!allowLogging;storeLocal('logging',allowLogging);journal=[]}
const watched=()=>['launch','fight'].includes(state)&&(mode==='online'||solo&&['standard','custom'].includes(mode))
function logged(kind,...entry){
  if(!allowLogging||!watched())return
  journal.push([Math.round(performance.now()*10)/10,kind,...entry])
  if(journal.length>12000)journal.splice(0,4000)
}
/** change: 0 released, 1 pressed, 2 still held although the game had let go of it. Only keys of the game are kept. */
function logKey(e,change){
  const k=bindings.map(row=>row.indexOf(e.code)).find(k=>k>=0)
  if(k!==undefined)logged('key',actions[k],change,state,Math.max(0,Math.round(performance.now()-e.timeStamp))||0)
}
function logNews(step,used,sent,...more){
  const now=performance.now()
  if((sent===null||sent===used)&&now>=newsAt&&now-newsAt<250)return
  newsAt=now;logged('news',step,used,sent,...more)
}
/** For fights that run in the browser alone. Online ones have the steps of the server. */
let steps=0,lastMask=0
function logSteps(row){
  if(!allowLogging||!watched())return
  const mask=row.slice(0,11).reduce((all,down,k)=>down?all|1<<k:all,0)
  if(mask!==lastMask||!steps)logged('step',steps,mask)
  lastMask=mask;steps++
}
/** As much of the end of the fight as the server accepts, as plain ASCII. */
export function packLog(entries,extra,max=maxLog){
  const plain=value=>JSON.stringify(value).replace(/[^\x20-\x7e]/g,'?')
  const start=plain({...extra,actions,log:[]}).slice(0,-2),kept=[]
  let size=start.length+2
  for(let i=entries.length-1;i>=0;i--){
    const text=plain(entries[i])
    if((size+=text.length+1)>max)break
    kept.push(text)
  }
  return start+kept.reverse().join()+']}'
}
/** Called when a fight is over. If the server cannot be reached, the log is dropped. */
function sendLog(){
  const entries=journal
  journal=[];steps=0
  if(!allowLogging||!entries.some(e=>e[1]==='step'))return
  toServer('sendDebugLog',{...about,log:packLog(entries,{mode,rules:version})}).catch(()=>{})
}
/** Uses the connection of an online match if there is one. */
function toServer(reducer,args){
  if(online.link&&online.status==='ready')return online.link.call(reducer,args)
  return spacetime.callOnce({...onlineServer,token:onlineToken(),onToken:onlineToken},reducer,args)
}

// The report screen. The text is typed into a real text box, so that every keyboard, phone and language works.
const note=document.querySelector('#note')
let reportKind='bug',reportStatus=''
function openReport(){reportStatus='';go('report')}
function pickKind(kind){reportKind=kind;reportStatus='';setTimeout(()=>note.focus())}
async function sendReport(){
  const text=note.value.trim()
  if(!text||reportStatus==='sending')return
  reportStatus='sending'
  try{
    await toServer('sendReport',{kind:{tag:reportKind==='bug'?'Bug':'Suggestion'},text,...about})
    note.value='';reportStatus='sent'
  }catch(e){
    // Refusals are written for players. Anything else means that the server is out of reach or does not take reports.
    reportStatus=e?.name==='SenderError'?String(e.message).toUpperCase().slice(0,70):'COULD NOT REACH THE SERVER. TRY AGAIN.'
  }
}
function reportView(){
  shadeTitle('BUGS + SUGGESTIONS','WHAT WENT WRONG, OR WHAT WOULD MAKE THE GAME BETTER?')
  ;['bug','suggestion'].forEach((kind,i)=>button(kind.toUpperCase(),240+i*410,186,390,48,()=>pickKind(kind),reportKind===kind?gold:paper,3))
  panel(240,252,800,226,ice)
  label('PLEASE LEAVE OUT NAMES AND OTHER PERSONAL DETAILS.',640,496,dim,2)
  const sending=reportStatus==='sending',empty=!note.value?.trim()
  if(reportStatus)label(sending?'SENDING'+'.'.repeat(1+clock*2%3):reportStatus==='sent'?'THANK YOU. YOUR REPORT WAS SENT.':reportStatus,640,526,sending?dim:reportStatus==='sent'?jade:red,2)
  button('SEND',344,552,592,45,sending||empty?null:sendReport,ice,3)
  button('BACK',490,612,300,40,()=>go('home'))
}
/** The two entries for all this on the main menu. */
function feedbackMenu(){
  button('BUGS + SUGGESTIONS',778,528,449,46,openReport,paper,3)
  const over=hot(778,586,449,82,toggleLogging)
  panel(778,586,449,82,over?white:allowLogging?jade:edge,over?'#1b3049':'#0a1425')
  txt('ALLOW DEBUG LOGGING',794,599,white)
  panel(1132,594,81,24,allowLogging?jade:dim,allowLogging?'#12402f':'#141d2b')
  rect(allowLogging?1189:1136,598,20,16,allowLogging?jade:dim)
  label(allowLogging?'ON':'OFF',allowLogging?1161:1185,599,allowLogging?jade:paper,2)
  txt('THIS ANONYMOUS DATA HELPS US',794,628,paper)
  txt('MAKE THE GAME BETTER, FASTER.',794,647,paper)
}
