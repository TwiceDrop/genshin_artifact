import assert from 'node:assert/strict';
import {api, data} from '../runtime.mjs';
import {fixture} from '../interface-audit-7108.mjs';
import {readPanel} from '../../beta-data/panel-search.mjs';
import {generateDsl} from '../../src/algorithms/dsl-generator.mjs';
import {dslObjective} from '../../src/algorithms/single-result-comparison.mjs';

function builds({inventory, builds}) {
    const byId = new Map(inventory.map(artifact => [artifact.id, artifact]));
    return builds.map(ids => ids.map(id => byId.get(id)));
}

function target(dsl_source) {
    return {name: 'MaxATK', use_dsl: true, params: 'NoConfig', dsl_source};
}

export function measureSingle(cases, {input, skill}, source, stat) {
    const gear = builds(cases);
    const tf = target(source);
    const request = {...input, target_function: tf, filter: null, constraint: {set_mode: 'Any'}};
    const panels = gear.map(artifacts => readPanel(api, input, artifacts));
    const hits = gear.map(artifacts => api.CalculatorInterface.get_damage_analysis({...input, skill, artifacts}, null).normal);
    const scores = gear.map(artifacts => dslObjective(api, request, artifacts));
    const firstGain = gear.map(artifacts => {
        const gains = api.BonusPerStat.bonus_per_stat({...input, tf, artifacts, artifacts_config: input.artifact_config});
        return gains[stat].length === 0 ? null : gains[stat][0];
    });
    const ranks = {};
    const soloScores = {};
    for (const algorithm of ['Naive', 'AStar']) {
        const search = pieces => api.OptimizeSingleWasm.optimize({...request, algorithm}, pieces);
        ranks[algorithm] = search(cases.inventory).map(({sand, value}) => ({sand, value}));
        soloScores[algorithm] = gear.map(pieces => search(pieces)[0].value);
    }
    return {panels, hits, objective: {source, scores, stat, firstGain, ranks, soloScores}};
}

const probes = [
    ['Ifa', 0, 8, 'normal'],
    ['YumemizukiMizuki', 0, 12, 'normal'],
    ['YumemizukiMizuki', 6, 13, 'normal'],
    ['Aino', 0, 8, 'vaporize'],
    ['Aino', 0, 9, 'vaporize'],
    ['Aino', 0, 10, 'vaporize'],
    ['Lauma', 0, 9, 'direct_moonbloom'],
    ['Lauma', 6, 9, 'direct_moonbloom'],
    ['Lauma', 6, 10, 'direct_moonbloom'],
    ['Sandrone', 0, 5, 'direct_stellarconduct'],
    ['Sandrone', 0, 18, 'direct_stellarswirl'],
];

function observe(source, input, artifacts) {
    try {
        return dslObjective(api, {...input, target_function: target(source)}, artifacts);
    } catch (error) {
        // Preserve the specific missing branch for comparison. Surface unrelated errors.
        if (input.character.name !== 'Sandrone' || !error.message.includes('DamageNotFound')) throw error;
        return {error: error.message};
    }
}

export function branchObservations(cases) {
    const gear = builds(cases);
    return probes.map(([name, constellation, index, reaction]) => {
        const {character, weapon, skill, artifact_config, enemy, buffs} = fixture(name);
        character.constellation = constellation;
        skill.index = index;
        const input = {character, weapon, artifact_config, enemy, buffs};
        const token = data.skillNames[name][index];
        const entry = {token, params: skill.config[name], infusion: 'None', value: 'e', count: 1, weight: 1, reaction};
        const source = generateDsl({character: name, entries: [entry]});
        const stateSource = generateDsl({character: name, entries: [{...entry, state: 'bare'}], states: [{name: 'bare', buffs: []}]});
        const results = (name === 'Sandrone' ? [[]] : gear).map(artifacts => {
            const analysis = api.CalculatorInterface.get_damage_analysis({...input, skill, artifacts}, null);
            const hit = analysis[reaction].expectation;
            assert.ok(Number.isFinite(hit), name + '.' + token + '.' + reaction);
            const em = readPanel(api, input, artifacts).elemental_mastery;
            return {ids: artifacts.map(a => a.id), em, hit, traditional: observe(source, input, artifacts),
                segmented: observe(stateSource, input, artifacts)};
        });
        return {...input, skill, token, reaction, source, stateSource, results};
    });
}
