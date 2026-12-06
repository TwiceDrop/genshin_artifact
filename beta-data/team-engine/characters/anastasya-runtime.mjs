import {elementalApplication as application} from '../ice-electro-reactions.mjs';
import {actionTime} from '../rule-utils.mjs';
import {afterEvent,compareEventPosition,eventKey} from '../event-order.mjs';
import {triggersReaction} from '../reaction-events.mjs';
import {scalarMath} from '../../team-dps-numeric-rules.mjs';
import {isStellarConduct as conduct,isStellarSwirl as swirl} from '../native-damage-fields.mjs';
const judgmentOffsets=[.4,.6,1.9], lanceHits=[1,2,1,3,3], bowHits=[1,1,2,3,1];

export const numbers=['一','二','三','四','五'], offsets=[.4,.4,.4,.6,.6];
export const category=i=>i<5||i>=14&&i<=23?'normal':i<7?'charged':i<10?'plunge':[24,25,27].includes(i)?'burst':'skill';

export function anastasyaRuntime({role,profile,profiles,math:m=scalarMath,reactions,enqueue,hit,activeRole,observeHit=e=>e.enabled??1,complete=(e,t)=>{e.completionTime=t;}}){
 const c=profile.character,history=[],and=(a,b)=>m.choose(a,b,0),possible=a=>typeof a==='object'||!!a;
 let protection=0,gloryUntil=-Infinity,pausedGlory=0,crownUntil=-Infinity,crownId,mercyUntil=-Infinity;
 let sealStart=Infinity,sealEnd=-Infinity,sealed=0,judgments=3,gloryCast=false,mercyReturn=0;
 let honorUntil=-Infinity,holdUntil=-Infinity,tapUntil=-Infinity,c6Until=-Infinity,c6Ready=-Infinity,encore=false;
 const isGlory=e=>protection===2&&(gloryCast||e.time<gloryUntil);
 const current=e=>isGlory(e)?2:protection===1?1:0;
 const state=()=>({protection,gloryUntil,gloryCast,mercyUntil,sealStart,sealEnd,sealed,honorUntil,holdUntil,tapUntil,c6Until});
 const remember=e=>history.push({at:afterEvent(e),...state()});
 function emit(e,index,enabled,delay,key,extra={}){
  if(possible(enabled))hit(e,{index,category:category(index),element:index<6||index>=7&&index<10?'Physical':'Cryo',
   enabled,anastasyaProtection:current(e),...extra},delay,key);
 }
 function star(e,index,gate,delay,key,extra={}){
  const {radiance,swirlRadiance}=reactions.view();
  const wind=and(m.choose(radiance,0,1),swirlRadiance);
  const ordinary=Boolean(extra.ordinaryApplication);
  const variants=ordinary?[[0,and(m.choose(radiance,0,1),m.choose(wind,0,1))],[1,radiance],[2,wind]]:[[1,m.choose(wind,0,1)],[2,wind]];
  for(const [mode,enabled] of variants)emit(e,index,and(gate,enabled),delay,key+'/'+mode,{
   ...extra,variant:mode,anastasyaRadiance:mode,damageModel:mode===1?'direct.stellarConduct':mode===2?'direct.stellarSwirl':undefined,
   application:mode===0?extra.ordinaryApplication:null,
  });
 }
 function timer(e,delay,mechanic,extra={}){
  const id=eventKey(e)+'/'+mechanic+'/'+delay;
  enqueue({kind:'timer',role,time:actionTime(e.time+delay),rootOrder:e.rootOrder+20,id,eventId:id,mechanic,enabled:e.enabled??1,...extra});
 }
 function crown(e){
  if(e.castId!==crownId||e.time>=crownUntil)return;
  emit(e,12,e.enabled??1,0,'ice',{anastasyaProtection:1,persistent:true,label:'苍星圣冕·首击',application:application(1,'anastasya.crown',3,2.5)});
  star(e,13,e.enabled??1,0,'last',{anastasyaProtection:1,persistent:true,label:'苍星圣冕·末击',ordinaryApplication:application(1,'anastasya.crown',3,2.5)});
  if(e.time<mercyUntil)star(e,25,e.enabled??1,0,'mercy',{anastasyaProtection:1,persistent:true,label:'苍星圣冕·追加伤害'});
  timer(e,2,'anastasya.crown',{castId:crownId});
 }
 function reactionShortens(e){
  if(sealed!==1||e.time<sealStart)return;
  // 参考手册的慈爱近身轴，以首次星烁触发把封存缩到最多 11 秒。
  sealEnd=m.choose(e.enabled??1,m.min(sealEnd,Math.max(sealStart+11,e.time)),sealEnd);remember(e);
 }
 function release(e){
  if(!gloryCast||judgments>=3||e.time<sealEnd)return false;
  const part=judgments++,delay=judgmentOffsets[part];
  timer(e,delay,'anastasya.judgment',{judgment:part,completionRoot:e.id,c6Judgment:encore&&e.time<c6Until});encore=false;
  if(part===2){gloryCast=false;gloryUntil=actionTime(e.time+delay+pausedGlory);}
  complete(e,actionTime(e.time+delay));return true;
 }
 return {
  stateAt:e=>history.findLast(row=>compareEventPosition(row.at,e)<=0),
  onEvent(e){
   if(triggersReaction(e)&&['StellarConduct','StellarSwirl'].includes(e.reaction))reactionShortens(e);
   if(e.kind==='switch'){
    if(e.from===role&&e.role!==role){
     if(e.time<mercyUntil){sealStart=e.time;sealEnd=actionTime(e.time+20);sealed=1;mercyReturn=1;}
     if(current(e)===1&&encore&&e.time<c6Until){star({...e,role,id:eventKey(e)},32,e.enabled??1,0,'c6-return',{anastasyaProtection:1,persistent:true,label:'六命·凯旋'});encore=false;}
    }else if(e.role===role&&e.from!==role){
     const returning=and(mercyReturn,and(e.enabled??1,m.ge(e.time,sealEnd)));
     star({...e,role,id:eventKey(e)},26,returning,0,'return',{anastasyaProtection:1,label:'苍星圣敕·凯旋'});
     mercyReturn=m.choose(returning,0,mercyReturn);
    }
    remember(e);return;
   }
   if(e.role!==role)return;
   const gate=e.enabled??1;
   if(e.mechanic==='anastasya.crown'){crown(e);return;}
   if(e.mechanic==='anastasya.judgment'){
    if(e.judgment===0)for(let i=0;i<5;i++)emit(e,28,gate,0,'ice/'+i,{anastasyaProtection:2,part:i,label:'裁灭一段·冰伤',application:i===0||i===3?application():null});
    star(e,29+e.judgment,gate,0,'stellar',{anastasyaProtection:2,label:'苍星圣敕·裁灭'+numbers[e.judgment]+'段'});
    if(e.c6Judgment)star(e,33,gate,0,'c6',{anastasyaProtection:2,label:'六命·裁灭'});
    return;
   }
   if(e.mechanic==='anastasya.lance'){
    const i=e.normal;
    for(let j=0;j<lanceHits[i]-1;j++)emit(e,14+i,gate,0,'ice/'+j,{anastasyaProtection:2,part:j,label:'圣佑之枪·冰元素伤害',application:application(1,'anastasya.lance',2,2.5)});
    star(e,19+i,gate,0,'final',{anastasyaProtection:2,part:lanceHits[i]-1,label:'圣佑之枪·末击',ordinaryApplication:application(1,'anastasya.lance',2,2.5)});
    if(sealed===2&&e.time<sealEnd)sealEnd=Math.max(e.time,actionTime(sealEnd-2));
    remember(e);return;
   }
   if(e.mechanic==='anastasya.burst'){
    if(e.glory)star(e,27,gate,0,'glory',{anastasyaProtection:2,label:'永夜将明'});
    else emit(e,24,gate,0,'mercy',{anastasyaProtection:1,label:'致新世界',application:application()});
    return;
   }
   if(e.kind==='cast'&&e.action==='skill'){
    if(e.actionId==='skill.release'){release(e);remember(e);return;}
    if(e.actionId==='skill'&&release(e)){remember(e);return;}
    const hold=e.actionId==='skill.hold';
    if(!hold&&isGlory(e)&&encore&&e.time<c6Until){star(e,33,gate,0,'c6-hold',{anastasyaProtection:2,label:'六命·裁灭'});encore=false;}
    protection=hold?2:1;gloryCast=false;gloryUntil=hold?actionTime(e.time+15):-Infinity;
    honorUntil=actionTime(e.time+20);
    if(hold)holdUntil=actionTime(e.time+15);else tapUntil=actionTime(e.time+30);
    if(c.constellation>=6&&e.time>=c6Ready){c6Ready=actionTime(e.time+15);c6Until=actionTime(e.time+30);encore=true;}
    if(!hold){
     crownId=e.id;crownUntil=actionTime(e.time+20+Math.max(0,mercyUntil-e.time));
     timer(e,1,'anastasya.crown',{castId:crownId});
    } else {crownUntil=-Infinity;}
    emit(e,hold?11:10,gate,0,'skill',{label:'极星圣裁',application:application()});
   }else if(e.kind==='cast'&&e.action==='burst'){
    const glory=isGlory(e);
    if(glory){pausedGlory=Math.max(0,gloryUntil-e.time);gloryCast=true;sealStart=e.time;sealEnd=actionTime(e.time+14);sealed=2;judgments=0;}
    else {if(e.time<crownUntil)crownUntil=actionTime(crownUntil+20-Math.max(0,mercyUntil-e.time));mercyUntil=actionTime(e.time+20);}
    timer(e,2,'anastasya.burst',{glory,completionRoot:e.id});complete(e,actionTime(e.time+2));
   }else if(e.kind==='action'){
    if(e.action.startsWith('normal.')){
     const i=Number(e.action.at(-1))-1;
     if(isGlory(e)){timer(e,offsets[i],'anastasya.lance',{normal:i,completionRoot:e.id});complete(e,actionTime(e.time+offsets[i]));}
     else for(let j=0;j<bowHits[i];j++)emit(e,i,gate,0,'bow/'+j,{part:j,label:'长冬破晓·'+numbers[i]+'段'});
    }else{
     const index={aimed:5,charged:6,'plunge.collision':7,'plunge.low':8,plunge:9}[e.action];
     if(index!==undefined&&(!isGlory(e)||index>=7))emit(e,index,gate,0,e.action,{application:index===6?application():null});
    }
   }
   remember(e);
  },
  afterEvent(e){if(e.kind==='hit'&&!e.reactionDamage&&(conduct(e)||swirl(e)))reactionShortens({...e,enabled:and(e.enabled??1,observeHit(e))});},
 };
}
