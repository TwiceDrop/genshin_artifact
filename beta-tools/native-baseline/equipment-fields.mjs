// Public equipment parameter names and explicit-object defaults only.
// A missing artifact_config uses separate combat defaults, see sets.rs.
import assert from 'node:assert/strict';
import {readFileSync,writeFileSync} from 'node:fs';
import sets from '../../src/assets/_gen_artifact.js';
import weapons from '../../src/assets/_gen_weapon.js';
import roster from '../../beta-data/roster-attributes.mjs';

const field = p => {
    if (p.type === 'element4') return 'One(Element::' + p.default + ')';
    if (p.type === 'element8multi') {assert.deepEqual(p.default, []); return 'Many';}
    if (p.type === 'bool') return 'Flag(' + p.default + ')';
    assert.ok(Number.isFinite(p.default));
    return 'Number(' + (Number.isInteger(p.default) ? p.default + '.' : p.default) + ')';
};
const rows = [];
for (const set of Object.values(sets)) {
    const fields = [...(set.config2 ?? []), ...(set.config4 ?? [])];
    const key = 'config' + set.name2.replace(/[A-Z]/g, c => '_' + c.toLowerCase());
    const values = fields.map(p => '("' + p.name + '", ' + field(p) + ')');
    rows.push('    ("' + set.name2 + '", "' + key + '", &[' + values.join(', ') + ']),');
}
const shapes = new Map();
for (const [name, item] of Object.entries(weapons)) {
    const fields = JSON.stringify((item.configs ?? []).map(c=>c.name));
    const group = shapes.get(fields) ?? [];
    group.push('"' + name + '"');
    shapes.set(fields, group);
}
const groups = [...shapes].map(([fields, names]) => '        ' + names.join(' | ') + ' => &' + fields + ',');
const stats = {ATTACK_PERCENT:'ATKPercentage', SHIELD_COST_MINUS_RATIO:'ShieldStrength', CRITICAL:'CriticalRate',
    ADD_HURT:'BonusBase', HP_PERCENT:'HPPercentage', DEFENSE_PERCENT:'DEFPercentage', CRITICAL_HURT:'CriticalDamage',
    HEAL_ADD:'HealingBonus', ELEMENT_MASTERY:'ElementalMastery', CHARGE_EFFICIENCY:'Recharge'};
const passive=[];
for (const name of Object.keys(weapons).sort()) {
    const levels=roster.weapons[name].passive;
    if (!levels?.length || !Object.keys(levels[0]).length) continue;
    assert.equal(levels.length,5,name);
    const [key]=Object.keys(levels[0]);
    const stat=stats[key.slice('FIGHT_PROP_'.length)];
    assert.ok(stat,name);
    const values=levels.map(row=>{
        assert.deepEqual(Object.keys(row),[key]);
        return Number.isInteger(row[key]) ? row[key]+'.' : row[key];
    });
    passive.push('        "' + name + '" => (' + stat + ', [' + values.join(', ') + ']),');
}
const output = [
    '// Generated from local metadata and roster-attributes.mjs by beta-tools/native-baseline/equipment-fields.mjs.',
    'use crate::{timeline::Element,panel::Stat::{self,*}};', 'use super::sets::{Field::*, SetSpec};', '',
    '#[rustfmt::skip]', 'pub(super) const SETS: &[SetSpec] = &[', ...rows.sort(), '];', '',
    '#[rustfmt::skip]', "pub(super) fn weapon_fields(name: &str) -> Option<&'static [&'static str]> {",
    '    Some(match name {', ...groups, '        _ => return None,', '    })', '}', '',
    '#[rustfmt::skip]', 'pub(super) fn permanent(name: &str) -> Option<(Stat,[f64;5])> {',
    '    Some(match name {', ...passive, '        _ => return None,', '    })', '}', '',
].join('\n');
const file = new URL('../../native-kernel/src/equipment/fields.rs',import.meta.url);
if (process.argv.includes('--write')) writeFileSync(file,output);
else assert.equal(readFileSync(file,'utf8'),output);
console.log('Equipment fields:', rows.length, 'sets,', Object.keys(weapons).length, 'weapons.');
