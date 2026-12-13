import {elementalApplication as application} from '../ice-electro-reactions.mjs';
import {actionTime} from '../rule-utils.mjs';
import {afterEvent,compareEventPosition,eventKey} from '../event-order.mjs';
import {isStellarConduct as conduct,isStellarSwirl as swirl} from '../native-damage-fields.mjs';
import {triggersReaction} from '../reaction-events.mjs';
import {scalarMath} from '../../team-dps-numeric-rules.mjs';
export const javelin=[42/60,42/60+.47,42/60+.54,42/60+.623,42/60+.698];

export function cryoTravelerRuntime({role,profile,profiles,math:m=scalarMath,reactions,activeRole,enqueue,hit,observeHit=e=>e.enabled??1,resources=[],recordResource=row=>resources.push(row),complete=(a,t)=>{a.completionTime=t;}}){
 const c=profile.character,history=[],until=profiles.map(()=>-Infinity),upgraded=profiles.map(()=>0);
 const life=c.constellation>=4?15:12,and=(a,b)=>m.choose(a,b,0),possible=a=>typeof a==='object'||!!a;
 let frost=0,freeze=0,freezeReady=-Infinity,chargeReady=-Infinity,starId,starUntil=-Infinity,coordReady=-Infinity,c6Until=-Infinity,c6Stacks=0;
 const remember=e=>history.push({at:afterEvent(e),until:[...until],upgraded:[...upgraded],c6Until,c6Stacks,starUntil});
 function frostglow(e,value,gate,reason){
  const before=frost;
  frost=m.choose(gate,value,before);
  if(possible(gate))recordResource({kind:'resource',role,time:e.time,rootOrder:e.rootOrder,eventId:eventKey(e)+'/frostglow/'+reason,resource:'cryoTraveler.frostglow',before,after:frost,reason,enabled:gate});
 }
 function emit(e,index,category,el,enabled,delay,key,extra={}){
  if(!possible(enabled))return;
  const source={...e,id:e.id??eventKey(e),role};
  hit(source,{index,category,element:el,enabled,...extra},delay,key);
 }
 function crystal(e,gate,delay,key){
  emit(e,11,'skill','Cryo',gate,delay,key,{label:'栗烈寒星·冰晶',application:application(),travelerCrystal:true,persistent:true});
 }
 function radiance(){const s=reactions.view();return [[0,and(m.choose(s.radiance,0,1),m.choose(s.swirlRadiance,0,1))],[1,s.radiance],[2,and(m.choose(s.radiance,0,1),s.swirlRadiance)]];}
 function stellar(e){
  const gate=e.enabled??1;
  const gain=and(gate,m.ge(e.time,freezeReady));
  freeze=m.choose(gain,m.min(3,m.add(freeze,1)),freeze);
  freezeReady=m.choose(gain,actionTime(e.time+2),freezeReady);
  if(c.constellation>=2&&e.role>=0)upgraded[e.role]=m.choose(and(gate,m.lt(e.time,until[e.role])),1,upgraded[e.role]);
  remember(e);
 }
 return {
  stateAt:e=>history.findLast(s=>compareEventPosition(s.at,e)<=0),
  prepareHit(e){
   if(e.role!==role||!['normal','plunge'].includes(e.category)||e.index>9)return;
   const ice=and(reactions.view().radiance,m.lt(e.time,starUntil));
   const infused={element:'Cryo',nativeElement:'Cryo',travelerRadiance:1,travelerInfusion:true,
    application:e.index!==7?application(1,'cryoTraveler.normal',3,2.5):null};
   if(typeof ice==='object')return [{...e,variant:'physical',enabled:and(e.enabled??1,m.choose(ice,0,1))},
    {...e,...infused,variant:'cryo',enabled:and(e.enabled??1,ice)}];
   if(ice)Object.assign(e,infused);
  },
  onEvent(e){
   if(triggersReaction(e)&&['StellarConduct','StellarSwirl'].includes(e.reaction)){stellar(e);return;}
   if(e.role!==role)return;
   const gate=e.enabled??1;
   if(e.kind==='cast'&&e.action==='skill'){
    starId=e.id;starUntil=actionTime(e.time+life);
    emit(e,10,'skill','Cryo',gate,19/60,'mist',{label:'冰雾剑',application:application()});
    for(let i=0;i<life/3;i++)for(const [j,frame] of [197,209].entries()){
     enqueue({kind:'timer',mechanic:'cryoTraveler.crystal',role,time:actionTime(e.time+frame/60+i*3),rootOrder:e.rootOrder+20,
      id:e.id+'/crystal/'+i+'/'+j,eventId:e.id+'/crystal/'+i+'/'+j,castId:starId,enabled:gate});
    }
   }else if(e.mechanic==='cryoTraveler.crystal'&&e.castId===starId){
    crystal(e,and(gate,m.choose(reactions.view().radiance,0,1)),0,'impact');
   }else if(e.kind==='cast'&&e.action==='burst'){
    enqueue({kind:'timer',mechanic:'cryoTraveler.javelin',cast:e,role,time:actionTime(e.time+.6),rootOrder:e.rootOrder+10,id:e.id+'/release',eventId:e.id+'/release',completionRoot:e.id,enabled:gate});
   }else if(e.mechanic==='cryoTraveler.javelin'){
    const count=frost,full=m.eq(count,8);
    complete(e.cast,m.choose(full,actionTime(e.cast.time+javelin[4]),actionTime(e.cast.time+javelin[2])));
    frostglow(e,0,gate,'burst');
    if(c.constellation>=6){c6Until=actionTime(e.time+15);c6Stacks=count;}
    for(const [mode,live] of radiance())for(const [part,delay] of javelin.entries()){
     emit(e,12+mode,'burst','Cryo',and(and(gate,live),part<3?1:full),delay-.6,'javelin/'+mode+'/'+part,{
      travelerGlow:count,travelerRadiance:mode,part,damageModel:mode===1?'direct.stellarConduct':mode===2?'direct.stellarSwirl':undefined,
      application:mode===0?application(1,'cryoTraveler.burst',3,2.5):null,label:'聚冰成锋',
     });
    }
   }else if(e.kind==='action'&&e.action==='charged'){
    const special=and(gate,and(m.eq(freeze,3),m.ge(e.time,chargeReady)));
    chargeReady=m.choose(special,actionTime(e.time+15),chargeReady);
    freeze=m.choose(special,0,freeze);
    for(const [part,frame] of [10,21].entries()){
     const id=e.id+'/charged/'+part;
     enqueue({kind:'timer',mechanic:'cryoTraveler.charged',role,id,eventId:id,part,special,
      time:actionTime(e.time+frame/60),rootOrder:e.rootOrder+10,completionRoot:e.id,enabled:gate});
    }
   }else if(e.mechanic==='cryoTraveler.charged'){
    const {part,special}=e,ordinary=and(gate,m.choose(special,0,1));
    const ice=and(reactions.view().radiance,m.lt(e.time,starUntil));
    emit(e,5+part,'charged','Physical',and(ordinary,m.choose(ice,0,1)),0,'physical',{part});
    emit(e,5+part,'charged','Cryo',and(ordinary,ice),0,'ice',{part,nativeElement:'Cryo',travelerRadiance:1,travelerInfusion:true,application:application(1,'cryoTraveler.charged',3,2.5)});
    for(const [mode,live] of radiance())emit(e,15+part,'charged','Cryo',and(special,live),0,'special/'+mode,{
     part,travelerRadiance:mode,damageModel:mode===1?'direct.stellarConduct':mode===2?'direct.stellarSwirl':undefined,
     application:mode===0?application(1,'cryoTraveler.charged',3,2.5):null,label:'重击·冰凝',travelerFreezingIce:true,
    });
   }
   remember(e);
  },
  onHit(e){
   const gate=and(e.enabled??1,observeHit(e));
   if(e.role===role&&e.travelerFreezingIce&&e.part===0)frostglow(e,m.min(8,m.add(frost,2)),gate,'freezingIce');
   if(e.role===role&&e.travelerCrystal){
    frostglow(e,m.min(8,m.add(frost,1)),gate,'crystal');
    if(c.constellation>=2){
     const front=activeRole(e.time,e.rootOrder);
     if(front>=0){
      upgraded[front]=m.choose(and(gate,m.ge(e.time,until[front])),0,upgraded[front]);
      until[front]=m.choose(gate,actionTime(e.time+5),until[front]);
     }
    }
    remember(e);
   }
   if(e.role===role&&['normal','charged','plunge'].includes(e.category)){
    const allow=and(gate,and(m.lt(e.time,starUntil),and(m.ge(e.time,coordReady),reactions.view().radiance)));
    coordReady=m.choose(allow,actionTime(e.time+.2),coordReady);
    crystal(e,allow,0,'coordination');
   }
  },
  afterEvent(e){if(e.kind==='hit'&&!e.reactionDamage&&(conduct(e)||swirl(e)))stellar({...e,enabled:and(e.enabled??1,observeHit(e))});},
 };
}
