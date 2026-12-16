// Check an already built standalone program against the public composition.
// No bridge calls are performed by the Rust executable itself.
import assert from 'node:assert/strict';
import {execFileSync} from 'node:child_process';
import {readFileSync} from 'node:fs';
import {api} from './runtime.mjs';

const executable = process.argv[2];
assert.ok(executable, 'Usage: node beta-tools/native-search.mjs <kuutar_core executable>');
const baseline = JSON.parse(readFileSync(new URL('../docs/specs/native-rust-kernel/baseline/search.json', import.meta.url), 'utf8'));
const {input: original, inventory, skill, targets, top} = baseline;
const {constraint, ...base} = original;
const input = {...base, artifacts: []};
const slots = ['Flower', 'Feather', 'Sand', 'Goblet', 'Head'];
const builds = slots.reduce((prefixes, slot) =>
    prefixes.flatMap(prefix => inventory.filter(a => a.slot === slot).map(a => [...prefix, a])), [[]]);

function reference(artifacts) {
    return api.CalculatorInterface.get_damage_analysis({...base, artifacts, skill}, null).normal.expectation;
}

const direct = new Map(builds.map(artifacts => [artifacts.map(a => a.id).join(','), reference(artifacts)]));
assert.equal(direct.size, 1024);
const sorted = [...direct].sort((a, b) => b[1] - a[1]);
const topIds = top.map(([, ...ids]) => ids.join(',')).sort();
const compareIds = (left, right) => left.reduce((delta, id, index) => delta || id - right[index], 0);

function search(source, algorithm, threads, limit) {
    const request = {operation: 'search', input, inventory, constraint, source, algorithm, threads, limit, verify: true};
    const result = JSON.parse(execFileSync(executable, [], {input: JSON.stringify(request), encoding: 'utf8'}));
    assert.equal(result.complete, true);
    assert.equal(result.verified, 1024);
    assert.equal(result.rechecked, limit);
    assert.equal(result.rows.length, limit);
    return result.rows;
}

for (const [name, source] of Object.entries(targets)) {
    const rows = search(source, 'exhaustive', 1, 1024);
    const keys = rows.map(({ids}) => ids.join(','));
    assert.equal(new Set(keys).size, 1024);
    let largestDelta = 0;
    for (const [i, {ids, value}] of rows.entries()) {
        const expected = direct.get(keys[i]);
        assert.ok(Number.isFinite(expected), keys[i]);
        const delta = Math.abs(value - expected);
        largestDelta = Math.max(largestDelta, delta);
        assert.ok(delta <= 1e-8 * Math.max(1, Math.abs(expected)), keys[i]);
        assert.ok(Math.abs(value - sorted[i][1]) <= 1e-8 * Math.max(1, Math.abs(sorted[i][1])), 'rank ' + (i + 1));
        if (i && rows[i-1].value === value) assert.ok(compareIds(rows[i-1].ids, ids) < 0, 'tie ' + (i + 1));
    }
    const first = rows.slice(0, 100);
    assert.deepEqual(keys.slice(0, 100).sort(), topIds);
    assert.deepEqual(search(source, 'bounded', 1, 100), first);
    assert.deepEqual(search(source, 'bounded', 4, 100), first);
    const changedRanks = top.flatMap(([, ...ids], i) => keys[i] === ids.join(',') ? [] : [i + 1]);
    console.log(JSON.stringify({name, compared: rows.length, largestDelta, changedRanks, best: first[0]}));
}

// Record whether a repeated public call changes any of the final bits. A
// particular run may be completely stable, so no minimum variance is needed.
for (const ids of [[4, 8, 12, 14, 17], [3, 5, 12, 15, 20]]) {
    const artifacts = ids.map(id => inventory.find(piece => piece.id === id));
    const values = [...new Set(Array.from({length: 16}, () => reference(artifacts)))];
    console.log(JSON.stringify({ids, publicRepeatedValues: values}));
}
