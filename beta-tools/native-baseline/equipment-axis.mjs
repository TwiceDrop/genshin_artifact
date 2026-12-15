// Synthetic only. A single compiled native axis receives the same sequence
// of sets and IDs as the released combination kernel, including a repeat of
// the unmodified build after the last swap.
import assert from 'node:assert/strict';
import {execFileSync} from 'node:child_process';
import {fileURLToPath} from 'node:url';
import {resolve} from 'node:path';
import {api} from '../runtime.mjs';
import {fixture, sets, weapon} from '../interface-audit-7108.mjs';
import {syntheticBatch} from '../native-joint.mjs';
import {changeTeamConstellation} from '../../beta-data/team-dps-character-rules.mjs';
import {createTeamDpsEvaluator} from '../../beta-data/team-dps-evaluator.mjs';

const groups = {
    lunar: [
        [0, 'HuskOfOpulentDreams', 'RealmMirrorNight', 'ADayCarvedFromRisingWinds', 'NighttimeWhispersInTheEchoingWoods', 'ShimenawasReminiscence', 'NymphsDream', 'MartialArtist'],
        [1, 'SpinMoonSerenade', 'AubadeOfMorningstarAndMoon', 'Instructor', 'ScrollOfTheHeroOfCinderCity', 'GildedDreams', 'NoblesseOblige', 'MaidenBeloved'],
        [2, 'TenacityOfTheMillelith', 'GoldenTroupe', 'PaleFlame'],
        [0, 'ArchaicPetra', 'RetracingBolide', 'HeavensGift', 'ObsidianCodex'],
    ],
    'freeze-song': [
        [0, 'BlizzardStrayer', 'MarechausseeHunter', 'FinaleOfTheDeepGalleries', 'HeartOfDepth', 'DesertPavilionChronicle', 'VermillionHereafter', 'EchoesOfAnOffering', 'EpochalAdvent'],
        [1, 'GoldenTroupe', 'TenacityOfTheMillelith', 'NoblesseOblige', 'UnfinishedReverie'],
        [2, 'TravelingDoctor', 'MaidenBeloved', 'SongOfDaysPast', 'OceanHuedClam'],
        [0, 'Berserker', 'BloodstainedChivalry', 'GladiatorsFinale', 'LongNightsOath', 'FragmentOfHarmonicWhimsy'],
        [1, 'VourukashasGlow', 'EmblemOfSeveredFate', 'Gambler'],
    ],
    'stellar-swirl': [
        [0, 'ViridescentVenerer', 'ScarletProof', 'HeartOfTheFurnace', 'EpochalAdvent'],
    ],
    'stellar-beacon': [
        [0, 'DisenchantmentInDeepShadow', 'Thundersoother', 'HeartOfTheFurnace', 'GildedDreams'],
        [0, 'ThunderingFury', 'WanderersTroupe', 'FlowerOfParadiseLost', 'DeepwoodMemories'],
    ],
};

// Include static, disabled and one-slot sets as negative controls too.
// Synthetic four-piece inputs do not imply those drops are obtainable.
const assigned = new Set(Object.values(groups).flat().flatMap(([, ...names]) => names));
const controls = Object.values(sets).map(set=>set.name2).filter(name=>!assigned.has(name));
groups['freeze-song'].push([0, ...controls]);

const wearsViridescent = items => items.filter(a => a.set_name === 'ViridescentVenerer').length >= 4;

// The original ABI already exposes the four-piece +20%. The extension's
// stellar_detail omits it. Restore that term only in the independent replay,
// before the old evaluator ranks contributors and weights critical outcomes.
const calculator = Object.create(api.CalculatorInterface);
calculator.get_damage_analysis = (input, element) => {
    const damage = api.CalculatorInterface.get_damage_analysis(input, element);
    const detail = damage.stellar_detail;
    if (!detail || (detail.element !== 'Anemo' && damage.damage_scope !== 'direct_stellarswirl')
        || !wearsViridescent(input.artifacts)) return damage;
    if (Object.hasOwn(detail.bonus, '翠绿之影4')) {
        assert.equal(detail.bonus['翠绿之影4'], 0.2);
        return damage;
    }
    return {...damage, stellar_detail:{...detail, bonus:{...detail.bonus, '翠绿之影4':0.2}}};
};

