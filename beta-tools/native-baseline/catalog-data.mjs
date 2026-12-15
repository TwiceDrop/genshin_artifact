// Build data only from checked-in, declarative tables. The public kernel is
// an independent comparison (catalog-reference.mjs), never a generator input.
import assert from 'node:assert/strict';
import {readFileSync, readdirSync, writeFileSync} from 'node:fs';
import roster from '../../beta-data/roster-attributes.mjs';
import expanded from '../../beta-data/weapons-expanded-runtime.mjs';
import silverLight from '../../beta-data/silver-light-runtime.mjs';
import signatures from '../../beta-data/snezhnaya-signature-weapons.mjs';
import characters from '../../src/assets/_gen_character.js';
import weapons from '../../src/assets/_gen_weapon.js';

const path = file => new URL('../../' + file, import.meta.url);
const read = file => readFileSync(path(file), 'utf8');
const release = JSON.parse(read('beta-data/weapons-release-71.json')).weapons;
const signature = JSON.parse(read('beta-data/weapons-signature-release-71.json')).weapons;
const exactWeapons = new Map([...expanded.weapons, silverLight, ...signatures].map(w => [w.name, w.levels]));
const exactSecondary = new Map([...signature, ...release.filter(w =>
    ['NewBough', 'WintersHeavyHeart', 'BreezeborneRefrain'].includes(w.name))].map(w => [w.name, w.levels]));

const baseFields = ['FIGHT_PROP_BASE_HP', 'FIGHT_PROP_BASE_ATTACK', 'FIGHT_PROP_BASE_DEFENSE'];
const stats = {
    FIGHT_PROP_ATTACK_PERCENT: 'ATKPercentage', FIGHT_PROP_HP_PERCENT: 'HPPercentage',
    FIGHT_PROP_DEFENSE_PERCENT: 'DEFPercentage', FIGHT_PROP_CHARGE_EFFICIENCY: 'Recharge',
    FIGHT_PROP_ELEMENT_MASTERY: 'ElementalMastery', FIGHT_PROP_CRITICAL: 'CriticalRate',
    FIGHT_PROP_CRITICAL_HURT: 'CriticalDamage', FIGHT_PROP_HEAL_ADD: 'HealingBonus',
    FIGHT_PROP_FIRE_ADD_HURT: 'PyroBonus', FIGHT_PROP_WATER_ADD_HURT: 'HydroBonus',
    FIGHT_PROP_WIND_ADD_HURT: 'AnemoBonus', FIGHT_PROP_GRASS_ADD_HURT: 'DendroBonus',
    FIGHT_PROP_ROCK_ADD_HURT: 'GeoBonus', FIGHT_PROP_ICE_ADD_HURT: 'CryoBonus',
    FIGHT_PROP_ELEC_ADD_HURT: 'ElectroBonus', FIGHT_PROP_PHYSICAL_ADD_HURT: 'PhysicalBonus',
};
const limits = [20, 40, 50, 60, 70, 80];
const levels = Array.from({length: 100}, (_, n) => n + 1)
    .flatMap(level => (limits.includes(level) ? [false, true] : [false]).map(ascend => ({level, ascend})))
    .map(({level, ascend}, i) => ({level, ascend, stage: i - level + 1}));
const anchors = levels.filter(({level}) => [1, ...limits, 90, 100].includes(level));
const weaponLevels = levels.slice(0, 96);
const round = (n, scale) => Math.round(n * scale) / scale;

function value(item, field, {level, stage}) {
    const [start, curve] = item.growth[field];
    return start * roster.curves[curve][level - 1] + (item.promotion[field]?.[stage] ?? 0);
}

// Source arrays take priority for legacy integer anchors. Aether and Lumine
// share this base for each element. No effect or formula source is imported.
function characterAnchors() {
    const folder = 'mona_core/src/character/characters/';
    const found = {};
    for (const file of readdirSync(path(folder), {recursive: true})) {
        if (!file.endsWith('.rs')) continue;
        const raw = read(folder + file.replaceAll('\\', '/'));
        const name = /name\s*:\s*CharacterName::(\w+)/.exec(raw)?.[1];
        const columns = ['hp', 'atk', 'def'].map(key => {
            const match = new RegExp('\\b' + key + '\\s*:\\s*\\[([\\s,\\d]+)\\]').exec(raw);
            return match?.[1].split(',').map(x => x.trim()).filter(Boolean).map(Number);
        });
        if (name && columns.every(col => col?.length === 15)) found[name] = columns;
    }
    return found;
}

