const {invoke}=window.__TAURI__.core,{listen}=window.__TAURI__.event
const $=id=>document.getElementById(id)
const say=(id,text)=>{$(id).textContent=text||'';$(id).hidden=!text}

function show(hosted){
  $('closed').hidden=!!hosted;$('open').hidden=!hosted
  if(!hosted)return
  const [first,...others]=hosted.addresses
  $('hostName').textContent=hosted.name
  $('address').textContent=first?'http://'+first:'No network found. Connect to Wi-Fi or plug in a cable.'
  // The code is an SVG drawn by the app itself from the address.
  $('qr').innerHTML=hosted.qr||'';$('qr').hidden=!hosted.qr
  $('code').value=hosted.invite||'';$('invited').hidden=!hosted.invite;$('getCode').hidden=!!hosted.invite
  say('others',others.length?'If that does not open, try '+others.join(' or ')+'.':'')
}

$('start').onclick=async()=>{
  $('start').disabled=true;$('starting').hidden=false;say('hostError')
  try{show(await invoke('start_hosting'))}
  catch(e){say('hostError','The battle could not be opened: '+e)}
  $('start').disabled=false;$('starting').hidden=true
}
$('stop').onclick=async()=>{await invoke('stop_hosting');show(null)}
$('getCode').onclick=async()=>{
  $('getCode').disabled=true;$('getCode').textContent='Connecting\u2026';say('inviteError')
  try{show(await invoke('invite'))}catch(e){say('inviteError','The internet invite did not work: '+e)}
  $('getCode').disabled=false;$('getCode').textContent='Invite someone over the internet'
}
$('copy').onclick=async()=>{
  $('code').select()
  try{await navigator.clipboard.writeText($('code').value)}catch{document.execCommand('copy')}
  $('copy').textContent='Copied';setTimeout(()=>{$('copy').textContent='Copy'},2000)
}
$('play').onclick=()=>invoke('play').catch(e=>say('joinError',e))

async function join(address,button){
  button.disabled=true;say('joinError')
  try{await invoke('play',{address})}catch(e){say('joinError',e)}
  button.disabled=false
}
$('direct').onsubmit=e=>{e.preventDefault();const address=$('typed').value.trim();if(address)join(address,e.submitter||$('direct').querySelector('button'))}

let shown=''
function list(battles){
  // Redraw only on a change, so that a button is never replaced while it is being pressed.
  const now=JSON.stringify(battles)
  if(now===shown)return
  shown=now
  $('battles').replaceChildren(...battles.map(({name,address})=>{
    const item=document.createElement('li'),text=document.createElement('span'),note=document.createElement('small')
    text.textContent=name;note.textContent=address||'Found, but it does not answer. The host may need to allow this app in their firewall.'
    text.append(note);item.append(text)
    if(address){const button=document.createElement('button');button.textContent='Join';button.setAttribute('aria-label','Join '+name);button.onclick=()=>join(address,button);item.append(button)}
    return item
  }))
}
async function search(){
  try{
    const battles=await invoke('nearby')
    list(battles)
    say('none',battles.length?'':'No other battles found yet. This list updates by itself.')
  }catch(e){say('none',String(e))}
  setTimeout(search,2500)
}
async function watch(){
  // Follows changes of the network, and notices if the server stops.
  if(!$('open').hidden)try{const hosted=await invoke('hosting');if(!$('open').hidden)show(hosted)}catch(e){show(null);say('hostError',e)}
  setTimeout(watch,5000)
}

$('showLicense').onclick=async()=>{$('license').querySelector('pre').textContent=await invoke('license');$('license').showModal()}
$('quit').onclick=()=>invoke('quit')
listen('confirm-quit',()=>{if(!$('leave').open)$('leave').showModal()})
search();watch()
