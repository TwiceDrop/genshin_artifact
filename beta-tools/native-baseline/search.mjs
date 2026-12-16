import assert from 'node:assert/strict';
import {api} from '../runtime.mjs';
import {fixture, optimizer} from '../interface-audit-7108.mjs';
import {beginOptimizationProgress} from '../../beta-data/optimizer-progress.mjs';
import {PANEL_STATS} from '../../beta-data/panel-search.mjs';

const slots = ['Flower', 'Feather', 'Sand', 'Goblet', 'Head'];
const sets = ['GladiatorsFinale', 'EmblemOfSeveredFate', 'WanderersTroupe'];
const mains = [
    [['HPFixed',4780], ['ATKFixed',311], ['ATKPercentage',.466], ['HydroBonus',.466], ['CriticalRate',.311]],
    [['HPFixed',4780], ['ATKFixed',311], ['Recharge',.518], ['HPPercentage',.466], ['CriticalDamage',.622]],
    [['HPFixed',4780], ['ATKFixed',311], ['ElementalMastery',187], ['ATKPercentage',.466], ['HealingBonus',.359]],
];

function makeInventory() {
    return slots.flatMap((slot, i) => Array.from({length: 4}, (_, j) => {
        const k = 4 * i + j;
        const main_stat = mains[j % 3][i];
        const subs = [
            ['CriticalDamage',.062 * (1 + k % 4)], ['CriticalRate',.031 * (1 + k % 3)],
            ['ATKPercentage',.047 * (1 + k % 3)], ['ElementalMastery',19 * (1 + k % 2)],
            ['Recharge',.052 * (1 + k % 4)], ['DEFPercentage',.058], ['HPPercentage',.047 * (1 + k % 3)],
        ].filter(([name]) => name !== main_stat[0]);
        const start = k % subs.length;
        return {id: k + 1, slot, set_name: sets[j % 3], star: 5, level: 20, main_stat,
            sub_stats: subs.concat(subs).slice(start, start + 4)};
    }));
}

const targets = {
    ordinary: 'dmg h = Mavuika.Q1\nresult = h.normal.e',
    bare: 'state bare = { buffs: [] }\ndmg h = Mavuika.Q1 @bare\nresult = h.normal.e',
    repeated: 'state bare = { buffs: [] }\ndmg h = Mavuika.Q1 @bare\ndmg g = Mavuika.Q1 @bare\ndmg j = Mavuika.Q1 @bare\nresult = (h.normal.e + g.normal.e + j.normal.e)/3',
    separate: 'state one = { buffs: [] }\nstate two = { buffs: [] }\nstate three = { buffs: [] }\ndmg h = Mavuika.Q1 @one\ndmg g = Mavuika.Q1 @two\ndmg j = Mavuika.Q1 @three\nresult = (h.normal.e + g.normal.e + j.normal.e)/3',
};

// Every synthetic build meets the listed lower bounds. Materialize the product
// independently of both search implementations. Stable sort preserves ID order.
function enumerate(input, inventory) {
    const builds = slots.reduce((prefixes, slot) => {
        const pieces = inventory.filter(piece => piece.slot === slot);
        return prefixes.flatMap(prefix => pieces.map(piece => [...prefix, piece]));
    }, [[]]);
    const rows = builds.map(artifacts => {
        const {normal} = api.CalculatorInterface.get_damage_analysis({...input, artifacts}, null);
        assert.ok(Number.isFinite(normal.expectation), 'Mavuika.Q1');
        return [normal.expectation, ...artifacts.map(piece => piece.id)];
    });
    assert.equal(rows.length, 1024);
    return {builds, rows, top: rows.slice().sort((a, b) => b[0] - a[0]).slice(0, 100)};
}

function timedSearch(request, inventory) {
    let report;
    const start = performance.now();
    const progress = beginOptimizationProgress(request, inventory, p => { report = p; });
    try {
        const rows = api.OptimizeSingleWasm.optimize(request, inventory);
        progress.complete();
        const ms = performance.now() - start;
        assert.equal(report.candidateSpace, 1024);
        return {ms, evaluated: report.evaluated,
            rows: rows.map(row => [row.value, ...slots.map(slot => row[slot.toLowerCase()])])};
    } finally {
        progress.dispose();
    }
}

