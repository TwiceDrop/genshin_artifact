import { DAMAGE_REACTION_LABELS } from '../algorithms/reaction-labels.mjs'

// The input is a single Bound::describe result or one per available branch.
// Preserve the native breakdown instead of rebuilding legacy input terms.
export function nativeAnalysis(result) {
    const rows = Array.isArray(result) ? result : result.results ?? [result]
    const analysis = { nativeResults: {} }
    for (const row of rows) {
        analysis.element = row.element
        analysis.is_heal = row.kind === 'heal'
        analysis.is_shield = row.kind === 'shield'
        for (const key of Object.keys(DAMAGE_REACTION_LABELS)) {
            if (row[key] == null) continue
            analysis[key] = row[key]
            analysis.nativeResults[key] = row
        }
    }
    return analysis
}

const fields = [
    ['scaling','基础伤害'], ['stat','基础属性'], ['ratio','倍率',true],
    ['coefficient','基础倍率'], ['base_addend','基础伤害加值'], ['fixed','额外伤害'],
    ['flat','固定伤害'], ['bonus','增伤',true], ['base_bonus','基础提升',true],
    ['reaction_bonus','反应增伤',true], ['mastery','元素精通'], ['mastery_bonus','元素精通增伤',true],
    ['multiplier','独立倍率'], ['final_multiplier','独立乘区'], ['elevation','擢升乘区',true],
    ['amplification','增幅反应'], ['critical_rate','暴击率',true], ['critical_damage','暴击伤害',true],
    ['defense','防御乘区'], ['raw_resistance','敌人抗性',true], ['target_resistance','敌人抗性',true],
    ['resistance','抗性乘区'],
]
const stats = [
    ['atk','攻击力'], ['hp','生命值上限'], ['def','防御力'], ['elemental_mastery','元素精通'],
    ['recharge','元素充能效率',true], ['healing_bonus','治疗加成',true],
]

export function nativeDetailRows(result) {
    const breakdown = { ...result.detail?.modifiers, ...result.detail }
    const labels = result.kind === 'heal' ? { scaling:'基础治疗', bonus:'治疗加成' }
        : result.kind === 'shield' ? { scaling:'基础护盾', bonus:'护盾强效' } : {}
    const rows = (source, names) => names.filter(([key]) => Number.isFinite(source?.[key]))
        .map(([key, label, percent]) => ({
            key, label: labels[key] ?? label, value: source[key].toLocaleString('zh-CN', {
                maximumFractionDigits: 4, style: percent ? 'percent' : 'decimal',
            }),
        }))
    return [...rows(breakdown, fields), ...rows(result.panel, stats)]
}
