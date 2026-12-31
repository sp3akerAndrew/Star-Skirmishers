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

function hullArt(id,f,x,y,size,gray=false){
  const h=hulls[id],k=size/Math.max(h.w,h.h)
  shipSprite(f,id,x,y,h.w*k,h.h*k,0,gray)
}

function badge(k,x,y,scale=1){
  const factionId=faction[dock]===1?1:0,i=['w1','w2','w3','w4','w6','w7','w8','w9','w10','w11','w12','w13','w14','w15','a16'].indexOf(k)
  ctx.save();ctx.translate(x,y);ctx.scale(scale,scale)
  if(k==='w6'||k==='w17'){
    const big=k==='w17',metal=big?'#be8557':'#8198b6',light=big?'#ffdfa1':'#cde7eb'
    rect(-27,7,35,4,'#445069');rect(-25,6,30,2,metal)
    for(const u of [-23,1])rect(u,8,5,3,dim)
    rect(-26,-7,27,13,'#465572');rect(-24,-7,21,3,light)
    rect(-28,-4,6,8,metal);rect(-27,-3,3,4,gold)
    rect(-17,-10,12,4,metal);rect(-16,-10,9,1,white)
    rect(-13,-5,15,10,metal);rect(-12,-3,10,6,dark)
    for(let i=-11;i<-2;i+=3)rect(i,-2,1,4,gold)
    if(big){
      rect(0,-5,29,10,'#525774');rect(0,-4,29,6,metal);rect(2,-4,25,2,light)
      for(let u of [2,7,21,26]){rect(u,-6,4,12,metal);rect(u,-5,4,2,white)}
      rect(29,-5,3,10,'#d39858');rect(30,-3,2,6,dark)
    }else{
      for(let j of [-5,1]){
        rect(0,j,29,4,'#456084');rect(1,j,28,2,light)
        for(let i=4;i<17;i+=3)rect(i,j+1,2,2,dark)
        rect(24,j-1,5,6,metal);rect(25,j,4,1,white);rect(28,j+1,2,2,gold)
      }
      for(let i of [-22,-19,-16])rect(i,-3,2,7,ice)
    }
  }else if(i>=0){
    ctx.globalCompositeOperation='lighten'
    const sy=factionId?[171,214,255,296,336,378,419,461,501,541,581,621,661,703,744][i]:[176,222,264,307,352,396,440,484,527,570,611,650,688,728,767][i]
    if(!i){
      if(factionId)ctx.drawImage(sprites[11],1232,159,284,77,-32,-9,64,18)
      else ctx.drawImage(sprites[10],1270,148,250,85,-32,-11,64,22)
    }else ctx.drawImage(sprites[10+factionId],factionId?27:34,sy-16,factionId?90:100,32,-33,-11,66,22)
  }else{
    const c=factions[faction[dock]].color
    if(k==='a12'){
      for(const radius of [10,7])circle(0,0,radius,radius===10?red:gold)
      for(let i=-1;i<=1;i++)rect(i*14-2,-2,5,5,i>0?jade:red)
      star(0,0,5,white)
    }
    if(k==='a13'){
      for(let i=0;i<4;i++){ctx.rotate(PI/2);rect(-1,-10,2,8,ice);for(let a=0;a<4;a++)rect(-a,-12+a,2*a+1,1,white)}
      rect(-2,-2,5,5,c)
    }
    if(k==='a14'){
      panel(-16,-8,32,16,c,'#275165');rect(16,-3,3,6,white)
      for(let i=0;i<4;i++)rect(-13+i*7,-5,5,10,jade)
      for(let i=0;i<12;i++)rect(3-i+(i>5?5:0),-11+i*2,4,3,gold)
    }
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
    if(id==='a14'){
      rows['DRAIN']='ALL';rows['RESTART']=q.lock+' S';rows['REGEN']='+'+q.bonus+'%';rows['DURATION']=q.duration+' S'
    }else if(id==='a13'){
      rows['ENERGY / S']=q.drain;rows['THRUST']=Math.round(q.force*100)+'%';rows['REVERSE']=binding(dock,11)
    }else if(id==='a12'){
      rows['TAPS']=3;rows.DAMAGE=q.d;rows.RADIUS=q.r
    }else if(info.tab===2){
      for(const k of ({s1:['v'],s2:['a'],s3:['r'],s4:['hp','m','a'],s5:['bat'],s6:['regen'],s7:['sectors','shield']})[id])
      rows[({v:'SPEED',a:'ACCELERATION',r:'TURN',hp:'HULL HP',m:'MASS',bat:'BATTERY',regen:'ENERGY / S',sectors:'SECTORS',shield:'HITS / SECTOR'})[k]]=+st[k].toFixed(2)
    }else{
      if(q.d)rows[id==='a7'?'DAMAGE / WAVE':id==='w4'?'DIRECT HIT':q.drain?'DAMAGE / S':id==='w10'?'MAX DAMAGE':id==='w15'?'DMG AT 200':id==='w14'||id==='w7'||id==='w6'?'DAMAGE EACH':'DAMAGE']=+((id==='w15'?ramDamage(q,200):q.d)*(info.tab?1:st.damage)).toFixed(3)
      if(id==='w15')rows['DMG AT REST']=+(ramDamage(q,0)*st.damage).toFixed(2)
      if(q.r)rows[id==='w9'?'SENSOR':'RANGE']=q.r
      rows.ENERGY=(+q.e.toFixed(1)||'')+(q.e&&q.drain?' + ':'')+(q.drain?(+q.drain.toFixed(1))+'/S':'')
      if(id==='w1')rows.TRACKING=['NONE','NONE','NONE','LIGHT','HIGH'][q.l]
      else if(q.n>1||id==='a7')rows[id==='w4'?'SHARDS X DMG':id==='a7'?'WAVES':id==='w9'?'MINE CAP':id==='w7'?'PELLETS':'COUNT']=id==='w4'?q.n+' X '+(+(7*st.damage).toFixed(2)):q.n
      else if(q.duration)rows[id==='w10'?'CHARGE':'DURATION']=q.duration===Infinity?'NO TIMER':q.duration+' S'
      else if(q.force)rows[id==='w6'?'TURN RAD/S':'PULL']=q.force
      else if(q.v)rows.VELOCITY=q.v
      if(q.c&&id!=='a1')rows[id[0]==='w'?'RELOAD':'COOLDOWN']=q.c+' S'
      if(id==='a1'){rows.FLICKER=q.l<4?'YES':'NO';rows['CLOAK SPEED']='-20%'}
    }
    if(!l)for(const k in rows)rows[k]='-'
    if(extraMass(id,1)>0)rows['MASS ADDED']=l?'+'+extraMass(id,l)+'%':'-'
    return rows
  }
  const left=properties(current,level),right=properties(next,limit?level:level+1)
  const f=fleets[dock],err=reason(f,shipIndex,id),cost=limit?0:price(b,id,level+1)
  const tier=['I','II','III','IV'],sim=mode==='sandbox',idx=limit?3:level
  txt(info.name,391,90,white,info.name.length>17?2:3)
  txt(level?'LEVEL '+tier[level-1]:'NOT INSTALLED',391,126,accent)
  if(info.tab===2)badge(id,799,115,2.5)
  else{
    demo(id,718,80,157,67)
    if(hot(718,80,157,67,()=>modal='demo'))rect(718,80,157,67,'#ffffff28')
    txt('ENLARGE',824,136,ice,1)
  }
  txt(info.desc,391,161,paper)
  rect(386,193,493,99,'#112438');rect(386,193,4,99,accent)
  txt((limit?'MAX LEVEL ':level?'UPGRADE TO ':'INSTALL ')+tier[idx]+(!info.tab&&b.fac===0?' / BASE':''),404,208,accent)
  button('ALL LEVELS',707,200,160,31,()=>modal='levels',paper)
  const lines=['']
  for(const word of info.levels[idx].split(' ')){
    if((lines.at(-1)+' '+word).trim().length>37)lines.push(word)
    else lines[lines.length-1]=(lines.at(-1)+' '+word).trim()
  }
  lines.forEach((line,i)=>txt(line,404,lines.length===1?252:240+23*i,white))
  txt(info.tab===0&&current.damage!==1?'STATS / -5% DMG':'EQUIPMENT',391,312,dim)
  txt('NOW',689,312,dim,2,'right');txt(limit?'MAX':'NEXT',871,312,accent,2,'right')
  rect(390,336,482,1,edge)
  Object.keys(right).forEach((k,i)=>{
    const y=348+i*26
    txt(k,391,y,paper);txt(left[k]??'-',689,y,white,2,'right')
    txt(right[k],871,y,left[k]===right[k]?dim:jade,2,'right')
  })
  const canRemove=level&&!reason(f,shipIndex,id,false)
  const credit=price(b,id,level)*(level===b.paid[id]?.5:1)
  const labelBuy=limit?'MAX LEVEL':(level?'UPGRADE':'INSTALL')+(sim?'':'  '+cost+' CR')
  button(labelBuy,387,518,canRemove?292:492,48,err?null:()=>edit(id,true),accent,canRemove?2:3)
  if(canRemove)button(sim?'REMOVE':'SELL +'+credit+' CR',694,518,185,48,()=>edit(id,false),paper)
  const text=limit?'ALL UPGRADES INSTALLED':err||(sim?'UNLIMITED CREDITS':(f.cash-cost)+' CR LEFT AFTER PURCHASE')
  label(text,633,581,err&&!limit?orange:dim,2)
}

