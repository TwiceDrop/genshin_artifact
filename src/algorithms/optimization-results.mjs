export const resultStatLabels = {
 hp:'生命值', atk:'攻击力', def:'防御力', elemental_mastery:'元素精通',
 recharge:'元素充能效率', critical:'暴击率', critical_damage:'暴击伤害',
}
export function formatComputeTime(ms){if(ms===null||ms===undefined||!Number.isFinite(ms))return '估算中';const n=Math.max(0,Math.ceil(ms/1000));return String(Math.floor(n/60)).padStart(2,'0')+':'+String(n%60).padStart(2,'0')}
