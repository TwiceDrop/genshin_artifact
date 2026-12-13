import {dionaRuntime,bottle} from './diona-runtime.mjs';
import {basicAttackRecipes,basicNativeDamage,defineActionRecipes} from '../action-recipes.mjs';
import {elementalApplication as application} from '../ice-electro-reactions.mjs';
import {effect} from '../rule-utils.mjs';
import {isStellarConduct,isStellarSwirl,isSuperconduct} from '../native-damage-fields.mjs';
import {castFrameTable} from '../cast-frame-table.mjs';

function claws(count,first){
 const events=Array.from({length:count},(_,i)=>({
  kind:'hit',key:'claw/'+i,index:10,category:'skill',element:'Cryo',part:i,delay:(first+i)/60,
  application:application(1,'diona.paws',3,2.5),
 }));
 return {events,endOffsetMs:events.at(-1).delay*1000};
}
const basic=basicAttackRecipes({normals:[[0,0],[1,0],[2,0],[3,0],[4,0]],aimed:[5,0],charged:[6,0,'Cryo'],plunge:[7,8,9]});
const fogEvents=[{kind:'hit',key:'bottle',index:12,category:'burst',element:'Cryo',delay:bottle,application:application(1,'diona.burst',3,2.5)},
 ...Array.from({length:6},(_,i)=>{
  const delay=bottle+2*(i+1);
  return [{kind:'hit',key:'fog/'+i,index:13,category:'burst',element:'Cryo',delay,persistent:true,application:application(1,'diona.burst',3,2.5)},
   {kind:'heal',key:'heal/'+i,delay,recipients:'active',healing:'diona.fog'}];
 }).flat()];
const commands=defineActionRecipes([...basic,
 {id:'skill',label:'猫爪冻冻·点按',...claws(2,41)},
 {id:'skill.hold',label:'猫爪冻冻·长按',...claws(5,41)},
 {id:'burst',label:'最烈特调',endOffsetMs:58/60*1000,events:fogEvents},
]);
const frames=castFrameTable({skill:27,'skill.hold':45,burst:41},[]);
export const diona={
 id:'Diona',element:'Cryo',weaponType:'Bow',nativeBackend:'legacy',panelIndex:10,reactionStatIndex:0,usesElementalApplications:true,
 defaultWeapon:'SacrificialBow',previewWeapon:'HuntersBow',capabilities:{energy:80,shield:true,nightsoul:false,arkhe:false,region:'Mondstadt'},
 constellationTalents:{3:'skill3',5:'skill2'},nativeDamage:{...basicNativeDamage(basic),10:{category:'skill',element:'Cryo'},11:{kind:'shield'},
  12:{category:'burst',element:'Cryo'},13:{category:'burst',element:'Cryo'},14:{kind:'healing'},15:{category:'skill',element:'Cryo'}},
 castFrames(a,rotation,c,next){
  if(a.actionId==='skill.hold'&&next?.role===a.role&&next.action==='burst')return 67;
  if(a.actionId==='burst'&&next?.role===a.role&&next.action==='skill')return 64;
  return frames(a,rotation,c);
 },
 ...commands,createTimeline:dionaRuntime,createCombat:dionaRuntime,finiteFollowupDelay:()=>12/60,
 modeled:['DionaC6G50','DionaC6StellarConduct'],
 normalize:p=>{p.character.params={Diona:{hp_below_50:false}};},
 create({role,profiles,rotation,math:m}){
  const c=profiles[role].character,health=(r,e)=>rotation().healthAt(e).ratios[r];
  const live=(r,e,key)=>m.lt(e.time,rotation().characterState(role,e)?.[key][r]??-Infinity);
  return {
   attackBuffs(r,e){return c.constellation>=6?[effect('迪奥娜·猫尾打烊之时',{ElementalMastery:m.choose(live(r,e,'visits'),m.choose(m.gt(health(r,e),.5),200,0),0)})]:[];},
   damageBuffs(r,e){
    if(c.constellation<6)return [];
    const conduct=isStellarConduct(e)||isSuperconduct(e);
    const attribute=isStellarConduct(e)?'EnhanceStellarSuperconduct':isStellarSwirl(e)?'StellarSwirlBonus':
      isSuperconduct(e)?'EnhanceSuperconduct':e.damageModel==='reaction.swirlCryo'?'EnhanceSwirlCryo':null;
    return attribute?[effect('迪奥娜·猫尾打烊之时·辉映',{[attribute]:m.choose(live(r,e,conduct?'conductVisits':'swirlVisits'),.4,0)})]:[];
   },
   incoming(e,r){return c.constellation>=6?m.choose(live(r,e,'visits'),m.choose(m.ge(.5,health(r,e)),.3,0),0):0;},
   healingBase(e,_p,native){if(e.healing==='diona.fog')return native(14);},
  };
 },
};