function levelsView(b,id,accent){
  const info=db[id],now=b.levels[id]||0,tier=['I','II','III','IV']
  panel(173,89,934,542,accent,'#080f19')
  txt(info.name,213,127,white,4)
  txt(info.tab===0&&b.fac===0?'BASE VALUES / ASTRIFER DEALS 5% LESS DAMAGE':'UPGRADES',214,186,dim)
  txt('PRICE',1060,186,dim,2,'right')
  info.levels.forEach((line,index)=>{
    const y=225+index*76,level=index+1,fee=price(b,id,level)
    const next=level===now+1,installed=level<=now
    if(next){rect(196,y,888,65,'#18344a');rect(196,y,5,65,accent)}
    txt(tier[index],217,y+20,installed?jade:next?white:dim,3)
    txt(line,290,y+23,next?white:paper)
    txt(mode==='sandbox'||!fee?'FREE':fee+' CR',1060,y+23,next?gold:dim,2,'right')
    if(installed||next)txt(next?'NEXT':'OWNED',218,y+48,next?accent:jade,1)
  })
  button('BACK',485,554,310,49,()=>modal='',accent,3)
}

function levelPip(x,y,col){
  // Four upright lights. The full row remains the selection target.
  rect(x+2,y,3,15,col);rect(x+1,y+1,5,13,col);rect(x,y+2,7,11,col)
}