const old = characterAnchors();
const precise = new Set(['Durin', 'Linnea', 'Prune', 'Lohen', 'Nicole', 'Sandrone', 'Alyosha', 'Odette']);
const preciseLastAtk = new Set(['Beidou', 'Cyno', 'Diona', 'Klee', 'Mona', 'Qiqi', 'Sucrose',
    'Venti', 'Wriothesley', 'YaeMiko', 'YumemizukiMizuki']);
const preciseLastDef = new Set(['Diona', 'Qiqi', 'YaeMiko', 'YumemizukiMizuki']);

// The combat tables have mixed rounding conventions. Keep the per-anchor
// differences explicit, separately from the full-precision roster display.
function characterBase(name, column, position) {
    const point = anchors[position];
    const raw = value(roster.characters[name], baseFields[column], point);
    if (name === 'Odette' && column === 0 && position === 5) return 6713;
    if (name === 'Nefer' && column === 1 && position === 7) return 224;
    if (name === 'Lauma' && column === 1 && position === 2) return 68;
    if (column !== 0) {
        if (name.startsWith('Manekina') || (name === 'Zibai' && position < 13)) return Math.floor(raw);
        if (precise.has(name) || (name === 'Mavuika' && (column === 2 || position < 13))) return round(raw, 100);
        if (point.level === 100 && (column === 1 ? preciseLastAtk : preciseLastDef).has(name)) return round(raw, 100);
    }
    const table = /^(Aether|Lumine)/.test(name) ? old.AetherAnemo : old[name];
    return table ? table[column][position] : Math.round(raw);
}

function ascension(name) {
    const fields = Object.entries(roster.characters[name].promotion).filter(([key]) => !baseFields.includes(key));
    assert.equal(fields.length, 1, name);
    const [[key, stages]] = fields;
    const stat = stats[key];
    assert.ok(stat, name + ' ' + key);
    // Combat values; differences from the roster are documented in growth.md.
    if (name === 'Aino') return ['ATKPercentage', [0, 0, .06, .12, .12, .18, .24]];
    if (name === 'Razor') return ['PhysicalBonus', [0, 0, .75, .15, .15, .225, .3]];
    const scale = name === 'Jahoda' ? 10000 : stat === 'ElementalMastery' ? 1 : 1000;
    return [stat, stages.map(n => round(n, scale))];
}

function families(file) {
    return Object.fromEntries([...read('mona_core/src/weapon/' + file + '.rs')
        .matchAll(/Family::(\w+)\s*=>\s*(\[[^\]]+\])/g)].map(m => [m[1], JSON.parse(m[2])]));
}
const attacks = families('weapon_base_atk');
const secondaries = families('weapon_sub_stat');
const numbers = values => '[' + values.map(n => {
    assert.ok(Number.isFinite(n));
    return Number.isInteger(n) ? n + '.' : n;
}).join(', ') + ']';

function charEntry(name) {
    const {weapon, element} = characters[name];
    const full = name === 'Anastasya' || name === 'Danica';
    const base = baseFields.map((key, column) => full
        ? 'Rows(&' + JSON.stringify(levels.map(p => Math.round(value(roster.characters[name], key, p)))) + ')'
        : 'Anchors(&' + numbers(anchors.map((_, j) => characterBase(name, column, j))) + ')');
    const [stat, stages] = ascension(name);
    return '    ("' + name + '", CharacterData {\n' +
        '        weapon: "' + weapon + '", element: Element::' + element + ',\n' +
        '        base: [\n' + base.map(row => '            ' + row + ',').join('\n') + '\n        ],\n' +
        '        extra: ("' + stat + '", ' + numbers(stages) + '),\n    }),';
}

