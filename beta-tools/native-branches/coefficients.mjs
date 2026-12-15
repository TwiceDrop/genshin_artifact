// Recover the numeric talent tables from the public composition (issue 01).
// No optimizer scores or evaluated damage totals feed the Rust implementation.
// Run with --write to refresh. By default this checks the tracked tables.
import assert from 'node:assert/strict'
import {readFileSync, writeFileSync} from 'node:fs'
import {api, data} from '../runtime.mjs'
import {fixture} from '../interface-audit-7108.mjs'
import {effect} from '../../beta-data/team-engine/rule-utils.mjs'
import {LUMINE_CHARGED_SECOND} from '../../beta-data/traveler-model.mjs'

const url = new URL('../../native-kernel/src/branches/tables.rs', import.meta.url)
const sum = values => Object.values(values).reduce((a, b) => a + b, 0)
const asRust = n => {
    assert.ok(Number.isFinite(n))
    return Number.isInteger(n) ? n + '.0' : String(n)
}
const range = (a,b) => Array.from({length:b-a+1}, (_,i) => a+i)
const attackRows = {
    // Each group selects the zero-based character skill1, skill2 or skill3.
    Ifa: [range(0,6),[7],[9,10]],
    YumemizukiMizuki: [range(0,6),[7,8,9,16],[10,11]],
    Lauma: [range(0,6),[7,8],[]],
    Sandrone: [[0,1,2,3,4,6,7,8,9,16],[10],[12,13]],
    Odette: [range(0,9),[10,11,14,17],[20,21]],
    AetherCryo: [[...range(0,9),15,16],[10,11],[12]],
    LumineCryo: [[...range(0,9),15,16],[10,11],[12]],
    Qiqi: [range(0,11),[12,15,16],[17]],
    YaeMiko: [range(0,6),[7,8,9,10,13,15],[11,12]],
    Mitya: [range(0,7),[9,10,11],[14]],
}

function setup(name) {
    const x = fixture(name)
    x.artifacts = []
    x.character.constellation = 6
    if (name==='Mitya') x.character.constellation=0
    if (['AetherCryo','LumineCryo'].includes(name)) {
        x.character.params[name].radiance_mode = 0
        x.character.params[name].cold_glow_stacks = 0
        x.skill.config[name].e_infusion = false
    }
    return x
}

function coefficient(x, index, talent, field) {
    x.skill.index = index
    const values = []
    for (let level=0; level<15; level++) {
        x.character[talent] = level
        const result = api.CalculatorInterface.get_damage_analysis(x, null)
        const columns = Object.values(result[field])
        assert.ok(columns.length <= 1, [x.character.name,index,talent,field].join(' '))
        values.push(sum(result[field]))
    }
    x.character[talent] = 9
    return values
}

const bonuses = ['BonusOther','BonusNormalAttack','BonusChargedAttack','BonusPlungingAttack','BonusElementalSkill','BonusElementalBurst']
const probe = effect('category',Object.fromEntries(bonuses.slice(1).map((key,i)=>[key,(i+1)/100])))
const lines = [
    '//! Numeric attack ratios and skill IDs. See beta-tools/native-branches/coefficients.mjs.',
    'use super::ordinary::{Row, Talent::*};',
    'use crate::{panel::Stat::*, timeline::Element::*};',
    '',
    '#[rustfmt::skip]',
    'pub(super) fn ordinary(role: &str) -> &\'static [Row] {',
    '    match role {',
]
for (const [name,groups] of Object.entries(attackRows)) {
    const x = setup(name)
    lines.push('        "' + name + '" => &[')
    for (const [i,group] of groups.entries()) for (const index of group) {
        const token = data.skillNames[name][index]
        if (name==='Mitya') x.character.params.Mitya.core_mode=index===11?1:2
        const field = 'skill'+(i+1)
        // The old Lumine adapter writes the ordinary Ice Condensation
        // correction into a missing label. Its total is finite, its ratio
        // detail includes NaN. Read the verified female table directly.
        const lumineSecond=name==='LumineCryo' && index===16
        const ratios = lumineSecond ? LUMINE_CHARGED_SECOND : coefficient(x,index,field,'atk_ratio')
        x.skill.index=index
        const natural = api.CalculatorInterface.get_damage_analysis(x,null)
        const typed = api.CalculatorInterface.get_damage_analysis({...x,buffs:[probe]},null)
        const tag = Math.round((sum(typed.bonus)-sum(natural.bonus))*100)
        assert.ok(bonuses[tag],name+'.'+token)
        if (lumineSecond) assert.ok(Math.abs(natural.normal.non_critical-sum(natural.atk)*(ratios[9]+1.4)*0.45)<1e-9)
        else assert.equal(ratios[9],sum(natural.atk_ratio))
        assert.ok(natural.normal.expectation>0,name+'.'+token)
        const table = ratios.every(v=>v===ratios[0]) ? asRust(ratios[0])+'; 15' : ratios.map(asRust).join(', ')
        const skill = ['Normal','Skill','Burst'][i]
        lines.push('            Row('+[index,JSON.stringify(token),natural.element,bonuses[tag],skill,'['+table+']'].join(', ')+'),')
    }
    lines.push('        ],')
}
lines.push('        _ => &[],','    }','}','')

