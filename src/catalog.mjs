// Stable item and hull IDs preserve blueprints. Display ordering is independent.
export const db={},tabs=['WEAPONS','ABILITIES','SYSTEMS'],lists=[[],[],[]]
export const hullOrder=[0,2,1], factions=[
 {name:'ASTRIFER',color:'#a6dcff',free:'s7',cost:'-5% WEAPON DAMAGE'},
 {name:'ORTUS',color:'#ff9461',free:'s4',cost:'-5% TURN RATE'},
 {name:'YAHIIRI',color:'#b5ed62',free:'s2',cost:'-5% HULL HP'},
 {name:'SHURZIX',color:'#cb6cff',free:'s5',cost:'-5% MAX SPEED'}
]
function item(id,name,desc,steps){
  const tab='was'.indexOf(id[0]),levels=steps.split('|')
  db[id]={id,name,desc,levels,max:4,tab}
  lists[tab].push(id)
}
item('w14','TWIN GUNS','Twin streams of rapid fire.','Two rounds / 2.75 each|Speed rises to 700|5 energy per pair|0.078 s between pairs')
item('w6','ROTATING AUTOCANNON','Hold to track and fire live rounds.','Tracking / 330 range|Turn speed 3.7 rad/s|465 range|0.19 s between shots')
item('w3','TARGETING LASER','Tracks beyond range. Uses energy.','Automatic lock|210 range|252 range|33 damage per second')
item('w13','BEAM LASER','Hold a narrow beam on target.','Forward beam|378 range|54 damage per second|Up to +60% on sustained contact')
item('w2','FUSION BLASTER','Pierces light fire. Lead the target.','33 damage / 660 range|Range rises to 820|Velocity rises to 800|42 damage / 20% wider')
item('w10','CHARGE CANNON','Hold to charge. Release to fire.','7 s / 60 full / size 24|6 s / 650 range / 495 speed / size 30|5 s / 95 full damage|115 full / tougher / size 36')
item('w17','HEAVY HOWITZER','Long-range shell. Kicks you back.','32 damage / 5 second reload|1150 range|42 damage / 1150 speed / 44 energy|52 damage / 1400 range / 1350 speed')
item('w1','MISSILE LAUNCHER','Launch a forward missile.','Direct fire|600 range|Light guidance / 800 range|Fast seeker / 1040 range')
item('w12','REAR TORPEDO','Fires aft at a pursuing ship.','Light guidance|430 range|510 range / tighter tracking|14 damage / 0.32 s reload')
item('w11','HOMING PLASMA','Half damage in final 5 seconds.','Slow seeker|Better steering|8 s lifetime / more speed|38 damage / tougher seeker')
item('w4','FRAG CANNON','Tap to fire. Tap again to burst.','Eight radial shards|220 shard range|12 faster shards / 280 range|Four shards split again')
item('w9','PROXIMITY MINES','At cap, new mines pop the oldest.','Seven mines|Wider blast / 32 damage|Ten mines|Pursuit / 250 unit leash')
item('w7','SCATTER BATTERY','Fires a cone of heavy pellets.','Six pellets|420 range|Nine pellets|Twelve pellets / faster reload')
item('w8','FLAMETHROWER','Hold to burn a short arc ahead.','Continuous flame|154 range|Wider cone / 73 damage per sec|Burn for two extra seconds')
item('w15','BATTERING RAM','Drive into the target for damage.','2 damage at rest / recoil|108 reach|3 at rest / 75% guard for 0.5 s|Pierce sectors / harder impacts')
item('a16','POINT DEFENSE','Zap shells, rocks and ships.','Manual pulse|162 radius|12 energy|Double zap vs heavy shots')
item('a11','ENERGY SHIELD','Hold to block. Half planet damage.','Block weapons while powered|Cheaper start and lower drain|Reduced sustained drain|Reflect light rounds')
item('a7','REPULSOR DISCHARGE','Breaks rocks and fading plasma.','8 damage / stops Disruptor|255 radius|12 damage per wave|Second wave after 0.32 s')
item('a3','TRACTOR BEAM','Hold to pull. Mass resists you.','1500 reach|315 pull|1750 reach|410 pull / reduced drain')
item('a8','CONTROL DISRUPTOR','Pierces shields. Repulsor stops it.','6 s spin / abilities disabled|Faster projectile|850 range|12 energy / faster shot')
item('a1','CLOAKING','Toggle. Needs power. Firing reveals.','Faint flicker / 5 s limit|Faint flicker / 9 s limit|No time limit / still flickers|No flicker / no time limit')
item('a12','SELF-DESTRUCT','Three taps sacrifice this ship.','75 damage / 175 radius|200 radius|225 radius|255 radius')
item('a13','OMNI THRUSTERS','Hold to strafe. Drift is preserved.','Move in four directions / 5 per s|Drain falls to 3 per second|35% more thrust|Twice the original thrust')
item('a14','BATTERY SUPERCHARGE','Drain to zero for faster recharge.','7 s lock / +25% regen for 60 s|6 s lock / +25% regen for 60 s|6 s lock / +35% regen for 75 s|5 s lock / +40% regen for 90 s')
item('s1','MAXIMUM SPEED','Raise your powered speed limit.','Speed +10%|Speed +20%|Speed +30%|Speed +40%')
item('s2','ACCELERATION','Reach cruising speed sooner.','Acceleration +15%|Acceleration +30%|Acceleration +45%|Acceleration +60%')
item('s3','TURNING','Raise your sustained turn rate.','Turning +10%|Turning +20%|Turning +30%|Turning +40%')
item('s4','HULL ARMOR','Adds 5% mass per level.','+20 HP|+40 HP|+60 HP|+80 HP')
item('s5','BATTERY','More energy for longer bursts.','+20 energy|+40 energy|+60 energy|+80 energy')
item('s6','GENERATOR','Restore energy faster.','13 per second|16 per second|18 per second|20 per second')
item('s7','SECTOR SHIELDS','Halve weapon hits. Block rocks.','3 hits per sector|4 hits per sector|5 hits per sector|6 hits per sector')