function exactColumn(rows, name, key) {
    assert.equal(rows.length, 96, name);
    return weaponLevels.map(({level, ascend}, i) => {
        assert.equal(rows[i].level, level, name);
        assert.equal(rows[i].ascend, ascend, name);
        return rows[i][key];
    });
}

const constants = new Map();
const oldOffsets = new Map();
const translated = new Set(expanded.weapons.map(w => w.name));
function curve(label, values, integer = false) {
    const type = integer ? 'u16' : 'f64';
    const array = integer ? JSON.stringify(values) : numbers(values);
    const text = 'const ' + label + ': &[' + type + '; ' + values.length + '] = &' + array + ';';
    if (constants.has(label)) assert.equal(constants.get(label), text);
    constants.set(label, text);
    return label;
}

function weaponEntry(name) {
    const arm = roster.weapons[name];
    const rows = exactWeapons.get(name);
    const key = baseFields[1];
    const max = Math.round(value(arm, key, {level: arm.maxLevel, stage: arm.promotion[key].length - 1}));
    const label = name.toUpperCase();
    const attack = rows ? exactColumn(rows, name, 'attack') : name === 'StarsealedEdict'
        ? weaponLevels.map(p => Math.round(value(arm, key, p))) : null;
    const base = attack ? 'Rows(' + curve('BASE_' + label, attack, true) + ')'
        : 'Anchors(' + curve('BASE_' + max, attacks['ATK' + max]) + ')';
    const sub = Object.keys(arm.growth).filter(field => field !== key);
    assert.ok(sub.length <= 1, name);
    let extra = 'None';
    if (sub.length) {
        const stat = stats[sub[0]];
        assert.ok(stat, name);
        const table = rows ?? exactSecondary.get(name);
        const values = table ? exactColumn(table, name, 'subStat') : name === 'StarsealedEdict'
            ? weaponLevels.map(p => round(value(arm, sub[0], p), 10000)) : null;
        const stem = stat === 'ElementalMastery' ? 'EM' : stat.replace('Percentage', '');
        const family = stem + Math.round(arm.growth[sub[0]][0] * (stem === 'EM' ? 1 : 1000));
        const steps = name === 'SacrificersStaff' ? [1, ...limits, 90].map(level =>
            round(value(arm, sub[0], {level, stage: 0}), 10000)) : secondaries[family];
        // Older characters start at the release family's Lv90 value, then
        // add the expansion's level delta. Keep that offset out of the rows.
        if (translated.has(name)) {
            const delta = round(steps.at(-1) - values.at(-1), 10000);
            if (delta) oldOffsets.set(name, delta);
        }
        const series = values ? 'Secondary::Rows(' + curve('SUB_' + label, values) + ')'
            : 'Secondary::Steps(' + curve('SUB_' + family.toUpperCase(), steps) + ')';
        extra = 'Some(("' + stat + '", ' + series + '))';
    }
    return '    ("' + name + '", WeaponData { kind: "' + weapons[name].type + '", attack: ' + base + ', extra: ' + extra + ' }),';
}

const chars = Object.keys(characters).sort().map(charEntry);
const arms = Object.keys(weapons).sort().map(weaponEntry);
const result = [
    '// Generated from local data by beta-tools/native-baseline/catalog-data.mjs.',
    'use super::{CharacterData, Element, Growth::{Anchors, Rows}, Secondary, WeaponData};',
    '', '#[rustfmt::skip]', 'pub(super) static CHARACTERS: &[(&str, CharacterData)] = &[', ...chars, '];', '',
    ...constants.values(), '', '#[rustfmt::skip]', 'pub(super) static WEAPONS: &[(&str, WeaponData)] = &[', ...arms, '];', '',
    '#[rustfmt::skip]', 'pub(super) fn published_secondary_offset(name: &str) -> f64 {', '    match name {',
    ...[...oldOffsets].map(([name,d]) => '        "' + name + '" => ' + d + ','), '        _ => 0.,', '    }', '}', '',
].join('\n');
const output = path('native-kernel/src/catalog/tables.rs');
if (process.argv.includes('--write')) writeFileSync(output, result);
else assert.equal(readFileSync(output, 'utf8'), result, 'native growth tables are out of date');
console.log('Native catalog:', chars.length, 'characters,', arms.length, 'weapons.');
