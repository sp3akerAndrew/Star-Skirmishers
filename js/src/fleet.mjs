import {db,hulls,lists,factions} from './catalog.mjs'
export const capacity=id=>[2,4,3][id],abilitySlots=id=>id===1?3:2
export const clone=x=>JSON.parse(JSON.stringify(x))
export const fleet=(cap=2000,n=6,free=false,fac=-1)=>({cash:0,cap,free,fac,ships:Array(n).fill(null)})
export const gift=b=>factions[b.fac]?.free
export const price=(b,k,l)=>gift(b)===k&&l===1?0:l*100
export function purchase(f,i,id){
  if(f.ships[i]||f.cash<250||!hulls[id]||i<0||i>=f.ships.length)return false
  const b=f.ships[i]={id,fac:f.fac,kills:0,name:'',levels:{},paid:{},old:false,w:[],a:[]}
  if(gift(b))b.levels[gift(b)]=1
  f.cash-=250;return true
}
export function commit(f){
  for(const b of f.ships)if(b){b.paid={...b.levels};b.old=true}
}
function totalCost(b,levels){
 let cost=0
 for(const [k,l] of Object.entries(levels))for(let j=1;j<=l;j++)cost+=price(b,k,j)
 return cost
}
export const investment=b=>250+totalCost(b,b.levels)
export const refund=b=>investment(b)-(b.old?125:0)-totalCost(b,b.paid)/2
export function sell(f,i){const b=f.ships[i];if(!b)return false;f.cash+=refund(b);f.ships[i]=null;return true}
export function valid(f){
 if(!f.ships.some(Boolean))return 'ADD A HULL FIRST'
 const i=f.ships.findIndex(b=>b&&!b.w.length)
 return i<0?'':'ARM SHIP '+(i+1)+' FIRST'
}
export function reason(f,i,id,up=true){
 const b=f.ships[i]
 if(!b)return 'SELECT A HULL'
 const l=b.levels[id]||0
 if(!up)return !l?'NOT INSTALLED':l===1&&gift(b)===id?'FREE FACTION SYSTEM':''
 if(l>=4)return 'MAXIMUM LEVEL'
 const cost=price(b,id,l+1),over=investment(b)+cost-f.cap
 if(over>0)return 'SHIP LIMIT / '+over+' CR OVER'
 if(!l&&!f.free&&id[0]==='w'&&b.w.length>=capacity(b.id))return 'WEAPON SLOTS FULL'
 if(!l&&!f.free&&id[0]==='a'&&b.a.length>=abilitySlots(b.id))return 'ABILITY SLOTS FULL'
 return f.cash<cost?'NEED '+(cost-f.cash)+' MORE CR':''
}
export function changeLevel(f,i,id,up=true){
 if(reason(f,i,id,up))return false
 const b=f.ships[i],slots=b[id[0]],l=b.levels[id]||0
 if(up){
   if(!l&&slots)slots.push(id)
   f.cash-=price(b,id,l+1);b.levels[id]=l+1
 }else{
   const old=b.paid[id]===l
   if(old)b.paid[id]--
   f.cash+=price(b,id,l)*(old?.5:1)
   if(l===1){delete b.levels[id];if(slots)slots.splice(slots.indexOf(id),1)}
   else b.levels[id]--
 }
 return true
}
export function extraMass(id,l){
 if(!l)return 0
 if(id==='s4')return 5*l
 if(['s5','s6','s7'].includes(id))return l+1
 if(['s1','s2','s3','w3','w14','w8','w12'].includes(id))return 0
 const first={a12:5,a13:8,a14:30,w17:50,w2:9,w10:9,w11:9,w15:9,a16:8,a8:8,a1:10,a7:10,a3:30,a11:12}
 return (first[id]||5)+l-1
}
export function stats(b){
 const H=hulls[b.id],L=b.levels,base=[80,120,100][b.id]
 const load=Object.entries(L).reduce((m,[id,l])=>m+extraMass(id,l),0)
 return {...H,load,base,v:H.v*(1+.1*(L.s1||0))*(1-.003*load)*(b.fac===3?.95:1),
  a:H.a*(1+.15*(L.s2||0))*Math.max(.1,1-.005*load),r:H.r*(1+.1*(L.s3||0))*(1-.002*load)*(b.fac===1?.95:1),m:H.m*(1+load/100),
  hp:([80,160,120][b.id]+20*(L.s4||0))*(b.fac===2?.95:1),bat:base+20*(L.s5||0),
  regen:[10,13,16,18,20][L.s6||0],shield:L.s7?2+L.s7:0,damage:b.fac===0?.95:1}
}
// Draws break bonus streaks, but never consume a decisive game.
export function income(history,i){
  const n=history.length
  return !n||history[n-1]!==i?1000:n===1||history[n-2]===-1?1100:history[n-2]===i?1050:1200
}

