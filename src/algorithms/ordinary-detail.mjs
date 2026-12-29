const titles = {
    atk:'攻击力', atk_ratio:'攻击力倍率', hp:'生命值上限', hp_ratio:'生命值倍率',
    def:'防御力', def_ratio:'防御力倍率', elemental_mastery:'元素精通', em_ratio:'元素精通倍率',
    scaling_extra:'基础伤害加值', base_bonus:'普通独立倍率增量', fixed:'额外伤害',
    fixed_atk_ratio:'额外伤害攻击力倍率', bonus:'伤害加成', final_bonus:'最终独立倍率增量',
    final_multiplier:'最终伤害倍率增量', reaction_base:'反应基础系数', reaction_bonus:'反应增伤', critical:'暴击率', critical_damage:'暴击伤害',
    def_minus:'减防', penetration:'穿防', enemy_resistance:'基础抗性', res_minus:'减抗',
}

export function ordinaryDetailState({detail}, key) {
    const groups = {}
    for (const [stat,title] of Object.entries(titles)) {
        const sources = detail.sources[stat]
        if (!sources || !Object.keys(sources).length) continue
        if (stat === 'atk' && !detail.sources.atk_ratio && !detail.sources.fixed_atk_ratio) continue
        if (stat === 'hp' && !detail.sources.hp_ratio) continue
        if (stat === 'def' && !detail.sources.def_ratio) continue
        if (stat === 'elemental_mastery' && !detail.sources.em_ratio && key === 'normal') continue
        groups[stat] = {title, rows:Object.entries(sources).map(([name,value])=>({name,value,checked:true}))}
    }
    return {key, groups, owner:detail.owner_level, target:detail.target_level}
}

export function ordinaryCalculation({key,groups,owner,target}) {
    const sum = stat => groups[stat]?.rows.reduce((total,row)=>row.checked ? total + Number(row.value) : total,0) ?? 0
    const em = sum('elemental_mastery')
    const scaling = sum('atk') * sum('atk_ratio') + sum('hp') * sum('hp_ratio')
        + sum('def') * sum('def_ratio') + em * sum('em_ratio') + sum('scaling_extra')
    const multiplier = 1 + sum('base_bonus')
    const final_multiplier = (1 + sum('final_bonus')) * (1 + sum('final_multiplier'))
    let fixed = sum('fixed') + sum('atk') * sum('fixed_atk_ratio')
    let amplification = 1
    if (key === 'spread' || key === 'aggravate') {
        fixed += sum('reaction_base') * (1 + 5 * em / (em + 1200) + sum('reaction_bonus'))
    } else if (key === 'melt' || key === 'vaporize') {
        amplification = sum('reaction_base') * (1 + 25 * em / (9 * (em + 1400)) + sum('reaction_bonus'))
    }
    const bonus = sum('bonus')
    const defense = (owner + 100) / (owner + 100 + (target + 100) * (1 - sum('def_minus')) * (1 - sum('penetration')))
    const res = sum('enemy_resistance') - sum('res_minus')
    const resistance = res < 0 ? 1 - res / 2 : res < 0.75 ? 1 - res : 1 / (1 + 4 * res)
    const critical_rate = Math.min(1,Math.max(0,sum('critical')))
    const critical_damage = sum('critical_damage')
    const non_critical = (scaling * multiplier + fixed) * (1 + bonus) * amplification * defense * resistance * final_multiplier
    return {
        detail:{scaling,multiplier,final_multiplier,fixed,bonus,defense,resistance,amplification,critical_rate,critical_damage},
        result:{non_critical,critical:non_critical * (1 + critical_damage),expectation:non_critical * (1 + critical_rate * critical_damage)},
    }
}
