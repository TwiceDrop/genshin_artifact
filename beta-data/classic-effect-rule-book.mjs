import {normalizeBuffParameters} from './buff-rule-registry.mjs';
import {R,E,P,V,op,mul,add,sub,min,max,eq,and,or,not,choose,at,includes,floor,elements,recipient,rate} from './rule-dsl.mjs';
import tables from './classic-talent-tables.mjs';
const talent=(table,parameter)=>at(tables[table],sub(P(parameter),1));
const selected=(prefix,value,when=true)=>elements.map(e=>E(prefix+e,value,and(when,eq(P('element'),e))));
export const CLASSIC_EFFECT_RULE_BOOK={
 BennettQ:R([E('ATKFixed',mul(P('base_atk'),add(talent('bennett_elemental_burst_atk_bonus','skill3'),choose(P('c1'),.2,0))))]),
 EulaE:R(['ResMinusCryo','ResMinusPhysical'].map(a=>E(a,talent('eula_elemental_skill_res_cryo_minus','skill2')))),
 GorouE1:R([E('DEFFixed',talent('gorou_elemental_skill_def_bonus','skill2'))]),GorouC6:R([E('CriticalDamageGeo',at([0,.1,.2,.4],P('level')))]),
 KaedeharaKazuhaTalent2:R(selected('Bonus',mul(.0004,P('em')))),
 KujouSaraEOrQ:R([E('ATKFixed',mul(P('base_atk'),talent('kujou_sara_elemental_skill_atk_bonus','skill2'))),E('CriticalDamageElectro',.6,P('c6'))]),
 MonaQ:R([E('BonusBase',talent('mona_elemental_burst_bonus','skill3')),E('CriticalBase',.15,P('c4')),E('CriticalDamageBase',.15,P('c4_magus',false))]),
 RaidenShogunE:R([E('BonusElementalBurst',mul(P('energy'),talent('raiden_shogun_elemental_skill_q_bonus','skill2')))]),
 RosariaTalent2:R([E('CriticalBase',min(max(mul(P('crit'),.0015),0),.15))]),
 ShenheE:R([E('ExtraDmgCryo',mul(P('atk'),talent('shenhe_elemental_skill_damage_bonus','skill2')))]),
 ShenheQ:R(['ResMinusCryo','ResMinusPhysical'].map(a=>E(a,talent('shenhe_elemental_burst_res_minus','skill3')))),
 ShenheTalent1:R([E('BonusCryo',.15),E('CriticalDamageCryo',.15,P('c2'))]),
 ShenheTalent2:R([...['ElementalSkill','ElementalBurst'].map(s=>E('Bonus'+s,.15,eq(P('t'),0))),...['NormalAttack','ChargedAttack','PlungingAttack'].map(s=>E('Bonus'+s,.15,not(eq(P('t'),0))))]),
 SucroseTalent2:R([E('ElementalMastery',mul(P('em'),.2))]),SucroseC6:R(selected('Bonus',add(.2,choose(P('magus',false),.0857142,0)))),
 ThomaTalent1:R([E('ShieldStrength',mul(.05,P('stack')))]),
 VentiC2:R(['ResMinusAnemo','ResMinusPhysical'].map(a=>E(a,choose(P('levitating'),.24,.12)))),
 VentiC6:R([E('ResMinusAnemo',.2),...selected('ResMinus',.2,P('is_convert'))]),
 YoimiyaTalent2:R([E('ATKPercentage',mul(add(P('talent1_stack'),10),.01))]),
 YunjinQ:R([E('ExtraDmgNormalAttack',mul(P('def'),add(talent('yunjin_elemental_burst_dmg_bonus','skill3'),choose(P('talent2'),at([0,.025,.05,.075,.115],P('ele_count')),0))))]),
 YelanTalent2:R([E('BonusBase',add(.01,mul(.035,P('secs'))))]),YelanC4:R([E('HPPercentage',mul(.1,P('count')))]),
 KamisatoAyatoQ:R([E('BonusNormalAttack',talent('kamisato_ayato_elemental_burst_bonus','skill_level'))]),
 TighnariC4:R([E('ElementalMastery',choose(P('after_reaction'),120,60))]),DoriC4:R([E('IncomingHealingBonus',.5,P('hp_below50')),E('Recharge',.3,P('energy_below50'))]),
 FurinaQ:R([E('BonusBase',mul(P('fanfare_value'),talent('furina_q_bonus1','skill_level'))),E('HealingBonus',mul(P('fanfare_value'),talent('furina_q_bonus2','skill_level')))]),
 NilouTalent2:R([E('EnhanceBloom',min(mul(floor(op('div',sub(P('hp'),30000),1000)),.09),4))],{when:op('gte',P('hp'),31000)}),
 NilouC2:R([E('ResMinusHydro',.35,P('hydro')),E('ResMinusDendro',.35,P('dendro'))]),
 CandaceTalent2:R([E('BonusNormalAndElemental',mul(floor(op('div',P('hp'),1000)),.005))]),
 NahidaTalent1:R([E('ElementalMasteryExtra',min(mul(P('max_em'),.25),250))]),
 FaruzanQ:R([E('ResMinusAnemo',mul(.3,P('rate_q1'))),E('BonusAnemo',mul(talent('faruzan_q_bonus','q_level'),P('rate_q2'))),E('ExtraDmgAnemo',mul(.32,P('base_atk'),P('rate_talent2'))),E('CriticalDamageAnemo',mul(.4,P('rate_q2')),P('enable_c6'))]),
 Mika:R([E('BonusPhysical',mul(.1,P('stack_talent2'))),E('CriticalDamagePhysical',mul(.6,P('rate_c6')))]),
 KavehQ:R([E('EnhanceBloom',mul(talent('kaveh_q_bonus','q_level'),rate))]),
 BaizhuTalent2:R([...['EnhanceBurning','EnhanceBloom','EnhanceBurgeon','EnhanceHyperbloom'].map(a=>E(a,mul(V('steps'),.002,rate))),...['EnhanceAggravate','EnhanceSpread'].map(a=>E(a,mul(V('steps'),.008,rate))),E('EnhanceMoonelectro',mul(V('steps'),.007,rate))],{variables:{steps:floor(op('div',min(P('hp'),50000),1000))}}),
 BaizhuC4:R([E('ElementalMastery',mul(80,rate))]),
 XianyunTalent1:R([E('CriticalBase',choose(op('lt',P('stack'),.000001),0,choose(op('lt',P('stack'),1),mul(P('stack'),.04),add(.02,mul(P('stack'),.02)))))]),
 XianyunTalent2:R([E('ExtraDmgPlungingAttackLowHigh',mul(min(9000,mul(P('atk'),2)),choose(P('c2'),2,1),rate))]),
 KachinaC4:R([E('DEFPercentage',mul(add(.04,mul(.04,P('character_count'))),rate))]),
 XilonenE:R(elements.map(e=>E('ResMinus'+e,talent('xilonen_e_res','skill_level'),includes(P('elements'),e)))),
 XilonenC2:R([E('BonusBase',.5,includes(P('elements'),'Geo')),E('ATKPercentage',.45,includes(P('elements'),'Pyro')),E('HPPercentage',.45,includes(P('elements'),'Hydro')),E('CriticalDamageBase',.6,includes(P('elements'),'Cryo'))]),
 XilonenC4:R(['ExtraDmgNormalAttack','ExtraDmgChargedAttack','ExtraDmgPlungingAttack'].map(a=>E(a,mul(.65,P('def'))))),
 CitlaliTalent1:R([
  ...['ResMinusPyro','ResMinusHydro'].map(a=>E(a,mul(choose(P('has_c2'),.4,.2),rate))),
  E('ElementalMastery',mul(250,rate),and(P('has_c2'),not(eq(recipient,'Citlali')))),
 ]),
 CitlaliC1:R(['ExtraDmgNormalAttack','ExtraDmgChargedAttack','ExtraDmgPlungingAttack','ExtraDmgElementalSkill','ExtraDmgElementalBurst'].map(a=>E(a,mul(2,P('em'))))),
 CitlaliC6:R(['BonusPyro','BonusHydro'].map(a=>E(a,mul(.015,P('stack'))))),
 YumemizukiMizukiC1:R([E('SwirlExtraDmg',mul(11,P('em')))]),
 YumemizukiMizukiC2:R(['BonusPyro','BonusHydro','BonusElectro','BonusCryo'].map(a=>E(a,mul(.0004,P('em'))))),
};

// Both debuffs refresh independently. Combine active copies before named-buff deduplication.
export function mergeNilouC2(buffs) {
 const active=b=>b.name==='NilouC2'&&!b.lock&&b.config?.NilouC2?.active!==false;
 const copies=buffs.filter(active);
 if(copies.length<2)return buffs;
 const params=copies.map(b=>normalizeBuffParameters('NilouC2',b.config?.NilouC2));
 const combined={hydro:params.some(p=>p.hydro),dendro:params.some(p=>p.dendro)};
 const result=buffs.filter(b=>!active(b));
 result.splice(buffs.indexOf(copies[0]),0,{...copies[0],config:{NilouC2:combined}});
 return result;
}