function bay(){
  const f=fleets[dock],redTeam=faction[dock],accent=factions[redTeam].color,line=accent+'a8',fill='#080e17',hilite=accent+'32',b=f.ships[shipIndex]
  rect(0,0,1280,720,'#020407')
  panel(4,4,1272,58,line,fill);logo(redTeam,24,9,.71)
  for(let j=0;j<3;j++)button(tabs[j],379+211*j,11,201,43,()=>{tab=j;pick=lists[j][0];swapKey='';until=0},tab===j?accent:paper,3)
  panel(1032,10,227,45,line)
  txt(mode==='sandbox'?'UNLIMITED':f.cash+' CR',1245,23,white,3,'right')
  panel(4,70,1272,537,line,fill);rect(370,71,2,534,line);rect(894,71,2,534,line)
  txt(tabs[tab],19,87,white,3)
  txt('LVL',350,91,dim,2,'right')
  rect(17,117,340,1,line)
  lists[tab].forEach((id,j)=>{
    const y=122+j*32,lv=b?.levels[id]||0
    const over=hot(10,y,354,31,()=>{pick=id;swapKey='';until=0})
    if(pick===id||over){
      rect(10,y,354,31,pick===id?'#172c40':'#192435')
      rect(10,y,4,31,pick===id?accent:edge)
    }else rect(17,y+30,341,1,'#26364a')
    badge(id,45,y+15)
    txt(id==='w6'?'AUTOCANNON':id==='a14'?'SUPERCHARGE':db[id].name,81,y+9,white)
    for(let k=0;k<4;k++){
      const col=k<(b?.paid[id]||0)?accent:k<lv?jade:edge
      levelPip(307+k*12,y+8,col)
    }
  })
  if(tab){
    txt('INSTALLED',24,425,accent);txt('NEW THIS ROUND',24,452,jade)
    txt('SELECT A ROW TO INSPECT.',24,509,dim)
    txt('ENTER BUYS / MINUS SELLS.',24,538,dim)
    txt('L FOR ALL LEVELS.',24,567,dim)
  }
  if(b){
    const st=stats(b),trial=clone(b);trial.levels[pick]=Math.min(4,(b.levels[pick]||0)+1);const st2=stats(trial)
    const full=mode!=='sandbox'&&f.cap-investment(b)<100
    if(full)panel(1041,113,87,80,red,'#542124')
    label(roman[b.id]+'  '+st.name,1085,87,white,3)
    hullArt(b.id,redTeam,1084,153,69)
    button('NAME',1147,124,109,30,()=>{inputName=b.name;modal='name'},accent)
    button('PLANS',1147,163,109,30,openPlans)
    if(mode!=='sandbox')button('INTEL',914,124,106,30,()=>modal='intel')
    if(mode!=='sandbox'){txt(b.kills+' K',928,166,gold);honors(b,redTeam,930,192)}
    label(full?'NO UPGRADE FITS':b.name||'SHIP '+(shipIndex+1),1085,197,full?gold:paper,2)
    txt('SHIP',917,222,dim)
    txt('NOW',1133,222,dim,2,'right');txt('NEXT',1252,222,accent,2,'right')
    rect(915,240,340,1,edge)
    ;[['HP','hp'],['SPEED','v'],['ACCEL','a'],['TURN','r'],['MASS','m'],['BATTERY','bat'],['REGEN','regen'],['SECTOR','shield']].forEach(([k,prop],j)=>{
      const y=246+18*j,now=st[prop],after=st2[prop],changed=now!==after
      txt(k,917,y,dim)
      const fmt=v=>''+(+v.toFixed(prop==='m'?2:1))
      txt(fmt(now),1133,y,white,2,'right')
      txt(changed?fmt(after):'-',1252,y,changed?(after<now||prop==='m'?orange:jade):edge,2,'right')
    })
    if(f.free){
      txt('EXTRA SLOTS / TAB FOR KEYS',916,388,ice,1)
      ;[...b.w,...b.a].forEach((id,j)=>{
        const x=916+173*Math.floor(j/12),y=402+j%12*13
        const key=pilot(b,0).gear[j].key
        if(hot(x,y-2,170,14,()=>slotSelect(id))||swapKey===id)rect(x,y-2,169,14,hilite)
        txt(binding(0,key).slice(0,4)+' '+shortName(id)+' L'+b.levels[id],x,y,gold,1)
      })
    }else{
    let y=397
    for(let type of ['w','a']){
      const p=b[type],w=type==='w'
      txt(w?'WEAPONS':'ABILITIES',917,y,accent);txt(p.length+'/'+(w?capacity(b.id):abilitySlots(b.id)),1251,y,accent,2,'right')
      y+=19
      p.forEach((id,i)=>{
        let lineY=y
        const hover=hot(912,lineY-3,348,17,()=>slotSelect(id))
        if(hover||swapKey===id)rect(912,y-2,348,17,hilite)
        txt(binding(dock,w?3+i:i===2?10:7+i).slice(0,5),919,y,gold)
        txt(shortName(id),1015,y);txt('L'+b.levels[id],1251,y,jade,2,'right');y+=17
      })
      y+=3
    }
    }
    button('SELL HULL +'+refund(b),915,566,340,28,()=>modal='sell',paper)
    inspect(b,pick,accent)
  }else {
    button('ADD HULL',969,300,230,55,()=>modal='hull',accent)
    txt(db[pick].name,391,99,accent,3);txt(db[pick].desc,391,162,white)
    txt('SELECT A SHIP OR BUY A HULL.',391,229,paper)
  }
  panel(4,617,1272,99,line,fill)
  for(let i=0;i<f.ships.length;i++){
    const ship=f.ships[i],pitch=Math.min(150,Math.floor(772/f.ships.length)),x=15+i*pitch,ww=pitch-5
    const hover=hot(x,627,ww,63,()=>{selectShip(i);if(!ship)modal='hull'})
    const full=ship&&mode!=='sandbox'&&f.cap-investment(ship)<100
    panel(x,627,ww,63,full?red:hover?white:i===shipIndex?accent:line,full?i===shipIndex?'#703222':'#401e1d':i===shipIndex?'#23364b':'#111a29')
    if(full)rect(x+2,627,ww-4,3,gold)
    txt(i+1,x+5,635,paper,ww<100?1:2)
    if(ship){
      hullArt(ship.id,redTeam,x+(ww<100?16:36),665,ww<100?27:41)
      txt(investment(ship),x+ww-4,637,white,2,'right')
      txt(!ship.w.length?'ARM!':full?'MAX':'CR',x+ww-5,663,full?gold:ship.w.length?dim:red,ww<100&&(!ship.w.length||full)?1:2,'right')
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
  let hint=swapKey?'CLICK ANOTHER '+(swapKey[0]==='w'?'WEAPON':'ABILITY')+' TO SWAP KEYS':err||(b&&reason(f,shipIndex,pick).startsWith('SHIP LIMIT')?'SELL LEVELS OR ADD A NEW HULL':'ARROWS BROWSE / ENTER BUY / MINUS SELL')
  if(b&&!err&&f.cap-investment(b)<100)hint='NO UPGRADE FITS. UNSPENT CREDITS STAY WITH THE FLEET.'
  txt(mode==='sandbox'?'SANDBOX':mode==='academy'?'TRAINING':'P'+(dock+1)+' / '+(f.cap-(b?investment(b):0))+' CAP LEFT',18,695,accent)
  if(mode==='academy')hint='BUY A HULL AND A WEAPON THEN PRESS CHECK'
  const capped=mode!=='sandbox'&&b&&f.cap-investment(b)<100
  if(capped){
    rect(258,691,685,22,'#67241b')
    label(f.cap+' CREDIT LIMIT PER SHIP!',600,692,gold,3)
  }else txt(clock<until?notice:hint,267,695,clock<until||err?gold:dim)
  if(hot(954,686,122,32,pause))rect(954,686,122,30,edge)
  txt('ESC MENU',963,695,ice)
  if(modal){
    targets=[];rect(0,0,1280,720,'#010208de')
    if(modal==='hull')hullPicker(f,accent)
    else if(modal==='levels')levelsView(b,pick,accent)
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
    label(capacity(i)+' WEAPONS / '+h.sectors+' SHIELD SECTORS',x+175,421,dim,2)
    button(mode==='sandbox'?'SELECT':'BUY  250 CR',x+30,458,291,46,f.cash<250?null:()=>{snapshot();purchase(f,shipIndex,i);selectShip(shipIndex);tab=0;pick='w14'},c,3)
  })
  txt(f.cash<250?'NEED 250 CR. REMOVE EQUIPMENT OR UNDO.':mode==='sandbox'?'SELECT A HULL TO BEGIN.':f.cap+' CREDIT LIMIT PER SHIP!',97,565,gold,3)
  button('PLANS',752,551,182,46,openPlans)
  button('BACK',962,551,219,46,()=>modal='')
}
