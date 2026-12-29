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

// A mean damage has no single set of multipliers. Preserve each native
// breakdown separately instead of attributing the mean to the first roll.
export function meanAnalysis(rolls) {
    const { element, is_heal, is_shield } = rolls[0]
    const result = { element, is_heal, is_shield, rolls }
    for (const key of Object.keys(rolls[0].nativeResults)) {
        result[key] = {}
        for (const field of ['non_critical', 'critical', 'expectation']) {
            result[key][field] = rolls.reduce((sum, roll) => sum + roll[key][field], 0) / rolls.length
        }
    }
    return result
}

export function meanBuild(rows) {
    const failed = rows.find(row => row.error)
    if (failed) return failed
    const attributes = rows[0].attributes.map(({ key, percent }) => {
        const values = rows.map(row => row.attributes.find(stat => stat.key === key)?.value)
        if (values.every(Number.isFinite)) {
            return { key, percent, value: values.reduce((sum, value) => sum + value, 0) / rows.length }
        }
    }).filter(Boolean)
    return { analysis: meanAnalysis(rows.map(row => row.analysis)), attributes, recharge: rows[0].recharge }
}

const fields = [
    ['scaling','基础伤害'], ['stat','基础属性'], ['ratio','倍率',true],
    ['coefficient','基础倍率'], ['base_addend','基础伤害加值'], ['fixed','额外伤害'],
    ['flat','固定伤害'], ['bonus','增伤',true], ['base_bonus','基础提升',true],
    ['reaction_bonus','反应增伤',true], ['mastery','元素精通'], ['mastery_bonus','元素精通增伤',true],
    ['multiplier','独立倍率'], ['final_multiplier','独立乘区'], ['elevation','擢升乘区',true],
    ['incoming_healing_bonus','受治疗加成',true],
    ['amplification','增幅反应'], ['critical_rate','暴击率',true], ['critical_damage','暴击伤害',true],
    ['defense','防御乘区'], ['raw_resistance','敌人抗性',true], ['target_resistance','敌人抗性',true],
    ['resistance','抗性乘区'],
]
const stats = [
    ['atk','攻击力'], ['hp','生命值上限'], ['def','防御力'], ['elemental_mastery','元素精通'],
    ['recharge','元素充能效率',true], ['healing_bonus','治疗加成',true],
]

function detailRows(source, names, labels = {}) {
    return names.filter(([key]) => Number.isFinite(source?.[key]))
        .map(([key, label, percent]) => ({
            key, label: labels[key] ?? label, value: source[key].toLocaleString('zh-CN', {
                maximumFractionDigits: 4, style: percent ? 'percent' : 'decimal',
            }),
        }))
}

export function nativeDetailRows(result) {
    const breakdown = { ...result.detail?.modifiers, ...result.detail }
    const labels = result.kind === 'heal' ? { scaling:'基础治疗', bonus:breakdown.incoming_healing_bonus ? '治疗加成合计' : '治疗加成' }
        : result.kind === 'shield' ? { scaling:'基础护盾', bonus:'护盾强效' } : {}
    return [...detailRows(breakdown, fields, labels), ...detailRows(result.panel, stats)]
}

const reactionFields = [
    ['scaling','基础伤害'], ['coefficient','反应基础系数'], ['baseAddend','基础伤害加值'],
    ['veil','伪秘之帷倍率提升',true], ['baseBonus','基础提升',true], ['base','基础区合计'], ['independent','独立倍率'],
    ['em','元素精通'], ['mastery','元素精通增伤',true], ['bonus','反应增伤',true], ['boost','增伤乘区'],
    ['amplified','加成后本体'], ['flat','固定伤害合计'], ['elevation','擢升乘区'],
    ['finalMultiplier','独立乘区'], ['cr','暴击率',true], ['cd','暴击伤害',true],
    ['observed','本次命中暴击占比',true], ['critMultiplier','暴击期望乘区'], ['res','抗性乘区'],
]

export function reactionDetailRows(preview) {
    return detailRows(preview, reactionFields)
}
