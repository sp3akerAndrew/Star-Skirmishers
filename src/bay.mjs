function honors(b,redTeam,x,y){
  for(let i=0;i<Math.min(b.kills,5);i++){
    const u=x+14*i
    if(redTeam){star(u,y,5,red);rect(u-3,y-3,7,7,orange);rect(u-1,y-1,3,3,gold)}
    else {star(u,y,5,ice);rect(u-1,y-2,3,5,ice);rect(u-2,y-1,5,3,white)}
  }
}
let dock=0,tab=0,pick='w14',undoList=[],base,swapKey='',shipIndex=0,modal='',notice='',until=0

function notifyPilot(t){notice=t;until=clock+2}

function selectShip(i){shipIndex=i;swapKey='';modal='';until=0}

function startBay(i){
  dock=i;undoList=[];base=clone(fleets[i]);tab=0;pick='w14'
  selectShip(Math.max(0,base.ships.findIndex(Boolean)))
  if(!base.ships.some(Boolean))modal='hull'
  go('bay')
}

function snapshot(){undoList.push([clone(fleets[dock]),shipIndex])}

function backDraft(){
  if(!undoList.length)return
  const [f,i]=undoList.pop();fleets[dock]=f;selectShip(i)
}

function resetDraft(){snapshot();fleets[dock]=clone(base);selectShip(Math.max(0,base.ships.findIndex(Boolean)))}

function edit(id,up){
  const f=fleets[dock],err=reason(f,shipIndex,id,up)
  pick=id;swapKey=''
  if(err)return notifyPilot(err)
  snapshot();changeLevel(f,shipIndex,id,up);until=0
}

function slotSelect(k){
  const b=fleets[dock].ships[shipIndex],p=b[k[0]]
  if(swapKey&&swapKey[0]===k[0]){
    const i=p.indexOf(k),j=p.indexOf(swapKey)
    if(i!==j){snapshot();[p[i],p[j]]=[p[j],p[i]]}
    swapKey=''
  }else swapKey=p.length>1?k:''
  tab=db[k].tab;pick=k
}
const roman=['I','III','II']

function hullArt(id,f,x,y,size){
  const h=hulls[id],k=size/Math.max(h.w,h.h)
  shipSprite(f,id,x,y,h.w*k,h.h*k)
}

function badge(k,x,y,scale=1){
  const factionId=faction[dock]===1?1:0,i=['w1','w2','w3','w4','w6','w7','w8','w9','w10','w11','w12','w13','w14','w15','a16'].indexOf(k)
  ctx.save();ctx.translate(x,y);ctx.scale(scale,scale)
  if(k==='w6'){rect(-21,6,33,4,'#697994');rect(-17,-6,19,13,'#536a89')
    rect(-13,-9,13,3,ice);rect(-11,-5,17,9,'#b0c6da');rect(-10,-3,8,5,edge)
    rect(4,-4,22,7,'#637495');rect(5,-3,21,2,white);rect(23,-5,7,9,dim)
    for(let j=0;j<4;j++)rect(8+4*j,-1,2,4,dark)
    rect(-18,-3,4,5,gold)}else if(i>=0){
    ctx.globalCompositeOperation='lighten'
    const sy=factionId?[171,214,255,296,336,378,419,461,501,541,581,621,661,703,744][i]:[176,222,264,307,352,396,440,484,527,570,611,650,688,728,767][i]
    if(!i){
      if(factionId)ctx.drawImage(sprites[11],1232,159,284,77,-32,-9,64,18)
      else ctx.drawImage(sprites[10],1270,148,250,85,-32,-11,64,22)
    }else ctx.drawImage(sprites[10+factionId],factionId?27:34,sy-16,factionId?90:100,32,-33,-11,66,22)
  }else{
    const c=factions[faction[dock]].color
    if(k==='a1'){for(let j=0;j<6;j++)rect(-j*2,j*4-10,4*j+2,2,c)}
    if(k==='a3'){for(let j=-1;j<=1;j++)for(let n=-18;n<19;n+=2)rect(n,j*(n+18)*.27,2,2,c)}
    if(k==='a7'){for(const r of [4,8,11])circle(0,0,r,c)}
    if(k==='a8')for(let j=0;j<36;j++)rect(j-18,Math.sin(j*.4)*9,2,2,'#6ffaff')
    if(k==='a11'){circle(0,0,11,c);star(0,0,6,white)}
    if(k==='s1'||k==='s2')for(let i=0;i<(k==='s1'?3:2);i++)for(let j=-4;j<=4;j++)rect(i*11-6-2*Math.abs(j),j*2,5,3,c)
    if(k==='s3'){circle(0,0,9,c);rect(8,-5,5,8,white);rect(4,-5,5,3,white)}
    if(k==='s4')for(let j=-1;j<2;j++){panel(j*10-5,-8,10,16,c,'#59677a');rect(j*10-4,-6,7,3,white)}
    if(k==='s5'){panel(-17,-9,32,18,c);for(let i=-13;i<12;i+=7)rect(i,-5,5,10,jade);rect(15,-3,3,6,c)}
    if(k==='s6'){rect(-16,-7,32,14,'#68778d');for(let i=-13;i<16;i+=5){rect(i,-9,3,18,'#d97e39');rect(i,-7,3,4,gold)}rect(-19,-2,38,4,c)}
    if(k==='s7'){for(let j=0;j<4;j++){ctx.rotate(PI/2);for(let i=.14;i<1.5;i+=.1)rect(10*Math.cos(i),10*Math.sin(i),2,2,c)}}
  }
  ctx.restore()
}

