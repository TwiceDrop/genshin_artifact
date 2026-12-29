const fields=['scaling','ratio','extra_base','independent','base_multiplier','base_bonus','bonus','flat','critical','critical_damage','reaction_critical','reaction_critical_damage','res_minus','elevation','universal_elevation','final_multiplier'];
export const STELLAR_DETAIL_KEYS=['direct_stellarconduct','direct_stellarswirl'];
function nativeStellarDetail(row, key) {
 const d = row.detail, s = d.sources
 const em = d.scales_with_mastery
 const skill = (sources, value) => value ? {...sources, 技能: value} : sources
 const fixed = key === 'direct_stellarswirl' || d.fixed_coefficient
 return {
  ...s, native: true, active: true, element: row.element,
  scaling_name: em ? '元素精通' : '攻击力', scaling: em ? s.elemental_mastery : s.atk,
  ratio: {技能倍率: d.ratio}, mastery: s.elemental_mastery, scalesWithMastery: em,
  em_ratio: skill({}, d.extra_em_ratio), atk_addend: skill({}, d.base_atk_ratio),
  base_multiplier: fixed ? {基础倍率: d.coefficient} : {基础倍率: 1, ...s.base_multiplier},
  skill_multiplier: skill({}, d.skill_multiplier && d.skill_multiplier - 1),
  bonus: skill(s.bonus, d.skill_bonus), flat: skill(s.flat, d.skill_flat),
  reaction_critical: skill(s.reaction_critical, d.skill_cr),
  reaction_critical_damage: skill(s.reaction_critical_damage, d.skill_cd),
  elevation: skill(s.elevation, d.skill_elevation),
  resistance: {基础抗性: d.enemy_resistance},
 }
}
export function stellarDetail(analysis,key,characterName){
 if(!analysis[key])return null;
 if(analysis.stellar_detail)return analysis.stellar_detail;
 const family=key==='direct_stellarconduct'?'stellarconduct':'stellarswirl',em=characterName==='YumemizukiMizuki';
 if(analysis.nativeResults?.[key]?.detail?.sources)return nativeStellarDetail(analysis.nativeResults[key],key);
 return {element:analysis.element,scaling_name:em?'元素精通':'攻击力',active:true,
  scaling:em?analysis.em:analysis.atk,ratio:analysis[key+'_ratio'],extra_base:analysis[key+'_extra_damage'],independent:{},
  base_multiplier:{'基础倍率':analysis[key+'_base_multiplier']},base_bonus:analysis[key+'_base_compose'],bonus:analysis[key+'_compose'],flat:analysis[key+'_extra_fixed'],
  critical:analysis.critical,critical_damage:analysis.critical_damage,reaction_critical:analysis['critical_'+family],reaction_critical_damage:analysis['critical_damage_'+family],
  res_minus:analysis.res_minus,elevation:analysis['elevate_'+family+'_compose'],universal_elevation:analysis.elevate_stellar_glimmer_reaction_compose,final_multiplier:analysis.stellar_glimmer_reaction_damage_multiplier};
}
export function stellarDetailState(detail){
 const keys=detail.native ? [...fields,'mastery','em_ratio','atk_addend','skill_multiplier','resistance'] : fields
 const state={...detail,...Object.fromEntries(keys.map(key=>[key,Object.entries(detail[key]||{}).map(([name,value])=>({name,value,checked:true}))]))}
 if(detail.scalesWithMastery)state.mastery=state.scaling
 return state
}
const sum=rows=>rows.reduce((s,item)=>s+(item.checked?Number(item.value):0),0);
export function stellarCalculation(state,enemy){
 const value=key=>sum(state[key])
 const em=state.native ? value('mastery') : 0
 const scaling=value('scaling')*value('ratio')+(state.native ? em*value('em_ratio') : value('extra_base'))
 const coefficient=value('base_multiplier')
 const baseAddend=state.native ? value('scaling')*value('atk_addend') : 0
 const body=scaling*coefficient+baseAddend
 const independent=(1+value('independent'))*(state.native ? 1+value('skill_multiplier') : 1)
 const baseBonus=value('base_bonus'), bonus=value('bonus'), mastery=6*em/(2000+em)
 const boost=1+bonus+mastery
 const amplified=body*independent*(1+baseBonus)*boost
 const resistance=(state.native ? value('resistance') : enemy[state.element.toLowerCase()+'_res'])-value('res_minus'),res=resistance<0?1-resistance/2:resistance>.75?1/(1+4*resistance):1-resistance;
 const flat=value('flat'), elevation=1+value('elevation')+value('universal_elevation'), finalMultiplier=1+value('final_multiplier')
 const n=state.active?(amplified+flat)*res*elevation*finalMultiplier:0;
 const cr=Math.max(0,Math.min(1,value('critical')+value('reaction_critical'))),cd=value('critical_damage')+value('reaction_critical_damage');
 const critMultiplier=1+cr*cd
 const result={non_critical:n,critical:n*(1+cd),expectation:n*critMultiplier}
 return {scaling,coefficient,baseAddend,baseBonus,independent,bonus,boost,amplified,flat,
  em:state.native ? em : undefined,mastery:state.native ? mastery : undefined,
  res,elevation,finalMultiplier,cr,cd,critMultiplier,result}
}
export function stellarDetailResult(state,enemy){
 return stellarCalculation(state,enemy).result
}
