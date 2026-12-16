// Run in a new Node process. The browser uses these same progress-enabled kernels.
import assert from 'node:assert/strict';
import {execFileSync} from 'node:child_process';
import {readFileSync, writeFileSync} from 'node:fs';
import {fileURLToPath} from 'node:url';
import {arch, cpus, platform, release} from 'node:os';

const folder = new URL('../../docs/specs/native-rust-kernel/baseline/', import.meta.url);
const read = name => JSON.parse(readFileSync(new URL(name + '.json', folder), 'utf8'));
const cases = read('single');

function near(actual, expected, label) {
    assert.ok(Number.isFinite(actual) && Math.abs(actual - expected) <= cases.tolerance * Math.max(1, Math.abs(expected)),
        label + ': ' + actual + ' != ' + expected);
}

function compareObservation(actual, recorded, path) {
    if (typeof recorded === 'number') {
        near(actual, recorded, path);
    } else if (recorded !== null && typeof recorded === 'object') {
        assert.ok(actual !== null && typeof actual === 'object', path);
        assert.equal(Array.isArray(actual), Array.isArray(recorded), path);
        assert.deepEqual(Object.keys(actual).sort(), Object.keys(recorded).sort(), path);
        for (const [key, value] of Object.entries(recorded)) compareObservation(actual[key], value, path + '.' + key);
    } else {
        assert.equal(actual, recorded, path);
    }
}

function checkCase(name, run, expected) {
    const {panels, hits, objective} = run;
    const field = Object.keys(expected.gain)[0];
    for (const [i, panel] of panels.entries()) {
        const label = name + ' sand=' + cases.builds[i][2];
        for (const key of ['hp', 'def', 'critical', 'critical_damage']) near(panel[key], expected[key], label + ' ' + key);
        for (const key of ['atk', 'elemental_mastery']) near(panel[key], expected[key][i], label + ' ' + key);
        near(hits[i].expectation, expected.expectation[i], label + ' hit');
        if (expected.non_critical) {
            near(hits[i].non_critical, expected.non_critical[i], label + ' non-critical');
            near(hits[i].critical, expected.critical_hit[i], label + ' critical');
        }
        near(objective.scores[i], expected.score[i], label + ' DSL');
        near(objective.firstGain[i], expected.gain[field][i], label + ' ' + field);
    }
    if (expected.shield_delta) near(hits[1].expectation - hits[0].expectation, expected.shield_delta, name + ' delta');
    for (const [algorithm, rows] of Object.entries(objective.ranks)) {
        // The historical search may keep only improvements. Verify the winner
        // and every returned rank, then force each candidate through the search.
        assert.equal(rows[0].sand, expected.ranked_sands[0], name + ' ' + algorithm);
        assert.deepEqual(rows.map(row => row.sand), expected.ranked_sands.slice(0, rows.length), name + ' ' + algorithm);
        objective.soloScores[algorithm].forEach((score, i) => near(score, expected.score[i], name + ' ' + algorithm + ' fixed ' + i));
        for (const row of rows) {
            const index = cases.builds.findIndex(build => build[2] === row.sand);
            near(row.value, expected.score[index], name + ' ' + algorithm + ' sand=' + row.sand);
        }
    }
}

process.env.MONA_PROGRESS = '1';
const start = performance.now();
await import('../runtime.mjs');
const startupMs = performance.now() - start;
const {catalog} = await import('./catalog.mjs');
const {measureSingle, branchObservations} = await import('./skills.mjs');
const {measureSearch} = await import('./search.mjs');

const inventory = catalog();
const {amber, citlali} = cases.cases;
const observations = {amber: measureSingle(cases, amber, amber.source, 'atk_percentage')};
checkCase('amber', observations.amber, amber.expected);
for (const [name, variant] of Object.entries(amber.variations)) {
    const input = {...amber.input, ...variant.override};
    const result = measureSingle(cases, {...amber, input}, amber.source, 'atk_percentage');
    observations[name] = result;
    const {critical_hit, non_critical, ...panel} = amber.expected;
    checkCase(name, result, {...panel, gain: variant.gain, expectation: variant.expectation, score: variant.expectation});
}
for (const [name, spec] of [['citlali', citlali], ['shield', citlali.shield_only]]) {
    const state = measureSingle(cases, citlali, spec.state_source, 'elemental_mastery');
    const legacy = measureSingle(cases, citlali, spec.source, 'elemental_mastery');
    const expected = name === 'citlali' ? citlali.expected
        : {...citlali.expected, score: citlali.expected.expectation, gain: spec.gain};
    // The historical DSL can omit mastery. Record its output without accepting it as a target.
    checkCase(name, state, expected);
    observations[name] = {...state, traditional: legacy.objective};
}
observations.branches = branchObservations(cases);
const mizuki = observations.branches.find(row => row.character.name === 'YumemizukiMizuki' && row.token === 'QHeal');
// Talent 10, after the mastery shown by the panel. Verify this term separately from the mastery source.
for (const row of mizuki.results) near(row.hit, 692.11 + 2.3501 * row.em, 'Mizuki QHeal');
const search = measureSearch(cases.tolerance);
const files = {catalog: inventory, observations, search};
if (process.argv.includes('--record')) {
    inventory.commit = execFileSync('git', ['rev-parse', 'HEAD'], {cwd: fileURLToPath(folder), encoding: 'utf8'}).trim();
    search.environment = {node: process.version, platform: platform(), release: release(), arch: arch(),
        cpu: cpus()[0].model, startupMs};
    for (const [name, value] of Object.entries(files)) {
        writeFileSync(new URL(name + '.json', folder), JSON.stringify(value, null, 2) + '\n');
    }
} else {
    const {commit, ...recorded} = read('catalog');
    assert.deepEqual(inventory, recorded, '目录或数据已经偏离基准 ' + commit);
    // Detect drift in the reference engine, independently from native acceptance.
    compareObservation(observations.branches, read('observations').branches, 'observations.branches');
    const reference = read('search');
    assert.deepEqual(search.input, reference.input);
    assert.deepEqual(search.skill, reference.skill);
    assert.deepEqual(search.inventory, reference.inventory);
    assert.deepEqual(search.targets, reference.targets);
    assert.equal(search.top.length, reference.top.length);
    const byIds = new Map(search.top.map(([value, ...ids]) => [ids.join(','), value]));
    search.top.forEach((row, index) => {
        const [score, ...ids] = reference.top[index];
        near(row[0], score, '穷举第 ' + (index + 1) + ' 名');
        near(byIds.get(ids.join(',')), score, '穷举装备 ' + ids.join(','));
    });
}
console.log(JSON.stringify({
    independentChecks: ['amber', 'enemy', 'multiplier', 'citlali', 'shield', 'mizuki QHeal'],
    traditionalCitlali: observations.citlali.traditional,
    branches: observations.branches.map(({character, skill, reaction, results}) =>
        [character.name, skill.index, reaction, results]),
    startupMs, search: search.measurements,
}, null, 2));