// Rows not present in the historical Rust skill catalog.
const extras = [
    ['IFA_E','Ifa',8,'skill2','em_ratio'],
    ['IFA_FIXED','Ifa',8,'skill2','extra_damage'],
    ['MIZUKI_Q','YumemizukiMizuki',12,'skill3','em_ratio'],
    ['MIZUKI_FIXED','YumemizukiMizuki',12,'skill3','extra_damage'],
    ['HOLD','Lauma',9,'skill2','direct_moonbloom_ratio'],
    ['CODA_CONDUCT','Odette',12,'skill2','direct_stellarconduct_ratio'],
    ['CODA_SWIRL','Odette',13,'skill2','direct_stellarswirl_ratio'],
    ['PLUME_CONDUCT','Odette',15,'skill2','direct_stellarconduct_ratio'],
    ['PLUME_SWIRL','Odette',16,'skill2','direct_stellarswirl_ratio'],
    ['WING_CONDUCT','Odette',18,'skill2','direct_stellarconduct_ratio'],
    ['WING_SWIRL','Odette',19,'skill2','direct_stellarswirl_ratio'],
    ['JAVELIN_CONDUCT','AetherCryo',13,'skill3','direct_stellarconduct_ratio'],
    ['JAVELIN_SWIRL','AetherCryo',14,'skill3','direct_stellarswirl_ratio'],
    ['QIQI_ON_HIT','Qiqi',13,'skill2','atk_ratio'],
    ['QIQI_ON_HIT_FIXED','Qiqi',13,'skill2','extra_damage'],
    ['QIQI_PERIODIC','Qiqi',14,'skill2','atk_ratio'],
    ['QIQI_PERIODIC_FIXED','Qiqi',14,'skill2','extra_damage'],
    ['QIQI_Q','Qiqi',18,'skill3','atk_ratio'],
    ['QIQI_Q_FIXED','Qiqi',18,'skill3','extra_damage'],
    ['QIQI_STELLAR','Qiqi',19,'skill3','direct_stellarconduct_ratio'],
]
for (const [key,role,index,talent,kind] of extras) {
    const ratios = coefficient(setup(role),index,talent,kind)
    if (role==='AetherCryo') assert.deepEqual(ratios,coefficient(setup('LumineCryo'),index,talent,kind))
    lines.push('#[rustfmt::skip]','pub(super) const '+key+': [f64; 15] = ['+ratios.map(asRust).join(', ')+'];')
}
const sandrone = JSON.parse(readFileSync(new URL('../../beta-data/sandrone-stellar-skills.json',import.meta.url)))
const mitya = JSON.parse(readFileSync(new URL('../../beta-data/mitya-v4.json',import.meta.url)))
for (const [name,talent,key,index,mode] of [
    ['GRADIENT',0,9,8,2],['OVERFLOW',1,3,12,1],['DETONATION',1,4,13,1],['MITYA_BURST_EM',2,1,14,2]
]) {
    const x=setup('Mitya')
    x.character.params.Mitya.core_mode=mode
    x.character.params.Mitya.beacons=1
    const ratios=mitya.talents[talent].levels.map(row=>row.parameters[key])
    assert.deepEqual(coefficient(x,index,'skill'+(talent+1),'em_ratio'),ratios)
    lines.push('#[rustfmt::skip]','pub(super) const '+name+': [f64; 15] = ['+ratios.map(asRust).join(', ')+'];')
}
for (const [label,key,left,right,talent] of [['RAY','charged',5,18,'skill1'],['PRISM','skill',11,19,'skill2'],['BEAM','burst',14,20,'skill3']]) {
    const x = setup('Sandrone')
    const conduct = coefficient(x,left,talent,'direct_stellarconduct_ratio')
    const swirl = coefficient(x,right,talent,'direct_stellarswirl_ratio')
    assert.deepEqual(swirl,sandrone[key])
    const scalar = {charged:5,skill:1,burst:2}[key]
    const source = sandrone.parameters[key].levels.map(row=>row.parameters[scalar])
    // The published Conduct burst rounds to four places. Retain the existing
    // contract pending a decision on the six-place reference values.
    assert.deepEqual(conduct,source.map(v=>key==='burst'?Number(v.toFixed(4)):v))
    const pairs=swirl.map((v,i)=>'('+asRust(conduct[i])+', '+asRust(v)+')')
    lines.push('#[rustfmt::skip]','pub(super) const '+label+': [(f64,f64); 15] = ['+pairs.join(', ')+'];')
}
const output = lines.join('\n')+'\n'
if (process.argv.includes('--write')) writeFileSync(url,output)
else assert.equal(readFileSync(url,'utf8').replaceAll('\r\n','\n'),output)
console.log('Checked talent data for '+Object.keys(attackRows).length+' characters.')