export function reference(team) {
    const profiles = team.profiles.map(p => {
        const row = fixture(p.character.name);
        changeTeamConstellation(row.character, p.character.constellation);
        row.weapon = structuredClone(p.weapon);
        row.artifacts = structuredClone(p.artifacts);
        return row;
    });
    const {rotation, profiles:ignored, ...options} = team;
    const team_dps = {axis: structuredClone(rotation.axis), enemy_count: rotation.freezable.length,
        damage_scope: 'all', enemy: team.profiles[0].enemy, ...options};
    const input = {single_interfaces:profiles, team_dps};
    const original = createTeamDpsEvaluator(api, input);
    let corrected;
    return {...original, evaluate(gear, trace) {
        const legacy = original.evaluate(gear, trace);
        if (!gear.some(wearsViridescent)) return legacy;
        corrected ??= createTeamDpsEvaluator({...api, CalculatorInterface:calculator}, input);
        return {...corrected.evaluate(gear, trace), legacy};
    }};
}

export function execute(executable, request) {
    return JSON.parse(execFileSync(executable, [], {input:JSON.stringify(request), encoding:'utf8', maxBuffer:128 * 1024 * 1024}));
}

export function setRows(team, name) {
    const out = [{label:'Empty', gear:team.profiles.map(p=>p.artifacts)}];
    let next = 1000;
    for (const [role,...names] of groups[name]) {
        for (const set of names) {
            const gear = structuredClone(out[0].gear);
            for (const item of gear[role].slice(0,4)) {
                item.set_name = set;
                item.id = next++;
            }
            out.push({label:role + '/' + set, gear});
        }
    }
    out.push(out[0]);
    return out;
}

export function compare(executable, name, options = {}) {
    const {team} = syntheticBatch(name, 1);
    let rows;
    if (options.weapons) {
        for (const [i,id] of Object.entries(options.weapons)) team.profiles[i].weapon = weapon(id);
        rows = [{label:JSON.stringify(options.weapons), gear:team.profiles.map(p=>p.artifacts)}];
    } else {
        rows = setRows(team,name);
    }
    Object.assign(team, options.settings);
    const inventory = [...new Map(rows.flatMap(row=>row.gear.flat().map(a=>[a.id,a]))).values()];
    const candidates = rows.map(row=>row.gear.map(items=>items.map(a=>a.id)));
    const result = execute(executable, {operation:'joint_batch', team, inventory, candidates, verify:true, detail:!!options.detail});
    assert.equal(result.verified, rows.length);
    assert.equal(result.complete, true);
    if (!options.weapons) assert.deepEqual(result.rows.at(-1),result.rows[0]);
    const legacy = reference(team);
    const failures = [];
    const viridescent = [];
    let max = 0;
    for (const [i,row] of rows.entries()) {
        const old = legacy.evaluate(row.gear, !!options.detail);
        const current = result.rows[i];
        if (old.legacy) {
            viridescent.push({label:row.label, legacy:old.legacy.expectation, expected:old.expectation,
                restored:old.expectation - old.legacy.expectation, native:current.damage});
        }
        for (const [r, {expectation}] of old.character_damage.entries()) {
            const error = current.contributions[r] - expectation;
            if (Math.abs(error) > 1e-8 * Math.max(1, Math.abs(expectation))) {
                failures.push([row.label, r, error]);
            } else {
                max = Math.max(max, Math.abs(error));
            }
        }
        if (options.onResult) options.onResult(row.label, old, current);
    }
    return {name, rows:rows.length, max, failures, ...(viridescent.length ? {viridescent} : {})};
}

if (process.argv[1] && resolve(process.argv[1]) === fileURLToPath(import.meta.url)) {
    const executable = process.argv[2];
    assert.ok(executable, 'Pass the native CLI executable');
    for (const name of Object.keys(groups)) {
        const report = compare(executable, name);
        console.log(JSON.stringify(report));
        if (report.failures.length) process.exitCode = 1;
    }
}