export function spec(id,l,base=100){
 let e=0,d=0,r=0,v=0,c=0,h=1,g=0,n=1,z=3,life=0,duration=0,force=0,drain=0
 const at=(...a)=>a[l-1]
 switch(id){
 case 'w1': e=25;d=18;r=at(400,600,800,1040);v=l===4?430:335;c=.45;h=2;g=at(0,0,.85,2.6);z=5;break
 case 'w2': e=32;d=l===4?42:33;r=l>=2?820:660;v=l>=3?800:615;c=.53;h=3;z=l===4?7.2:6;break
 case 'w3': drain=30;d=l===4?33:22;r=at(180,210,252,252);break
 case 'w4': e=20;d=12;r=555;v=340;c=.52;h=2;z=5;n=l>=3?12:8;break
 case 'w6': e=8;d=7;r=l>=3?465:330;v=500;c=l===4?.19:.26;force=l>=2?3.7:2.35;break
 case 'w7': e=17;d=4.5;r=l>=2?420:286;v=535;c=l===4?.4:.5;n=at(6,6,9,12);z=2.4;break
 case 'w8': drain=40;d=l>=3?73:54;r=l>=2?154:110;break
 case 'w9': e=20;d=l>=2?32:24;r=l>=2?88:55;c=.75;z=7;h=l>=3?3:2;n=l>=3?10:7;break
 case 'w10': e=30;d=at(60,60,95,115);r=l>=2?650:520;v=l>=2?495:385;c=.42;h=l===4?5:4;duration=at(7,6,5,5);z=at(12,15,15,18);break
 case 'w17': e=l>=3?44:48;d=at(32,32,42,52);r=at(900,1150,1150,1400);v=at(950,950,1150,1350);c=5;z=5;h=8;break
 case 'w11': e=36;d=l===4?38:27;life=l>=3?8:6;v=l>=3?190:150;r=life*v;c=1;h=l===4?6:5;g=at(1.4,1.7,1.7,2.3);z=9;break
 case 'w12': e=12;d=l===4?14:9;r=at(350,430,510,510);v=370;c=l===4?.32:.42;h=2;g=l>=3?1.95:1;z=4;break
 case 'w13': drain=40;d=l>=3?54:38;r=l>=2?378:280;break
 case 'w14': e=l>=3?5:6;d=2.75;v=l>=2?700:570;r=540;c=l===4?.078:.108;z=2;n=2;break
 case 'w15': e=20;d=l>=3?34:24;r=l>=2?108:72;c=1.32;break
 case 'a12': d=75;r=at(175,200,225,255);break
 case 'a13': drain=l===1?5:3;force=at(1,1,1.35,2);break
 case 'a14': return {id,l,e:0,drain:0,r:0,c:0,lock:at(7,6,6,5),duration:at(60,60,75,90),bonus:at(25,25,35,40)}
 case 'a16': e=l>=3?12:14;d=4;r=l>=2?162:120;c=.17;break
 case 'a1': e=12;drain=6;c=.45;duration=at(5,9,Infinity,Infinity);break
 case 'a3': r=l>=3?1750:1500;force=at(210,315,315,410);drain=l===4?16:20;break
 case 'a7': e=33;d=l>=3?12:8;v=200;c=1.8;r=l>=2?255:175;n=l===4?2:1;break
 case 'a8': e=l===4?12:15;r=l>=3?850:650;v=at(370,510,510,600);duration=6;c=2.2;z=5;break
 case 'a11': base=80+(base-80)*.5;e=base*(l===1?.2:.1);drain=base*at(.4,.36,.9/3.5,.9/3.5);c=.75;break
 }
 const inherit=({w17:.08,w1:.1,w2:.4,w6:.75,w7:.75,w9:0,w11:0,w12:0,w14:.75})[id]??.45
 return {inherit,id,l,e,d,r,v,c,h,g,n,z,life,duration,force,drain}
}
export const hulls=[
{name:'INTERCEPTOR',v:90,a:100,r:40,m:1,w:22,h:58,sectors:2,poly:[[0,-29],[9,-10],[9,15],[11,25],[5,29],[-5,29],[-11,25],[-9,15],[-9,-10]]},
{name:'STATION',v:25,a:30,r:100,m:2.2,w:50,h:50,sectors:4,poly:Array.from({length:16},(_,i)=>[25*Math.cos(i*Math.PI/8),25*Math.sin(i*Math.PI/8)])},
{name:'SHUTTLE',v:70,a:75,r:70,m:1.5,w:64,h:38,sectors:3,poly:[[0,-19],[7,-10],[32,10],[32,14],[8,18],[-8,18],[-32,14],[-32,10],[-7,-10]]}]
