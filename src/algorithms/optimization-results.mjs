export const resultStatLabels = {
 hp:'生命值', atk:'攻击力', def:'防御力', elemental_mastery:'元素精通',
 recharge:'元素充能效率', critical:'暴击率', critical_damage:'暴击伤害',
}
function formatClock(seconds) {
    return String(Math.floor(seconds / 60)).padStart(2, '0') + ':' + String(seconds % 60).padStart(2, '0')
}

export function formatComputeTime(ms) {
    if (!Number.isFinite(ms)) return '估算中'
    return formatClock(Math.max(0, Math.ceil(ms / 1000)))
}

export function formatElapsedTime(ms) {
    const elapsed = Math.max(0, Math.round(ms))
    return formatClock(Math.floor(elapsed / 1000)) + '.' + String(elapsed % 1000).padStart(3, '0')
}
