import {mergeNilouC2} from './classic-effect-rule-book.mjs';
import {resolveMoonlight} from './lunar-equipment-rules.mjs';
import {normalizeEnemy} from './enemy-interface.mjs';
import {travelerResonanceEffect} from './traveler-model.mjs';
import {expandMityaBuffs} from './preview-7201-buffs.mjs';
import {withDanicaFormSettings} from './preview-7201-config.mjs';
import {SNEZHNAYA_SUPPORT_RULES} from './anastasya-danica-support.mjs';
import {EXTENSION_BUFF_REGISTRY} from './extension-buffs.mjs';
import sets from '../src/assets/_gen_artifact.js';
const defaults=Object.fromEntries(Object.values(sets).filter(s=>(s.config2?.length||s.config4?.length)).map(s=>[
 'config_'+s.name2.replace(/([A-Z])/g,'_$1').replace(/^_/,'').toLowerCase(),
 Object.fromEntries([...(s.config2||[]),...(s.config4||[])].map(p=>[p.name,p.default]))
]));
export function normalizeBonusInput(input){
 const supplied=input.artifacts_config??input.artifact_config;
 if(supplied==null)return {...input,artifacts_config:null,artifact_config:null};
 const config={...defaults};
 for(const [key,value]of Object.entries(supplied))if(value!=null)config[key]={...(defaults[key]||{}),...value};
 // Native stat gains call this field artifacts_config; reference calculations
 // use artifact_config. Both must describe the same set activation state.
 return {...input,artifacts_config:config,artifact_config:config};
}
function normalizeInput(input){
 if(!input||typeof input!=='object'||Array.isArray(input))return input;
 if(input.single_interfaces)return {...input,single_interfaces:input.single_interfaces.map(normalizeInput)};
 if(input.name==='Danica')return withDanicaFormSettings(input);
 if(input.character?.name==='Danica')input={...input,character:withDanicaFormSettings(input.character)};
 if(Array.isArray(input.characters))input={...input,characters:input.characters.map(withDanicaFormSettings)};
 // Character-specific HP target shares the native MaxHP calculation.
 for(const key of ['target_function','tf'])if(input[key]?.name==='VodyanitsaMaxHP')
  input={...input,[key]:{...input[key],name:'MaxHP'}};
 if(input.character&&Array.isArray(input.buffs)){
  const buffs=mergeNilouC2(expandMityaBuffs(input.buffs).filter(buff=>buff.lock!==true&&buff.config?.[buff.name]?.active!==false));
  if (input.character.name === 'Anastasya') buffs.push({name:'AnastasyaA4', config:'NoConfig'});
  const resonance=travelerResonanceEffect(input.character);
  if(resonance)buffs.push(resonance);
  // Resolve teammate effects with the full input before branching to the release or extension kernel.
  const seen = new Set();
  input={...input,buffs:buffs.flatMap(buff=>{
   if (!Object.hasOwn(SNEZHNAYA_SUPPORT_RULES, buff.name)) return [buff];
   if (seen.has(buff.name)) return [];
   seen.add(buff.name);
   return EXTENSION_BUFF_REGISTRY.compile(buff,input);
  })};
  input=resolveMoonlight(input);
 }
 if(input.character&&input.enemy!=null)input={...input,enemy:normalizeEnemy(input.enemy)};
 if(!input.character||input.artifact_config==null)return input;
 return {...input,artifact_config:normalizeBonusInput({artifact_config:input.artifact_config}).artifact_config};
}
export function withInterfaceContracts(api){
 return Object.fromEntries(Object.entries(api).map(([name,Class])=>[name,name==='TransformativeDamage'?Class:new Proxy(Class,{get(target,method){
  const fn=Reflect.get(target,method);if(typeof fn!=='function')return fn;
  return (...args)=>{
   if(name==='BonusPerStat'&&method==='bonus_per_stat'){
    const result=fn(normalizeBonusInput(normalizeInput(args[0])));
    if(Object.values(result).some(values=>Array.isArray(values)&&values.some(value=>!Number.isFinite(value))))
     throw Error('当前目标的基准值为零或收益不是有限数，无法计算百分比收益；请调整目标或角色状态后重试。');
    return result;
   }
   try{return fn(...args.map(normalizeInput))}catch(error){
    if(name==='CommonInterface'&&method==='get_artifacts_rank_by_character'&&error?.message==='unreachable')throw Error('此目标的静态评分未实现，请使用实际单人配装');
    throw error;
   }
  };
 }})]));
}
