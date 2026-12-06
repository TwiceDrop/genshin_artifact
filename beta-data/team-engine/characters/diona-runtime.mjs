import {elementalApplication as application} from '../ice-electro-reactions.mjs';
import {actionTime} from '../rule-utils.mjs';
import {afterEvent,compareEventPosition,eventKey} from '../event-order.mjs';
import {triggersReaction} from '../reaction-events.mjs';
import {scalarMath} from '../../team-dps-numeric-rules.mjs';
export const bottle=58/60;

export function dionaRuntime({role,profile,profiles,math:m=scalarMath,reactions,activeRole,enqueue,resources=[],recordResource=row=>resources.push(row)}){
 const c=profile.character,history=[],visits=profiles.map(()=>-Infinity),conductVisits=[...visits],swirlVisits=[...visits];
 const shieldPerPaw=[1.8,1.9,2,2.1,2.2,2.3,2.4][Math.min(6,c.skill2)];
 const and=(x,y)=>m.choose(x,y,0);
 let shieldUntil=-Infinity,skillUntil=-Infinity,coordinateReady=-Infinity,burstId;
 function remember(e){history.push({at:afterEvent(e),shieldUntil,visits:[...visits],conductVisits:[...conductVisits],swirlVisits:[...swirlVisits]});}
 return {
  stateAt(e){return history.findLast(s=>compareEventPosition(s.at,e)<=0);},
  onEvent(e){
   const gate=e.enabled??1;
   if(e.role===role&&e.kind==='cast'&&e.action==='burst'&&c.constellation>=1)
    enqueue({kind:'timer',mechanic:'diona.refund',role,time:actionTime(e.time+bottle+12),rootOrder:e.rootOrder+21,eventId:e.id+'/refund',enabled:gate});
   if(e.role===role&&e.mechanic==='diona.refund')
    recordResource({...e,kind:'resource',resource:'energy',amount:15,reason:'diona.burstExpired'});
   if(e.role===role&&e.kind==='cast'&&e.action==='skill'){
    const hold=e.actionId==='skill.hold';
    skillUntil=actionTime(e.time+20);
    enqueue({kind:'timer',mechanic:'diona.shield',role,time:actionTime(e.time+41/60),rootOrder:e.rootOrder+19,
     eventId:e.id+'/shield',duration:shieldPerPaw*(hold?5:2)});
   }
   if(e.role===role&&e.mechanic==='diona.shield'){shieldUntil=actionTime(e.time+e.duration);remember(e);}
   if(e.role===role&&e.kind==='cast'&&e.action==='burst'&&c.constellation>=6){
    burstId=e.id;
    for(let i=0;i<25;i++)enqueue({kind:'timer',mechanic:'diona.fog',role,time:actionTime(e.time+bottle+i/2),rootOrder:e.rootOrder+9,eventId:e.id+'/visit/'+i,castId:e.id});
   }
   if(e.role===role&&e.mechanic==='diona.fog'&&e.castId===burstId){
    const target=activeRole(e.time,e.rootOrder),end=actionTime(e.time+2);
    if(target<0)return;
    visits[target]=end;
    const {radiance,swirlRadiance}=reactions.view();
    conductVisits[target]=m.choose(radiance,end,conductVisits[target]);
    swirlVisits[target]=m.choose(and(m.choose(radiance,0,1),swirlRadiance),end,swirlVisits[target]);
    remember(e);
   }
   if(!triggersReaction(e)||!['Superconduct','StellarConduct','StellarSwirl','Swirl','SwirlCryo'].includes(e.reaction)
     ||e.reaction==='Swirl'&&!e.elements.includes('Cryo')||e.time>=skillUntil) return;
   const ready=and(gate,m.ge(e.time,coordinateReady));
   if(typeof ready!=='object'&&!ready)return;
   coordinateReady=m.choose(ready,actionTime(e.time+3.5),coordinateReady);
   for(let i=0;i<3;i++)enqueue({kind:'hit',followup:true,completionRoot:e.completionRoot,role,index:15,category:'skill',element:'Cryo',
    time:actionTime(e.time+(10+i)/60),rootOrder:e.rootOrder,part:i,application:application(1,'diona.paws',3,2.5),enabled:ready,label:'珍选秘藏·协同猫爪',eventId:eventKey(e)+'/diona/'+i,parentEventId:eventKey(e)});
  },
 };
}