export function result(history,n=5){
  history=history.filter(i=>i>=0)
  const score=[0,0],goal=(n+1)/2
  let winner=-1,wonAt=0
  history.forEach((i,k)=>{if(++score[i]===goal&&winner<0){winner=i;wonAt=k+1}})
  return {score,winner,complete:history.length>=n,offer:wonAt>0&&wonAt===history.length&&wonAt<n}
}
// Hull and preferred purchases, with each plan subject to the normal bay checks.
export const strategies=[
 [0,'w1 w1 w1 w14 s1 s6 s7 w1 s1 s2 s5 s6 w1'],
 [2,'w2 w15 s7 s4 s2 w2 s6 w15 w15 w15 a11 s5 w7 s1'],
 [1,'w2 w9 a16 s7 s4 s6 w3 s5 a3 w2 w3 s7 s6 a11'],
 [0,'w7 a1 a1 s2 w7 w7 s1 a1 w14 s7 s5 s6 w7'],
 [2,'w14 s7 w1 w1 s1 w1 s6 w13 s5 s4 s3 a7'],
 [2,'w14 w2 s7 s2 s6 s1 s4 a7 w1 w1 w1 s5 s6 s7'],
 [1,'w11 w6 w11 w11 s6 s7 s4 a16 s5 w6 w6 a11'],
 [1,'w13 w3 a3 s7 s6 w13 w13 s5 s4 a16 s3 a3'],
 [0,'w12 w12 s1 w6 s6 s7 w12 s1 s2 a7 s5 s4'],
 [2,'w4 w4 w4 w6 s7 a8 s4 w4 s2 s6 w6 w6'],
 [1,'w10 w10 w10 a16 w6 s7 s6 s5 s3 w10 w10 a7'],
 [0,'w8 w8 a1 s1 s2 w8 s7 s4 w8 w8 w6 s6'],
 [2,'w17 s5 s6 w17 s2 w14 w17 s5 s7 s6 w17'],
 [2,'w2 a13 s6 w2 a13 s2 w2 w14 a13 s6 a13'],
 [0,'w7 w7 a12 s1 s2 w7 s6 a12 s4 a12 w14'],
 [1,'w2 w9 a14 s5 s6 w2 a14 s4 a14 s2 a14']
]
export function buildCPU(f,style,round,seen,skill=1){
 const counter=skill&&seen.has('outranged')
 const buy=(i,k)=>changeLevel(f,i,k)
 const fill=(i,seq)=>{for(const k of seq.split(' '))if(k)buy(i,k)}
 const newShip=(plan)=>{
   const i=f.ships.indexOf(null)
   if(i<0||f.cash<350||f.cap<350)return false
   const [id,seq]=plan
   if(!purchase(f,i,id))return false
   const [first,...rest]=seq.split(' ')
   if(!buy(i,first)){sell(f,i);return false}
   if(skill&&(seen.has('w11')||seen.has('w1')))buy(i,'a16')
   if(skill&&seen.has('a1'))buy(i,'w9')
   if(skill&&seen.has('a8'))buy(i,'a7')
   if(skill&&seen.has('w2'))buy(i,'a11')
   fill(i,rest.join(' '));return true
 }
 const count=()=>f.ships.filter(Boolean).length
 const counterPlan=[[0,'w1 w1 w1 s1 s2'],[2,'w11 w4 s6 s7 a3'],[0,'w4 w1 s1 s1 s7']][style%3]
 if(!count())newShip(style===4?[2,'w14 s7 s6']:strategies[style])
 if(counter&&f.cash>=350&&count()<f.ships.length)newShip(counterPlan)
 else if((round>1||style===4)&&count()<Math.max(2,round))newShip(strategies[(style+count()*5)%strategies.length])
 for(let pass=0;pass<4;pass++)for(let i=0;i<f.ships.length;i++){
   const b=f.ships[i];if(!b)continue
   if(counter)fill(i,'w1 w11 w4 s1')
   if(skill&&seen.has('w9'))fill(i,'a16 s7')
   for(const k of b.w.slice())buy(i,k)
   fill(i,'s7 s6 s4 s5 s1 s2 s3 a11 a7 a3 w14 w2 w3')
 }
 while(f.cash>=350&&count()<f.ships.length)if(!newShip(strategies[(style+5*count())%strategies.length]))break
 commit(f)
}