function inspect(b,id,accent){
  const info=db[id],level=b.levels[id]||0,limit=level===info.max
  const compare=clone(b)
  if(!limit){
    if(!level&&compare[id[0]])compare[id[0]].push(id)
    compare.levels[id]=level+1
  }
  const current=stats(b),next=stats(compare)
  const properties=(st,l)=>{
    const q=spec(id,Math.max(1,l),st.base),rows={}
    if(info.tab===2){
      for(const k of ({s1:['v'],s2:['a'],s3:['r'],s4:['hp','m','a'],s5:['bat'],s6:['regen'],s7:['sectors','shield']})[id])
      rows[({v:'SPEED',a:'ACCELERATION',r:'TURN',hp:'HULL HP',m:'MASS',bat:'BATTERY',regen:'ENERGY / S',sectors:'SECTORS',shield:'HITS / SECTOR'})[k]]=+st[k].toFixed(2)
    }else{
      if(q.d)rows[id==='w4'?'DIRECT HIT':q.drain?'DAMAGE / S':id==='w10'?'MAX DAMAGE':id==='w15'?'BASE DAMAGE':id==='w14'||id==='w7'||id==='w6'?'DAMAGE EACH':'DAMAGE']=+(q.d*(info.tab?1:st.damage)).toFixed(3)
      if(q.r)rows[id==='w9'?'SENSOR':'RANGE']=q.r
      rows.ENERGY=(+q.e.toFixed(1)||'')+(q.e&&q.drain?' + ':'')+(q.drain?(+q.drain.toFixed(1))+'/S':'')
      if(id==='w1')rows.TRACKING=['NONE','NONE','NONE','LIGHT','HIGH'][q.l]
      else if(q.n>1)rows[id==='w4'?'SHARDS X DMG':'COUNT']=id==='w4'?q.n+' X '+(+(7*st.damage).toFixed(2)):q.n
      else if(q.duration)rows[id==='w10'?'CHARGE':'DURATION']=q.duration===Infinity?'POWERED':q.duration+' S'
      else if(q.force)rows[id==='w6'?'TURN RAD/S':'PULL']=q.force
      else if(q.v)rows.VELOCITY=q.v
      else if(q.c)rows.RELOAD=q.c+' S'
      if(!l)for(const k in rows)rows[k]='-'
    }
    return rows
  }
  const left=properties(current,level),right=properties(next,limit?level:level+1)
  txt(info.name,839,90,white,3)
  txt(level?'LV '+level+' / '+info.max:info.tab===2?'STOCK':'NOT INSTALLED',840,132,accent)
  if(info.tab===2)badge(id,1130,146,2.5)
  else {
    demo(id,1014,116,238,61)
    if(hot(1014,116,238,61,()=>modal='demo'))rect(1014,116,238,61,'#ffffff28')
    txt('L1 / ENLARGE',842,161,dim)
  }
  txt(info.desc,840,184,paper,info.desc.length>34?1:2)
  rect(838,210,418,27,'#ffffff20')
  txt('STAT',845,217);txt('NOW',1102,217,white,2,'right');txt(limit?'MAX':'NEXT',1244,217,white,2,'right')
  Object.keys(right).forEach((k,i)=>{
    const y=246+i*25
    txt(k,845,y,dim);txt(left[k],1102,y,white,2,'right');txt(right[k],1244,y,left[k]===right[k]?white:jade,2,'right')
    rect(840,y+19,414,1,'#73829370')
  })
  txt('MASS +'+extraMass(id,level)+'% > +'+extraMass(id,Math.min(4,level+1))+'%',840,351,accent)
  if(info.tab!==2){
    const q=spec(id,Math.max(level,1),current.base),p=spec(id,Math.min(4,level+1),current.base)
    const cycle=q.c?('RELOAD '+(level&&q.c!==p.c?q.c+'>':'')+p.c+'S'):'CONTINUOUS'
    txt(id==='a1'?'CLOAK -20% SPEED/ACCEL':cycle,1250,353,dim,id==='a1'||cycle.length>15?1:2,'right')
  }
  info.levels.forEach((t,j)=>{
    const y=380+j*30,active=j===level
    if(active)panel(838,y,418,28,accent,faction[dock]?'#432511':'#14334b')
    txt(j+1,846,y+7,j<level?jade:active?accent:dim)
    txt(t,878,y+7,j<level?jade:active?white:dim,t.length>31?1:2)
  })
  const err=reason(fleets[dock],shipIndex,id)
  button(err||(level?'UPGRADE':'INSTALL')+'   '+price(b,id,level+1)+' CR',840,541,414,50,err?null:()=>edit(id,true),paper,err?2:3)
}

