import {cryoTravelerRuntime,javelin} from './cryo-traveler-runtime.mjs';
import {basicAttackRecipes,basicNativeDamage,defineActionRecipes} from '../action-recipes.mjs';
import {effect,numericSum} from '../rule-utils.mjs';
import {castFrameTable} from '../cast-frame-table.mjs';
import {isStellarConduct as conduct,isStellarSwirl as swirl} from '../native-damage-fields.mjs';

const basic=basicAttackRecipes({normals:[[0,13],[1,0],[2,0],[3,0],[4,0]],charged:[5,21],plunge:[7,8,9]});
const commands=defineActionRecipes([...basic.filter(a=>a.id!=='charged'),{id:'charged',label:'重击／冰凝',endOffsetMs:44/60*1000,events:[]},
 {id:'skill',label:'冰雾剑',endOffsetMs:32/60*1000,events:[]},
 {id:'burst',label:'聚冰成锋',endOffsetMs:javelin[4]*1000,events:[]},
]);
const frames=castFrameTable({skill:32,burst:73,charged:44},[]);

function cryoTraveler(id){
 const settings={cold_glow_stacks:0,radiance_mode:0,c2_em_state:0};
 return {
  id,element:'Cryo',weaponType:'Sword',nativeBackend:'legacy',panelIndex:10,reactionStatIndex:0,usesElementalApplications:true,
  enablesStellarConduct:true,enablesStellarSwirl:true,defaultWeapon:'FavoniusSword',previewWeapon:'DullBlade',
  capabilities:{energy:60,shield:false,nightsoul:false,arkhe:false},constellationTalents:{3:'skill3',5:'skill2'},
  nativeDamage:{...basicNativeDamage(basic),6:{category:'charged',element:'Physical'},10:{category:'skill',element:'Cryo'},11:{category:'skill',element:'Cryo'},
   ...Object.fromEntries([12,13,14].map(i=>[i,{category:'burst',element:'Cryo'}])),
   15:{category:'charged',element:'Cryo'},16:{category:'charged',element:'Cryo'}},
  nativeParameters:{['character.params.'+id+'.cold_glow_stacks']:{values:[0,1,2,3,4,5,6,7,8],constantFields:['atk_ratio','direct_stellarconduct_ratio','direct_stellarswirl_ratio']}},
  castFrames(a,rotation,c,next){
   if(next?.role===a.role&&next.kind!=='switch'){
    if(a.actionId==='skill'&&next.action==='burst')return 33;
    if(a.actionId==='burst')return 75;
    if(a.actionId==='charged'&&next.action==='burst')return 36;
    if(a.actionId==='charged'&&next.action==='skill')return 37;
   }
   return frames(a,rotation,c);
  },
  ...commands,createTimeline:cryoTravelerRuntime,createCombat:cryoTravelerRuntime,
  combatCompletion:a=>a.kind==='cast'&&a.action==='burst'?a.time+javelin[2]:undefined,
  modeled:['AetherCryoTalent1','AetherCryoC2','AetherCryoC6','LumineCryoTalent1','LumineCryoC2','LumineCryoC6'],
  normalize:p=>{p.character.params={[id]:{...settings}};},
  skillConfig:e=>({[id]:{e_infusion:e.travelerInfusion??false}}),
  create({role,profiles,rotation,math:m}){
   const c=profiles[role].character,sum=numericSum(m);
   const state=e=>rotation().characterState(role,e);
   return {
    prepare(p,e){Object.assign(p.character.params[id],{cold_glow_stacks:e.travelerGlow??0,radiance_mode:e.travelerRadiance??0});
    },
    attackBuffs(r,e){
     const s=state(e);return c.constellation>=2&&s?[effect('旅行者·嗡鸣的陨冰',{ElementalMastery:m.choose(m.lt(e.time,s.until[r]),m.choose(s.upgraded[r],120,60),0)})]:[];
    },
    damageBuffs(r,e,_panels,source){
     if(r===role||!conduct(e)&&!swirl(e))return [];
     const s=state(e),values={[conduct(e)?'StellarConductBaseBonus':'StellarSwirlBaseBonus']:m.min(.07,m.mul(.000035,sum(source(role).atk)))};
     if(c.constellation>=6)values[conduct(e)?'EnhanceStellarSuperconduct':'StellarSwirlBonus']=s?m.choose(m.lt(e.time,s.c6Until),m.mul(.05,s.c6Stacks),0):0;
     return [effect('旅行者·星耀祝礼与肃杀的熙冰',values)];
    },
   };
  },
 };
}
export const aetherCryo=cryoTraveler('AetherCryo');
export const lumineCryo=cryoTraveler('LumineCryo');
