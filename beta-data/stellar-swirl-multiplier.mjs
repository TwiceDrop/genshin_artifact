import {normalizeBuffParameters} from './buff-rule-registry.mjs';
export function stellarSwirlMultiplierDelta({p}) {
 if(p<0)throw Error('BUFF 参数无效：p');
 return p/100-1;
}
export function stellarSwirlMultiplier(input){
 let delta=0,seen=false;
 for(const buff of input.buffs||[]){
  if(buff.lock===true||buff.config?.[buff.name]?.active===false)continue;
  if(buff.name==='StellarSwirlDamageMultiplier'&&!seen){
   seen=true;
   delta+=stellarSwirlMultiplierDelta(normalizeBuffParameters(buff.name,buff.config?.[buff.name]));
  }else if(buff.name==='ExtensionEffect'){
   delta+=buff.config.ExtensionEffect.values.StellarSwirlIndependentBaseMultiplier||0;
  }
 }
 return 1+delta;
}
export function withoutStellarSwirlMultiplier(input){
 return {...input,buffs:(input.buffs||[]).filter(buff=>buff.name!=='StellarSwirlDamageMultiplier').map(buff=>{
  if(buff.name!=='ExtensionEffect')return buff;
  const {StellarSwirlIndependentBaseMultiplier,...values}=buff.config.ExtensionEffect.values;
  return {...buff,config:{ExtensionEffect:{...buff.config.ExtensionEffect,values}}};
 })};
}
