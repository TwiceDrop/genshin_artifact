import {createTeamNumericRules, scalarMath} from '../../beta-data/team-dps-numeric-rules.mjs'
import {rankedReactionDamage} from '../../beta-data/team-engine/ranked-reaction-damage.mjs'

const rules = createTeamNumericRules()
const families = {
    direct_moonelectro: {name: '月感电', coefficient: 3, stat: 'atk', element: 'electro'},
    direct_moonbloom: {name: '月绽放', coefficient: 1, stat: 'em', element: 'dendro'},
    direct_mooncrystallize: {name: '月结晶', coefficient: 1.6, stat: 'def', element: 'geo'},
}
const statNames = {atk: '攻击力', hp: '生命值', def: '防御力', em: '元素精通'}

export function lunarDetailState(a, key, characterName, enemy) {
    const native = a.nativeResults?.[key]?.detail
    if (native?.sources) {
        const sources = native.sources
        const suffix = key.slice('direct_'.length)
        a = {
            ...a, ...sources, em: sources.elemental_mastery,
            [key + '_ratio']: {'技能倍率': native.ratio},
        }
        function addSkill(id, value, label = '技能') {
            if (value) a[id] = {...a[id], [label]: value}
        }
        if (native.c1_ratio) a.direct_moonbloom_ratio['奈芙尔·一命'] = native.c1_ratio
        if (native.veil) a.moonbloom_veil_compose = {'伪秘之帷': native.veil}
        if (native.prayer_ratio) a.direct_moonbloom_extra_em_ratio = {'菈乌玛·苍色祷歌': native.prayer_ratio}
        addSkill(key + '_extra_fixed', native.skill_flat, characterName === 'Columbina' ? '哥伦比娅·四命' : '技能')
        addSkill(key + '_compose', native.skill_bonus)
        addSkill('elevate_' + suffix + '_compose', native.skill_elevation)
        addSkill('critical', native.skill_cr)
        addSkill('critical_damage', native.skill_cd)
        enemy = {[families[key].element + '_res']: native.enemy_resistance}
    }
    const harmony = key === 'normal' && a.damage_kind === 'lunarCrystallize'
    const direct = harmony ? 'direct_mooncrystallize' : key
    const family = families[direct]
    if (!family || !a[key]) return null
    const event = a.lunar_event
    const suffix = direct.slice('direct_'.length)
    const bloom = suffix === 'moonbloom'
    const stat = event?.stat ?? (characterName === 'Columbina' ? 'hp' : family.stat)
    const groups = {}
    function add(id, title, sources) {
        groups[id] = {title, rows: Object.entries(sources ?? {}).map(([name, value]) => ({name, value, original: value, checked: true}))}
    }
    if (!harmony) {
        add('scaling', statNames[stat], a[stat])
        add('ratio', '技能倍率', a[direct + '_ratio'])
    } else if (event) add('level', '等级基础值', {'等级基础值': event.level})
    add('coefficient', '反应基础系数', {'基础系数': family.coefficient})
    add('baseFlat', family.name + '基础伤害加值', a[suffix + '_base_damage'])
    if (bloom) add('veil', '伪秘之帷倍率提升', a.moonbloom_veil_compose)
    add('baseBonus', family.name + '基础伤害提升', a[suffix + '_base_compose'])
    const {精通: masteryBonus, ...bonusSources} = a[direct + '_compose'] ?? {}
    const usesMastery = !!native?.sources || masteryBonus !== undefined
    if (usesMastery && (stat !== 'em' || harmony)) add('em', '元素精通', a.em)
    add('bonus', family.name + '增伤', bonusSources)
    add('commonBonus', '月曜反应增伤', a.enhance_moon_reaction_compose)
    add('independent', '月曜反应独立倍率增量', a.moon_reaction_damage_multiplier)
    add('flat', family.name + '额外固定伤害', harmony ? undefined : a[direct + '_extra_fixed'])
    add('commonFlat', family.name + '反应固定伤害', a[suffix + '_extra_fixed'])
    for (const extra of ['em','def']) {
        const ratio = a[direct + '_extra_' + extra + '_ratio']
        if (!harmony && ratio && Object.keys(ratio).length) {
            add(extra + 'Ratio', '额外' + statNames[extra] + '倍率', ratio)
            if (stat !== extra) add(extra, statNames[extra], a[extra])
        }
    }
    add('critical', '暴击率', a.critical)
    add('criticalDamage', '暴击伤害', a.critical_damage)
    add('familyCritical', family.name + '暴击率', a['critical_' + suffix])
    add('familyCriticalDamage', family.name + '暴击伤害', bloom ? a.critical_damage_moonbloom : a[direct + '_critical_damage'])
    add('moonCritical', '月曜反应暴击率', a.critical_moon_reaction)
    add('moonCriticalDamage', '月曜反应暴击伤害', a.critical_damage_moon_reaction)
    add('resistance', '敌人基础抗性', {'基础抗性': enemy[family.element + '_res']})
    add('resMinus', '减抗', a.res_minus)
    add('elevation', family.name + '擢升', a['elevate_' + suffix + '_compose'])
    add('commonElevation', '月曜反应伤害擢升', a.elevate_moon_reaction_compose)
    add('finalMultiplier', '最终伤害倍率增量', native?.sources?.final_multiplier)
    const state = {groups, harmony, masteryBonus, usesMastery, stat, name: family.name, result: a.team_hit ? a.normal : a[key], event, targets: event?.targets ?? a.target_count ?? 1,
        archivedHarmony: harmony && !event}
    if (harmony && event) {
        const {roll} = lunarTerms(state)
        state.originalRolls = event.cases.map(scenario => roll(scenario.flat[event.member]))
    }
    return state
}

