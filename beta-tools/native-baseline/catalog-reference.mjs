// Public panel comparison fixture for tests/catalog.rs. No player inventory or patches.
import {mkdirSync, writeFileSync} from 'node:fs';
import assert from 'node:assert/strict';
import {api, named, sum} from '../runtime.mjs';
import {chars, fixture, weapon, weapons} from '../interface-audit-7108.mjs';
import {isExpandedWeapon} from '../../beta-data/expanded-weapons.mjs';

const bonus = {atk: 'ATKPercentage', hp: 'HPPercentage', def: 'DEFPercentage', elemental_mastery: 'ElementalMastery',
    critical: 'CriticalRate', critical_damage: 'CriticalDamage', recharge: 'Recharge', healing_bonus: 'HealingBonus',
    bonus_pyro: 'PyroBonus', bonus_cryo: 'CryoBonus', bonus_hydro: 'HydroBonus', bonus_electro: 'ElectroBonus',
    bonus_physical: 'PhysicalBonus', bonus_dendro: 'DendroBonus', bonus_anemo: 'AnemoBonus', bonus_geo: 'GeoBonus'};
const roles = {Sword: 'Kaeya', Claymore: 'Diluc', Polearm: 'Xiangling', Bow: 'Amber', Catalyst: 'Lisa'};
const thresholds = [20, 40, 50, 60, 70, 80];

function* levels(max) {
    for (let level = 1; level <= max; level++) {
        yield {level, ascend: false};
        if (thresholds.includes(level)) yield {level, ascend: true};
    }
}

function bare(name) {
    const {character, weapon, artifact_config, enemy, buffs} = fixture(name);
    return {character, weapon, artifact_config, enemy, buffs, artifacts: []};
}

function secondary(panel, source) {
    const fields = Object.keys(bonus).filter(key => panel[key]?.[source]);
    if (!fields.length) return null;
    assert.equal(fields.length, 1, source + ': ' + fields);
    const [field] = fields;
    const value = panel[field][source];
    const references = {hp: panel.hp['角色基础生命'], def: panel.def['角色基础防御'],
        atk: panel.atk['角色基础攻击'] + panel.atk['武器基础攻击']};
    return [bonus[field], value / (references[field] ?? 1)];
}

function characterRows(name) {
    const input = bare(name);
    return [...levels(100)].map(level => {
        Object.assign(input.character, level);
        const panel = api.CommonInterface.get_attribute(input);
        const base = [panel.hp['角色基础生命'], panel.atk['角色基础攻击'], panel.def['角色基础防御']];
        assert.ok(base.every(Number.isFinite), name + ' ' + level.level);
        return [...base, secondary(panel, '角色副属性')];
    });
}

function weaponRows(name) {
    const input = bare(roles[weapons[name].type]);
    const barePanel = api.CommonInterface.get_attribute(input);
    input.weapon = weapon(name);
    if (name === 'BeyondTheChrysalis') input.weapon.params = {BeyondTheChrysalis: {loyal_rate: 0, rebel_rate: 0, plenty_rate: 0}};
    if (name === 'HymnOfTheMaelstrom') input.weapon.params = {HymnOfTheMaelstrom: {stacks: 0, boosted: false, on_field: true}};
    return [...levels(90)].map(level => {
        Object.assign(input.weapon, level);
        const panel = api.CommonInterface.get_attribute(input);
        let atk = panel.atk['武器基础攻击'];
        let extra = secondary(panel, '武器副词条');
        // Expanded equipment runs on a carrier. An additional 100% ATK reveals
        // the combat base without counting a carrier or the equipped passive.
        if (isExpandedWeapon(input.weapon) || name === 'StarsealedEdict') {
            const plus = api.CommonInterface.get_attribute({...input, buffs: [named('ATKPercentage', {p: 100})]});
            atk = sum(plus.atk) - sum(panel.atk) - panel.atk['角色基础攻击'];
            if (name === 'StarsealedEdict') {
                extra = ['CriticalDamage', sum(panel.critical_damage) - 0.5 - 0.24];
            } else {
                // Compare with the same owner and an unmodified starter
                // weapon, removing permanent R1 ATK and CRIT passives.
                const base = panel.atk['角色基础攻击'] + atk;
                const starterBase = barePanel.atk['角色基础攻击'] + barePanel.atk['武器基础攻击'];
                const permanent = {AngelosHeptades:0.12,TorrentsOfSpring:0.16}[name] ?? 0;
                const changes = [
                    ['ATKPercentage',sum(panel.atk)/base-sum(barePanel.atk)/starterBase-permanent],
                    ...['elemental_mastery','recharge','critical','critical_damage'].map(k=>
                        [bonus[k],sum(panel[k])-sum(barePanel[k])-(k==='critical'&&name==='ReliquaryOfTruth'?0.08:0)]),
                ].filter(([,v])=>Math.abs(v)>1e-8);
                assert.equal(changes.length,1,name+' '+JSON.stringify(changes));
                extra = changes[0];
            }
        } else if (name === 'HymnOfTheMaelstrom') {
            extra = ['HPPercentage', sum(panel.hp) / panel.hp['角色基础生命'] - 1];
        } else if (name === 'BeyondTheChrysalis') {
            extra = ['CriticalDamage', sum(panel.critical_damage) - 0.5];
        } else if (name === 'BreezeborneRefrain') {
            extra = ['CriticalRate', sum(panel.critical) - 0.05];
        }
        assert.ok(Number.isFinite(atk) && (!extra || Number.isFinite(extra[1])), name + ' ' + level.level);
        return [atk, extra];
    });
}

const folder = new URL('../../.cache/test/native-catalog/', import.meta.url);
mkdirSync(folder, {recursive: true});
const characters = Object.fromEntries(Object.keys(chars).map(name => [name, characterRows(name)]));
const arms = Object.fromEntries(Object.keys(weapons).map(name => [name, weaponRows(name)]));
writeFileSync(new URL('reference.json', folder), JSON.stringify({characters, weapons: arms}));
console.log('Reference:', Object.keys(characters).length * 106, 'character and', Object.keys(arms).length * 96, 'weapon rows.');
