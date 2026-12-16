// Five-star roll values follow src/constants/artifact.ts (the calculator's convention).
export const STATS = [
    { key: 'CriticalRate', label: '暴击率', panel: 'critical', rolls: [.027, .031, .035, .039], percent: true },
    { key: 'CriticalDamage', label: '暴击伤害', panel: 'critical_damage', rolls: [.054, .062, .070, .078], percent: true },
    { key: 'ATKPercentage', label: '攻击力%', panel: 'atk', rolls: [.041, .047, .053, .058], percent: true },
    { key: 'ElementalMastery', label: '元素精通', panel: 'elemental_mastery', rolls: [16, 19, 21, 23] },
    { key: 'HPPercentage', label: '生命值%', panel: 'hp', rolls: [.041, .047, .053, .058], percent: true },
    { key: 'DEFPercentage', label: '防御力%', panel: 'def', rolls: [.051, .058, .066, .073], percent: true },
    { key: 'Recharge', label: '元素充能效率', panel: 'recharge', rolls: [.045, .052, .058, .065], percent: true },
    { key: 'ATKFixed', label: '固定攻击力', panel: 'atk', rolls: [14, 16, 18, 19] },
    { key: 'HPFixed', label: '固定生命值', panel: 'hp', rolls: [209, 239, 269, 299] },
    { key: 'DEFFixed', label: '固定防御力', panel: 'def', rolls: [16, 19, 21, 23] },
]

export function rollValue(stat, tier) {
    if (tier === 'max') return stat.rolls[3]
    if (tier === 'average') return stat.rolls.reduce((a, b) => a + b, 0) / 4
    throw new Error('未知词条档位')
}

export function combinationCount(maxRolls, statCount) {
    let count = 1
    for (let i = 1; i <= statCount; i++) count = count * (maxRolls + i) / i
    return Math.round(count)
}