function lunarTerms(state) {
    const sum = id => state.groups[id]?.rows.reduce((total, row) => total + (row.checked ? row.value : 0), 0) ?? 0
    const scaling = state.harmony ? sum('level') : sum('scaling') * sum('ratio')
    const coefficient = sum('coefficient'), baseAddend = sum('baseFlat')
    const veil = sum('veil'), baseBonus = sum('baseBonus')
    const base = (scaling * coefficient + baseAddend) * (1 + veil) * (1 + baseBonus)
    const em = sum(state.stat === 'em' && !state.harmony ? 'scaling' : 'em')
    const mastery = state.usesMastery ? 6 * em / (em + 2000) : 0
    const personal = sum('bonus'), common = sum('commonBonus')
    const boost = 1 + mastery + personal + common
    const independent = 1 + sum('independent')
    const amplified = base * boost * independent
    const flat = sum('flat') + sum('commonFlat') + sum('emRatio') * sum(state.groups.em ? 'em' : 'scaling')
        + sum('defRatio') * sum(state.groups.def ? 'def' : 'scaling')
    const res = rules.resistance(sum('resistance') - sum('resMinus'))
    const elevation = 1 + sum('elevation') + sum('commonElevation')
    const cr = Math.min(1, Math.max(0, sum('critical') + sum('familyCritical') + sum('moonCritical')))
    const cd = sum('criticalDamage') + sum('familyCriticalDamage') + sum('moonCriticalDamage')
    const finalMultiplier = 1 + sum('finalMultiplier')
    const roll = extra => rules.damage((amplified + flat + extra) * elevation * finalMultiplier, 0, 1, res, state.targets, cr, cd)
    const observed = state.event?.observedCritical
    return {
        scaling, coefficient, baseAddend, baseBonus, base, independent, boost, amplified, flat,
        veil: state.groups.veil?.rows.length ? veil : undefined,
        em: state.usesMastery ? em : undefined, mastery, bonus: personal + common,
        res, elevation, finalMultiplier, cr, cd, observed, roll,
        // Ranked moon shards use each participant's roll, not one expected multiplier.
        critMultiplier: state.harmony ? undefined : 1 + (observed ?? cr) * cd,
    }
}

export function lunarCalculation(state) {
    // Archived ranked events contain the final contribution but not the other members' rolls.
    if (state.archivedHarmony) return {result: state.result}
    const {roll, ...stages} = lunarTerms(state)
    const {cr, observed} = stages
    if (!state.harmony) {
        const recomposed = roll(0)
        if (observed !== undefined) recomposed.expectation = (1 - observed) * recomposed.non_critical + observed * recomposed.critical
        const edited = Object.values(state.groups).some(group => group.rows.some(row => !row.checked || row.value !== row.original))
        return {...stages, recomposed, result: edited ? recomposed : state.result}
    }
    const result = {non_critical: 0, critical: 0, expectation: 0}
    const {member, cases} = state.event
    const contributions = cases.map((scenario, i) => {
        const original = state.originalRolls[i]
        const captured = scenario.rolls[member]
        const edited = roll(scenario.flat[member])
        // Even one ULP can flip the rank of equal contributions. Preserve the engine's exact
        // captured rolls for unaffected lanes when editing an individual source or crit rate.
        const own = {
            non_critical: edited.non_critical === original.non_critical ? captured.non_critical : edited.non_critical,
            critical: edited.critical === original.critical ? captured.critical : edited.critical,
            expectation: edited.expectation,
        }
        const rolls = scenario.rolls.map((other, i) => i === member ? {...own, cr} : other)
        const all = rankedReactionDamage(rolls, scalarMath)
        const ranked = all[member]
        for (const field of Object.keys(result)) result[field] += ranked[field] * scenario.weight
        return {weight: scenario.weight, flat: scenario.flat[member], own, ranked,
            members: rolls.map((row, i) => ({...row, role: scenario.rolls[i].role, ranked: all[i]}))}
    })
    return {...stages, contributions, result}
}
