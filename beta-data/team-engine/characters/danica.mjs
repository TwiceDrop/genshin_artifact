import {danicaRuntime,category} from './danica-runtime.mjs';
import {effect,numericSum} from '../rule-utils.mjs';
import {guardBurstRatioByLevel} from '../../danica-talent-values.mjs';
import {teamTalentUnlocked} from '../character-levels.mjs';
import {adjustAttackStellarBlessing} from '../native-bindings.mjs';
import {isStellarConduct as isConduct} from '../native-damage-fields.mjs';

const normals=['一','二','三','四'];
const nativeForm=(e,s)=>e.danicaForm??(typeof s?.form==='number'&&typeof s.anchorUntil==='number'&&e.time<s.anchorUntil?s.form:0);
const settings={form:0,radiance:false,ode:0,burst_active:false,cleaning_stacks:0,order:false};

const cleanBurstBonus=[0.3904,0.41968,0.44896,0.488,0.51728,0.54656,0.5856,0.62464,0.66368,0.70272,0.74176,0.7808,0.8296,0.8784,0.9272];

function adjustDanicaDamage(ctx){
 adjustAttackStellarBlessing(ctx);
 const {native,event,input,result,math:m,adjustSource}=ctx;
 if(event.damageModel!=='direct.stellarConduct'||!native.stellar_detail)return;
 const {ode,form}=input.character.params.Danica,attack=numericSum(m)(result.atk);
 const ratio=m.choose(m.gt(ode,0),form===2?m.choose(m.ge(ode,2),5,.8):.8,0);
 const replace=(field,group,label,value)=>{
  result[field].compiled=m.add(result[field].compiled,m.sub(value,group[label]??0));
  adjustSource?.(field,label,value,true);
 };
 replace('direct_stellarconduct_extra_fixed',native.stellar_detail.flat,'祝歌',m.mul(ratio,attack));
 if(input.character.constellation>=6&&form===2&&[11,23].includes(event.index)){
  const cap=m.min(1,m.div(attack,2000));
  replace('critical_stellarconduct',native.stellar_detail.reaction_critical,'角色效果',m.mul(.1,cap));
  replace('critical_damage_stellarconduct',native.stellar_detail.reaction_critical_damage,'角色效果',cap);
 }
}