function preparedBatch(request, enumeration, tolerance) {
    const start = performance.now();
    const objective = api.DSLInterface.prepareObjective(request.target_function.dsl_source, request);
    if (!objective) return null; // Traditional DSL has no exposed preparation step.
    const prepared = performance.now();
    try {
        const scores = enumeration.builds.map(artifacts => objective.evaluate(artifacts));
        const batchMs = performance.now() - prepared;
        const mismatch = scores.findIndex((score, i) => {
            const expected = enumeration.rows[i][0];
            return !Number.isFinite(score) || Math.abs(score - expected) > tolerance * Math.max(1, Math.abs(expected));
        });
        return {prepareMs: prepared - start, batchMs, evaluated: scores.length,
            firstDifference: mismatch < 0 ? null : {reference: enumeration.rows[mismatch], score: scores[mismatch]}};
    } finally {
        objective.close();
    }
}

export function measureSearch(tolerance) {
    const fixtureInput = fixture('Mavuika');
    const {target_function, algorithm, ...input} = optimizer(fixtureInput);
    input.constraint = {set_mode: 'Any', ...Object.fromEntries(PANEL_STATS.map(stat => [stat.minimum, stat.key === 'recharge' ? 1 : 0]))};
    // Bare Q1 has no skill parameters. The UI fixture defaults to after_q=true.
    const skill = {index: 19, config: 'NoConfig'};
    const inventory = makeInventory();
    const start = performance.now();
    const enumeration = enumerate({...input, skill}, inventory);
    const referenceMs = performance.now() - start;
    const {top} = enumeration;
    const byId = new Map(enumeration.rows.map(([score, ...ids]) => [ids.join(','), score]));
    const measurements = [];
    for (const [target, algorithm] of [['ordinary','Naive'], ['ordinary','AStar'], ['bare','AStar'],
        ['repeated','AStar'], ['separate','AStar']]) {
        const request = {...input, algorithm, target_function: {...target_function, use_dsl: true, dsl_source: targets[target]}};
        const {rows, ms, evaluated} = timedSearch(request, inventory);
        const batchMs = Array.from({length: 3}, () => timedSearch(request, inventory).ms);
        const returnedIds = new Set();
        for (const [i, [score, ...ids]] of rows.entries()) {
            const key = ids.join(',');
            const value = byId.get(key);
            const label = [target, algorithm, i + 1, key].join(' / ');
            assert.ok(!returnedIds.has(key), '重复组合 ' + label);
            returnedIds.add(key);
            assert.ok(Math.abs(value - score) <= tolerance * Math.max(1, Math.abs(value)), '候选复算 ' + label);
        }
        assert.equal(rows.length, top.length, target + ' ' + algorithm);
        const firstScoreDifference = top.findIndex(([score], i) =>
            Math.abs(rows[i][0] - score) > tolerance * Math.max(1, Math.abs(score)));
        const mismatch = top.findIndex(([score, ...ids], i) => !Number.isFinite(rows[i]?.[0])
            || Math.abs(rows[i][0] - score) > tolerance * Math.max(1, Math.abs(score))
            || ids.some((id, slot) => id !== rows[i][slot + 1]));
        measurements.push({target, algorithm, evaluated, returned: rows.length, firstMs: ms, batchMs,
            top100ScoresMatch: firstScoreDifference === -1,
            firstScoreDifference: firstScoreDifference === -1 ? null : firstScoreDifference + 1,
            prepared: preparedBatch(request, enumeration, tolerance),
            top100Matches: mismatch === -1 && rows.length === top.length, best: rows[0],
            firstDifference: mismatch === -1 ? null : {rank: mismatch + 1, actual: rows[mismatch] ?? null, reference: top[mismatch]}});
    }
    return {input, skill, inventory, targets, referenceMs, enumerated: enumeration.rows.length, complete: true,
        columns: ['expectation', ...slots], top, measurements};
}