function bay(){
  const f=fleets[dock],redTeam=faction[dock],accent=factions[redTeam].color,line=accent+'a8',fill='#080e17',hilite=accent+'32',b=f.ships[shipIndex]
  rect(0,0,1280,720,'#020407')
  panel(4,4,1272,58,line,fill);logo(redTeam,24,9,.71)
  for(let j=0;j<3;j++)button(tabs[j],379+211*j,11,201,43,()=>{tab=j;pick=lists[j][0];swapKey='';until=0},tab===j?accent:paper,3)
  panel(1032,10,227,45,line)
  txt(mode==='sandbox'?'UNLIMITED':f.cash+' CR',1245,23,white,3,'right')
  panel(4,70,1272,537,line,fill);rect(517,71,2,534,line);rect(821,71,2,534,line)
  txt(tabs[tab],21,87,white,3);txt(b?(mode==='sandbox'?'FREE':investment(b)+' / '+f.cap+' CR'):'SELECT HULL',497,90,paper,2,'right')
  rect(17,117,485,1,line)
  lists[tab].forEach((id,j)=>{
    const y=122+j*32,lv=b?.levels[id]||0
    const over=hot(13,y,411,31,()=>{pick=id;swapKey='';until=0})
    if(pick===id||over)panel(12,y,496,31,over?white:line,pick===id?hilite:'#27303b')
    else rect(19,y+30,480,1,'#39404d')
    badge(id,52,y+15);txt(id==='w6'?'AUTOCANNON':db[id].name,96,y+9,white)
    for(let k=0;k<db[id].max;k++){
      const col=k<(b?.paid[id]||0)?accent:k<lv?jade:dim
      panel(329+k*18,y+9,14,14,col,k<lv?col:dark)
    }
    button('-',428,y+3,35,24,lv&&!(id===gift(b)&&lv===1)?()=>edit(id,false):null)
    button('+',469,y+3,35,24,lv===db[id].max?null:()=>edit(id,true))
  })
  if(tab){
    txt('INSTALLED',24,420,accent);txt('NEW THIS ROUND',24,451,jade)
    txt('SELECT A ROW TO INSPECT IT.',24,509,dim)
    txt('USE + OR - TO CHANGE ITS LEVEL.',24,538,dim)
    txt('BEGIN SKIRMISH LOCKS PURCHASES.',24,567,dim)
  }
  if(b){
    const st=stats(b),trial=clone(b);trial.levels[pick]=Math.min(4,(b.levels[pick]||0)+1);const st2=stats(trial)
    label(roman[b.id]+'  '+st.name,670,87,white,3)
    hullArt(b.id,redTeam,662,159,78)
    button('NAME',717,124,92,30,()=>{inputName=b.name;modal='name'},accent)
    button('PLANS',717,163,92,30,openPlans)
    if(mode!=='sandbox')button('INTEL',530,124,83,30,()=>modal='intel')
    if(mode!=='sandbox'){txt(b.kills+' K',539,166,gold);honors(b,redTeam,543,193)}
    label(b.name||'SHIP '+(shipIndex+1),670,205,paper,2)
    ;[['HP','hp'],['SPEED','v'],['ACCEL','a'],['TURN','r'],['MASS','m'],['BATTERY','bat'],['REGEN','regen'],['SECTOR','shield']].forEach(([k,prop],j)=>{
      const y=226+19*j,now=st[prop],after=st2[prop],changed=now!==after
      txt(k,532,y,dim)
      const fmt=v=>''+(+v.toFixed(prop==='m'?2:1))
      txt(fmt(now)+(changed?' > '+fmt(after):''),805,y,changed?(after<now||prop==='m'?orange:jade):white,2,'right')
    })
    if(f.free){
      txt('EXTRA SLOTS / TAB FOR KEYS',541,390,ice,1)
      ;[...b.w,...b.a].forEach((id,j)=>{
        const x=531+139*Math.floor(j/10),y=407+j%10*15
        const key=pilot(b,0).gear[j].key
        if(hot(x,y-2,136,14,()=>slotSelect(id))||swapKey===id)rect(x,y-2,135,14,hilite)
        txt(binding(0,key)+' '+shortName(id)+' L'+b.levels[id],x,y,gold,1)
      })
    }else{
    let y=384
    for(let type of ['w','a']){
      const p=b[type],w=type==='w'
      txt(w?'WEAPONS':'ABILITIES',534,y,accent);txt(p.length+'/'+(w?capacity(b.id):abilitySlots(b.id)),804,y,accent,2,'right')
      y+=19
      p.forEach((id,i)=>{
        let lineY=y
        const hover=hot(529,lineY-3,280,20,()=>slotSelect(id))
        if(hover||swapKey===id)rect(529,y-3,280,20,hilite)
        txt(binding(dock,w?3+i:i===2?10:7+i).slice(0,5),534,y,gold)
        txt(shortName(id),607,y);txt('L'+b.levels[id],804,y,jade,2,'right');y+=18
      })
      y+=3
    }
    }
    button('SELL  +'+refund(b)+' CR',535,566,269,28,()=>modal='sell',paper)
    inspect(b,pick,accent)
  }else {
    button('ADD HULL',555,300,230,55,()=>modal='hull',accent)
    txt(db[pick].name,840,99,accent,3);txt(db[pick].desc,840,162,white)
    txt('SELECT A SHIP OR BUY A HULL.',840,229,paper)
  }
  panel(4,617,1272,99,line,fill)
  for(let i=0;i<f.ships.length;i++){
    const ship=f.ships[i],pitch=Math.min(150,Math.floor(772/f.ships.length)),x=15+i*pitch,ww=pitch-5
    const hover=hot(x,627,ww,63,()=>{selectShip(i);if(!ship)modal='hull'})
    panel(x,627,ww,63,hover?white:i===shipIndex?accent:line,i===shipIndex?'#23364b':'#111a29')
    txt(i+1,x+5,635,paper,ww<100?1:2)
    if(ship){
      hullArt(ship.id,redTeam,x+(ww<100?16:36),665,ww<100?27:41)
      txt(investment(ship),x+ww-4,637,white,2,'right')
      txt(ship.w.length?'CR':'ARM!',x+ww-5,663,ship.w.length?dim:red,ww<100&&!ship.w.length?1:2,'right')
    }else label('+',x+ww/2,646,dim,3)
  }
  if(f.ships.length<5)txt(mode==='sandbox'?'ESC IN FLIGHT TO REFIT':f.ships.length+' FLEET SLOTS',185+154*(f.ships.length-1),648,dim,2)
  button('UNDO',799,631,105,53,undoList.length?backDraft:null)
  button('RESET',915,631,110,53,undoList.length?resetDraft:null)
  button(mode==='sandbox'?'FLY':mode==='academy'?'CHECK':'READY',1042,628,217,59,()=>{
    if(mode==='sandbox'&&b)return sandboxLaunch()
    if(valid(f))return notifyPilot(valid(f))
    if(mode==='academy')return passLesson()
    modal='ready'
  },accent,3)
  const err=valid(f)
  const down=underneath(),row=lists[tab][Math.floor((my-122)/32)]
  let hint=swapKey?'CLICK ANOTHER '+(swapKey[0]==='w'?'WEAPON':'ABILITY')+' TO SWAP KEYS':err||(b&&reason(f,shipIndex,pick).startsWith('SHIP LIMIT')?'SELL LEVELS OR ADD A NEW HULL':'ARROWS BROWSE / ENTER BUY / MINUS SELL')
  if(b&&!err&&f.cap-investment(b)<100)hint='NO UPGRADE FITS. UNSPENT CREDITS STAY WITH THE FLEET.'
  if(b&&row&&mx>=428&&mx<=504&&down){
    const lv=b.levels[row]||0
    if(mx<464&&lv)hint='REMOVE '+db[row].name+' LEVEL '+lv+'   +'+(price(b,row,lv)*(lv===b.paid[row]?.5:1))+' CR'
    else if(mx>468)hint=reason(f,shipIndex,row)||'BUY '+db[row].name+' LEVEL '+(lv+1)+'   -'+price(b,row,lv+1)+' CR'
  }
  txt(mode==='sandbox'?'SANDBOX':mode==='academy'?'TRAINING':'P'+(dock+1)+' / '+(f.cap-(b?investment(b):0))+' CR LEFT',18,695,accent)
  if(mode==='academy')hint='BUY A HULL AND A WEAPON THEN PRESS CHECK'
  txt(clock<until?notice:hint,267,695,clock<until||err?gold:dim)
  if(hot(954,686,122,32,pause))rect(954,686,122,30,edge)
  txt('ESC MENU',963,695,ice)
  if(modal){
    targets=[];rect(0,0,1280,720,'#010208de')
    if(modal==='hull')hullPicker(f,accent)
    else if(['plans','review','name','intel','demo'].includes(modal))bayOverlay(f,b,accent)
    else{
      const ready=modal==='ready'
      panel(211,215,858,290,line,fill)
      label(ready?'FLEET READY?':'SELL '+hulls[b.id].name+'?',640,257,accent,4)
      label(ready?f.cash+' CR WILL CARRY OVER. CHOOSE YOUR LEAD SHIP NEXT.':'RETURN '+refund(b)+' CR FOR HULL AND EQUIPMENT.',640,327,white,2)
      label('COMMITTED PURCHASES RETURN 50%. NEW PURCHASES RETURN 100%.',640,359,dim,2)
      button('CANCEL',310,412,277,52,()=>modal='')
      button(ready?'READY':'SELL',693,412,277,52,()=>{
        modal=''
        if(ready){deployScreen(dock,false)}
        else{snapshot();sell(f,shipIndex);selectShip(Math.max(0,f.ships.findIndex(Boolean)))}
      },accent,3)
    }
  }
}