export const danica={
 id:'Danica',element:'Electro',weaponType:'Claymore',nativeBackend:'extension',panelIndex:9,reactionStatIndex:0,stellarStatIndex:10,
 enablesStellarConduct:true,usesElementalApplications:true,defaultWeapon:'TorrentsOfSpring',previewWeapon:'WasterGreatsword',
 constellationTalents:{3:'skill3',5:'skill2'},capabilities:{energy:60,shield:true,nightsoul:false,arkhe:false},
 isBlunt:e=>e.element==='Physical'&&e.index<9,
 nativeDamage:Object.fromEntries(Array.from({length:24},(_,i)=>[i,i===13?{kind:'shield'}:{category:category(i),element:i<9?'Physical':'Electro',...(i>=6&&i<9?{plungeImpact:i!==6}:{})}])),
 actions:[{id:'skill',label:'涤尘准锚'},{id:'burst',label:'净世卫仪',endOffsetMs:2400},{id:'clean',label:'荡除之志'},{id:'clean.order',label:'清扫御令·荡除之志'},
  ...normals.map((n,i)=>({id:'normal.'+(i+1),label:'普通攻击·第'+n+'段'})),{id:'charged',label:'重击循环'},{id:'charged.end',label:'重击终结'},
  {id:'plunge.collision',label:'下坠期间伤害'},{id:'plunge.low',label:'低空下落攻击'},{id:'plunge',label:'高空下落攻击'}],
 nativePanelConstants:['atk'],adjustNativeDamage:adjustDanicaDamage,
 modeled:['DanicaAnchor','DanicaBlessing','DanicaGuardBurst','DanicaOde','DanicaC6'],
 expand(){},createTimeline:danicaRuntime,createCombat:danicaRuntime,combatCompletion:a=>a.kind==='cast'||a.kind==='action'?a.time:undefined,
 normalize:p=>{p.character.params={Danica:{...settings}};},
 create({role,profiles,rotation,math:m}){
  const c=profiles[role].character,sum=numericSum(m),state=e=>rotation().characterState(role,e);
  const anchor=(e,s)=>m.lt(e.time,s?.anchorUntil??-Infinity);
  const guard=(e,s)=>m.choose(anchor(e,s),m.eq(s?.form??0,1),0);
  return {
   prepare(p,e){
    const s=state(e),form=nativeForm(e,s),radiance=e.danicaRadiance??rotation().reactionAt(e).radiance??0;
    Object.assign(p.character.params.Danica,{form,radiance:typeof radiance==='object'||!!radiance,ode:s?.odes[role]??0,
     burst_active:false,cleaning_stacks:0,order:e.index===23});
   },
   attackBuffs(r,e,_panels){const s=state(e);
    if(r!==role||!teamTalentUnlocked(c,4))return [];
    const nativeGuard=e.role===role&&nativeForm(e,s)===1;
    return [effect('达妮卡·护持之志',{ATKPercentage:m.mul(.2,m.sub(guard(e,s),nativeGuard?1:0))})];
   },
   damageBuffs(r,e,_panels,source){
    const s=state(e),front=rotation().activeRole(e.time,e.rootOrder)===r,polar=rotation().reactionAt(e).radiance??0,live=anchor(e,s);
    const native=r===role&&!e.reactionDamage&&e.index!==undefined,owner=source(role),atk=sum(owner.atk),v={};
    const form=native?nativeForm(e,s):0;
    const nativeAnchor=form===1||form===2;
    const delta=m.sub(live,nativeAnchor?1:0),activeBurst=m.choose(live,m.lt(e.time,s?.burstUntil??-Infinity),0);
    if(s)v.ATKFromSecondaryConversion=m.choose(m.choose(activeBurst,m.eq(s.burstForm,1),0),m.mul(m.min(4000,sum(owner.atk_convertible)),guardBurstRatioByLevel[c.skill3]*(c.constellation>=1?2:1)),0);
    if(teamTalentUnlocked(c,1)){
     const nativeRadiance=e.danicaRadiance??polar,nativeRadiant=typeof nativeRadiance==='object'||!!nativeRadiance;
     const active=m.choose(live,m.choose(polar,.3,.15),0);
     v.ResMinusElectro=m.sub(active,nativeAnchor?(nativeRadiant ? .3 : .15):0);
     v.ResMinusCryo=m.sub(m.choose(live,m.choose(polar,.3,0),0),nativeAnchor&&nativeRadiant ? .3 : 0);
    }
    if(isConduct(e)){
     if(!native){
      v.StellarConductBaseBonus=m.min(.14,m.mul(atk,.00007));
      if(c.constellation>=2){const ode=s?.odes[r]??0;
       v.StellarConductFlat=m.mul(atk,m.choose(m.gt(ode,0),r===role?m.choose(m.eq(s?.form??0,2),m.choose(m.ge(ode,2),5,.8),.8):.8,0));}
     }
     if(c.constellation>=6){
      v.StellarConductElevation=m.mul(delta,.15);
      if(front)v.EnhanceStellarSuperconduct=m.choose(guard(e,s),m.min(.4,m.mul(atk,.0001)),0);
     }
     if(native&&[11,23].includes(e.index)){
      const cleanBurst=m.choose(activeBurst,m.eq(s?.burstForm??0,2),0);
      v.EnhanceStellarSuperconduct=m.add(v.EnhanceStellarSuperconduct??0,m.choose(cleanBurst,cleanBurstBonus[c.skill3]*(c.constellation>=1?2.2:1),0));
     }
    }
    return [effect('达妮卡·定锚与星耀祝礼',v)];
   },
  };
 },
};
