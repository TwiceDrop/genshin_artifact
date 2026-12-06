import {anastasyaRuntime,numbers,offsets,category} from './anastasya-runtime.mjs';
import {effect,numericSum} from '../rule-utils.mjs';
import {teamTalentUnlocked} from '../character-levels.mjs';
import {mercyBurstBonusByLevel} from '../../anastasya-talent-values.mjs';
import {adjustAttackStellarBlessing} from '../native-bindings.mjs';

import {isStellarConduct as conduct,isStellarSwirl as swirl} from '../native-damage-fields.mjs';
const noProtection={protection:0,radiance:0,honors:0,burst_active:false,c2_tap:false,c2_hold:false,c6_active:false};

export const anastasya={
 id:'Anastasya',element:'Cryo',weaponType:'Bow',nativeBackend:'extension',panelIndex:10,reactionStatIndex:0,stellarStatIndex:27,
 enablesStellarConduct:true,enablesStellarSwirl:true,stellarGlimmerAscension:c=>teamTalentUnlocked(c,4),usesElementalApplications:true,defaultWeapon:'Silverdawn',previewWeapon:'HuntersBow',
 constellationTalents:{3:'skill3',5:'skill2'},capabilities:{energy:50,shield:false,nightsoul:false,arkhe:false},isBlunt:e=>[8,9].includes(e.index),
 nativeDamage:Object.fromEntries(Array.from({length:34},(_,i)=>[i,{category:category(i),element:i<6||i>=7&&i<10?'Physical':'Cryo',...(i>=7&&i<10?{plungeImpact:i!==7}:{})}])),
 actions:[{id:'skill',label:'极星圣裁·点按',endOffsetMs:200},{id:'skill.hold',label:'极星圣裁·长按',endOffsetMs:200},
  {id:'skill.release',label:'苍星圣敕·裁灭',endOffsetMs:1900},{id:'burst',label:'致新世界／永夜将明',endOffsetMs:2000},
  ...numbers.map((n,i)=>({id:'normal.'+(i+1),label:'普通攻击·第'+n+'段',endOffsetMs:offsets[i]*1000})),
  {id:'aimed',label:'瞄准射击'},{id:'charged',label:'满蓄力瞄准射击'},{id:'plunge.collision',label:'下坠期间伤害'},
  {id:'plunge.low',label:'低空下落攻击'},{id:'plunge',label:'高空下落攻击'}],
 nativePanelConstants:['atk'],adjustNativeDamage:adjustAttackStellarBlessing,
 modeled:['AnastasyaHonors','AnastasyaBlessing','AnastasyaMercyBurst','AnastasyaA4','AnastasyaC2','AnastasyaC6'],
 expand(){},createTimeline:anastasyaRuntime,createCombat:anastasyaRuntime,combatCompletion:a=>a.kind==='cast'||a.kind==='action'?a.time:undefined,
 normalize:p=>{p.character.params={Anastasya:{...noProtection}};},
 create({role,profiles,elements,rotation,math:m}){
  const c=profiles[role].character,sum=numericSum(m),state=e=>rotation().characterState(role,e);
  function shares(r,e){
   const s=state(e);
   if(!s||e.time>=s.honorUntil||!teamTalentUnlocked(c,1))return 0;
   if(e.time<s.sealStart||!s.sealed)return 1;
   const sealActive=m.lt(e.time,m.add(s.sealEnd,8));
   const sealed=s.sealed===1?r===role:r!==role;
   if(sealed)return m.choose(sealActive,c.constellation>=1?1:0,1);
   const count=s.sealed===1?1:profiles.length-1;
   const distributed=count/(profiles.length-count);
   return m.choose(sealActive,1+distributed*(s.sealed===1&&c.constellation>=1?3:1),1);
  }
  return {
   prepare(p,e){
    const s=state(e),protection=e.anastasyaProtection??s?.protection??0;
    Object.assign(p.character.params.Anastasya,{protection,radiance:e.anastasyaRadiance??0,honors:0,
     burst_active:e.time<(s?.mercyUntil??-Infinity),c2_tap:e.time<(s?.tapUntil??-Infinity),c2_hold:e.time<(s?.holdUntil??-Infinity),
     c6_active:e.time<(s?.c6Until??-Infinity)});
    p.team_effects={...p.team_effects,action_axis:true};
   },
   attackBuffs(r,e){
    const s=state(e),base=shares(r,e);
    const owned=e.index===33&&r===role&&e.time<(s?.honorUntil??-Infinity)?m.choose(m.ge(e.time,s.sealEnd),profiles.length,base):base;
    const n=m.mul(owned,c.constellation>=4?1.3:1);
    return [effect('安娜丝塔夏·荣勋',{CriticalDamageBase:m.mul(n,.12),...(c.constellation>=1?(elements[r]==='Cryo'?{ATKPercentage:m.mul(n,.15)}:{ElementalMastery:m.mul(n,60)}):{})})];
   },
   damageBuffs(r,e,_panels,source){
    if(!conduct(e)&&!swirl(e))return [];
    const sc=conduct(e),s=state(e),other=r!==role,reaction=e.damageModel.startsWith('reaction.'),v={};
    if(other||reaction){
     v[sc?'StellarConductBaseBonus':'StellarSwirlBaseBonus']=m.min(.14,m.mul(.00007,sum(source(role).atk)));
     v[sc?'EnhanceStellarSuperconduct':'StellarSwirlBonus']=s&&e.time<s.mercyUntil?mercyBurstBonusByLevel[c.skill3]:0;
     if(c.constellation>=2){v[sc?'StellarConductElevation':'StellarSwirlElevation']=.05;v[sc?'StellarConductCritDamage':'StellarSwirlCritDamage']=s&&e.time<s.tapUntil?.5:0;}
     if(c.constellation>=6&&s&&e.time<s.c6Until&&s.protection===1)v[sc?'StellarConductElevation':'StellarSwirlElevation']=(v[sc?'StellarConductElevation':'StellarSwirlElevation']??0)+.1;
    }
    return [effect('安娜丝塔夏·星耀祝礼与加护',v)];
   },
  };
 },
};