function hullPicker(f,c){
  panel(56,92,1168,533,c,'#080d16')
  txt('SELECT HULL',96,122,c,4);txt(teamName(dock)+'  /  +'+(factions[f.fac]?db[factions[f.fac].free].name+' I   '+factions[f.fac].cost:'TRAINING'),96,166,c);txt(mode==='sandbox'?'UNLIMITED':f.cash+' CR',1180,132,paper,4,'right')
  hullOrder.forEach((i,index)=>{
    const temp=fleet(2000,1,false,f.fac);temp.cash=250;purchase(temp,0,i);const h=stats(temp.ships[0])
    const x=92+371*index
    panel(x,199,351,325,edge,'#0e1723')
    label(h.name,x+175,222,white,3)
    hullArt(i,faction[dock],x+175,321,116)
    label('SPEED '+(+h.v.toFixed(1))+' / TURN '+(+h.r.toFixed(1)),x+175,394,paper,2)
    label(capacity(i)+' GUNS / '+h.sectors+' SECTORS',x+175,421,dim,2)
    button(mode==='sandbox'?'SELECT':'BUY  250 CR',x+30,458,291,46,f.cash<250?null:()=>{snapshot();purchase(f,shipIndex,i);selectShip(shipIndex);tab=0;pick='w14'},c,3)
  })
  txt(f.cash<250?'NEED 250 CR. REMOVE EQUIPMENT OR UNDO.':'ADD A WEAPON TO EACH HULL BEFORE READY.',97,568,paper)
  button('PLANS',752,551,182,46,openPlans)
  button('BACK',962,551,219,46,()=>modal='')
}
