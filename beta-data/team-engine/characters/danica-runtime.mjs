import {elementalApplication as application} from '../ice-electro-reactions.mjs';
import {actionTime} from '../rule-utils.mjs';
import {afterEvent,compareEventPosition,eventKey} from '../event-order.mjs';
import {teamTalentUnlocked} from '../character-levels.mjs';
import {scalarMath} from '../../team-dps-numeric-rules.mjs';
import {triggersHit} from '../damage-contract.mjs';
import {isStellarConduct as isConduct} from '../native-damage-fields.mjs';
const normalParts=[1,1,2,1];
const isPlainElectroCryo=e=>['Electro','Cryo'].includes(e.element)&&triggersHit(e)&&!e.reactionDamage;

export const category=i=>i<4||i>=14&&i<=17?'normal':i<6?'charged':i<9?'plunge':i>=18&&i<=22?'burst':'skill';

export function danicaRuntime({role,profile,profiles,math:m=scalarMath,reactions,activeRole,enqueue,hit,observeHit=e=>e.enabled??1,resources=[],recordResource=row=>resources.push(row),complete=(e,t)=>{e.completionTime=t;}}){
 const c=profile.character,history=[],odes=profiles.map(()=>0),normalCount=normalParts.length;
 const and=(a,b)=>m.choose(a,b,0),possible=a=>typeof a==='object'||!!a;
 let anchorUntil=-Infinity,shieldUntil=-Infinity,coordReady=-Infinity,heartReady=-Infinity,guardReady=-Infinity,c2Ready=-Infinity,orderUntil=-Infinity;
 let heart=0,form=0,cleaning=0,normalSkip=0,cleans=0,burstUntil=-Infinity,burstForm=0,ownEnergyReady=-Infinity,teamEnergyReady=-Infinity;
 const remember=e=>history.push({at:afterEvent(e),anchorUntil,shieldUntil,heart,form,cleaning,burstUntil,burstForm,odes:[...odes]});
 function track(e,key,before,after,gate,reason){
  if(possible(gate))recordResource({kind:'resource',role,time:e.time,rootOrder:e.rootOrder,eventId:eventKey(e)+'/danica/'+key+'/'+reason,resource:'danica.'+key,enabled:gate,before,after,reason});
 }
 function energy(e,recipients,amount,gate,reason){
  if(!possible(gate))return;
  for(const recipient of recipients)recordResource({kind:'resource',role:recipient,time:e.time,rootOrder:e.rootOrder,order:e.order,step:(e.step??0)+1,
   eventId:eventKey(e)+'/danica/energy/'+recipient,resource:'energy',reason,amount,enabled:gate});
 }
 function specialEnergy(e,gate){
  if(c.constellation<1)return;
  const use=and(gate,m.ge(e.time,ownEnergyReady));
  ownEnergyReady=m.choose(use,actionTime(e.time+14),ownEnergyReady);energy(e,[role],20,use,'danica.special');
 }
 function heartChange(e,value,gate,reason){
  const before=heart;heart=m.choose(gate,value,before);track(e,'heart',before,heart,gate,reason);
 }
 function refillOdes(gate){
  if(c.constellation>=2)for(let i=0;i<odes.length;i++)odes[i]=m.choose(gate,10,odes[i]);
 }
 function place(e,gate){
  anchorUntil=m.choose(gate,actionTime(e.time+25),anchorUntil);
  refillOdes(gate);
  burstUntil=m.choose(gate,-Infinity,burstUntil);
 }
 function emit(e,index,gate,delay,key,extra={}){
  if(!possible(gate))return;
  const source={...e,id:e.id??eventKey(e),role};
  hit(source,{index,category:category(index),element:index<9?'Physical':'Electro',enabled:gate,
   ...(index===10||index===11||index===19||index===22||index===23?{damageModel:'direct.stellarConduct'}:{}),...extra},delay,key);
 }
 function schedule(e,delay,mechanic,extra={}){
  const id=eventKey(e)+'/danica/'+mechanic+'/'+delay;
  enqueue({role,id,eventId:id,kind:'timer',mechanic,time:actionTime(e.time+delay),rootOrder:e.rootOrder+20,enabled:e.enabled??1,...extra});
 }
 function guard(e,gate,opening){
  if(!possible(gate))return;
  const use=and(gate,m.ge(e.time,guardReady));
  guardReady=m.choose(use,actionTime(e.time+.5+16),guardReady);
  c2Ready=m.choose(and(use,opening),actionTime(e.time+.5+25),c2Ready);
  heartChange(e,0,use,'guard');
  schedule(e,.5,'danica.guard',{enabled:use,opening});
 }
 function clean(e,gate,special){
  if(!possible(gate))return;
  specialEnergy(e,gate);heartChange(e,0,gate,'clean');
  burstUntil=m.choose(and(gate,m.choose(m.eq(form,2),0,1)),-Infinity,burstUntil);
  form=m.choose(gate,2,form);
  cleans=m.choose(gate,m.add(cleans,1),cleans);
  normalSkip=m.choose(gate,m.min(3,m.add(normalSkip,1)),normalSkip);
  if(teamTalentUnlocked(c,4))cleaning=m.choose(gate,m.min(3,m.add(cleaning,1)),cleaning);
  if(special){refillOdes(gate);orderUntil=-Infinity;}
  shieldUntil=m.choose(gate,c.constellation>=4?anchorUntil:-Infinity,shieldUntil);
  emit(e,special?23:11,gate,0,'clean',{danicaForm:2,label:special?'清扫御令·荡除之志':'荡除之志'});
  schedule(e,.001,'danica.finish',{enabled:and(gate,m.ge(cleans,5))});
 }
 return {
  stateAt:e=>history.findLast(s=>compareEventPosition(s.at,e)<=0),
  onEvent(e){
   if(e.kind==='switch'){
    if(e.from===role&&e.role!==role){
     orderUntil=-Infinity;
     shieldUntil=m.choose(m.eq(form,2),-Infinity,shieldUntil);
    }else if(e.role===role&&e.from!==role){
     const gate=e.enabled??1,anchor=m.lt(e.time,anchorUntil);
     const ready=and(anchor,and(m.ge(heart,100),m.choose(m.eq(form,2),0,1)));
     const opening=c.constellation>=2?and(m.choose(anchor,0,1),m.ge(e.time,c2Ready)):0;
     guard(e,and(gate,m.max(ready,opening)),opening);
    }
    remember(e);return;
   }
   if(e.role!==role)return;
   const gate=e.enabled??1;
   if(e.mechanic==='danica.guard'){
    specialEnergy(e,gate);place(e,gate);form=m.choose(gate,1,form);shieldUntil=m.choose(gate,anchorUntil,shieldUntil);
    orderUntil=m.choose(and(gate,e.opening),actionTime(e.time+6),orderUntil);
    emit(e,10,gate,0,'entry',{danicaForm:1,label:'护持之志'});
   }else if(e.mechanic==='danica.finish'){
    anchorUntil=m.choose(gate,-Infinity,anchorUntil);shieldUntil=m.choose(gate,-Infinity,shieldUntil);
    burstUntil=m.choose(gate,-Infinity,burstUntil);
    form=m.choose(gate,0,form);normalSkip=m.choose(gate,0,normalSkip);cleans=m.choose(gate,0,cleans);cleaning=m.choose(gate,0,cleaning);
   }else if(e.mechanic==='danica.burstHit'){
    const stage=e.burstStage,i=stage===0?18:stage===4?21:20;
    emit(e,i,gate,0,'electro',{label:'净世卫仪·雷伤',application:stage===0||stage===3?application():null});
    if(stage===0||stage===4)emit(e,stage===0?19:22,and(gate,e.radiance),0,'stellar',{label:'净世卫仪·星超导',danicaRadiance:true});
   }else if(e.kind==='cast'&&e.action==='skill'){
    const create=and(gate,m.ge(e.time,anchorUntil));
    form=m.choose(create,0,form);normalSkip=m.choose(create,0,normalSkip);cleaning=m.choose(create,0,cleaning);cleans=m.choose(create,0,cleans);
    heartChange(e,0,create,'anchor');place(e,create);
    emit(e,9,gate,0,'skill',{label:'涤尘准锚',application:application()});
   }else if(e.kind==='cast'&&e.action==='burst'){
    const radiant=and(gate,reactions.view().radiance);
    const formBurst=and(radiant,and(m.lt(e.time,anchorUntil),m.gt(form,0)));
    burstUntil=m.choose(formBurst,actionTime(e.time+20),burstUntil);
    burstForm=m.choose(formBurst,form,burstForm);
    heartChange(e,100,and(radiant,m.eq(form,2)),'burst');
    for(let i=0;i<5;i++)schedule(e,2+i/10,'danica.burstHit',{burstStage:i,radiance:radiant,completionRoot:e.id});
    complete(e,actionTime(e.time+2.4));
   }else if(e.kind==='action'){
    const anchor=m.lt(e.time,anchorUntil);
    if(e.action==='clean')clean(e,and(gate,and(anchor,and(m.ge(heart,100),m.choose(m.eq(form,1),0,1)))),false);
    else if(e.action==='clean.order'&&c.constellation>=2)clean(e,and(gate,m.lt(e.time,orderUntil)),true);
    else if(e.action.startsWith('normal.')){
     const i=Number(e.action.at(-1))-1,base=and(gate,m.choose(anchor,0,1));
     for(let part=0;part<normalParts[i];part++)emit(e,i,base,0,'normal/'+part,{part});
     for(let j=0;j<normalCount;j++){
      const stage=and(gate,and(anchor,m.eq(m.min(3,m.add(i,normalSkip)),j)));
      for(let part=0;part<normalParts[j];part++)emit(e,14+j,stage,0,'anchor/'+j+'/'+part,{
       part,danicaForm:2,danicaAnchoredNormal:true,application:application(1,'danica.normal',3,2.5),label:'准雷定锚·普通攻击'});
     }
    }else{
     const index={charged:4,'charged.end':5,'plunge.collision':6,'plunge.low':7,plunge:8}[e.action];
     if(index!==undefined)emit(e,index,and(gate,m.choose(anchor,0,1)),0,e.action);
    }
   }
   remember(e);
  },
  onHit(e){
   const here=activeRole(e.time,e.rootOrder),anchor=m.lt(e.time,anchorUntil),gate=and(e.enabled??1,observeHit(e));
   if(e.role!==role&&e.role===here&&isPlainElectroCryo(e)){
    const live=and(gate,anchor),coord=and(live,m.ge(e.time,coordReady));
    coordReady=m.choose(coord,actionTime(e.time+1.5),coordReady);
    emit(e,12,coord,0,'danica/anchor',{danicaForm:1,label:'准雷定锚·协同攻击',application:application(1,'danica.anchor',3,2.5),persistent:true,completionRoot:e.completionRoot});
    const gain=and(live,and(m.choose(m.eq(form,2),0,1),m.ge(e.time,heartReady)));
    heartReady=m.choose(gain,actionTime(e.time+.1),heartReady);
    heartChange(e,m.min(100,m.add(heart,50)),gain,'teammate');
   }
   if(e.role===role&&e.danicaAnchoredNormal&&e.part===0)heartChange(e,m.min(100,m.add(heart,m.mul(25,m.add(1,cleaning)))),and(gate,m.choose(m.eq(form,1),0,1)),'normal');
   remember(e);
  },
  afterEvent(e){
   if(e.kind!=='hit'||!isConduct(e))return;
   const gate=triggersHit(e)?and(e.enabled??1,observeHit(e)):e.enabled??1;
   if(c.constellation>=4&&e.role!==role&&activeRole(e.time,e.rootOrder)===e.role){
    const use=and(gate,and(m.lt(e.time,shieldUntil),m.ge(e.time,teamEnergyReady)));
    teamEnergyReady=m.choose(use,actionTime(e.time+3.5),teamEnergyReady);
    energy(e,profiles.flatMap((_,r)=>r===e.role?[]:[r]),3,use,'danica.shield');
   }
   if(c.constellation<2)return;
   const used=e.role===role?m.choose(m.eq(form,2),2,1):1;
   odes[e.role]=m.choose(gate,m.max(0,m.sub(odes[e.role],used)),odes[e.role]);remember(e);
  },
 };
}
