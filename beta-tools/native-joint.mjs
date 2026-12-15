// All original gear and every alternative are synthetic. The generator is
// shared with the numeric backend so both paths receive identical IDs.
import assert from 'node:assert/strict';
import {execFileSync} from 'node:child_process';
import {readFileSync} from 'node:fs';
import {resolve} from 'node:path';
import {fileURLToPath} from 'node:url';

const names = ['lunar', 'freeze-song', 'stellar-beacon'];
const choices = ['CriticalDamage', 'CriticalRate', 'ElementalMastery', 'ATKPercentage', 'DEFPercentage', 'HPPercentage'];
const steps = [.062, .031, 19, .047, .058, .047];

export function syntheticBatch(name = 'lunar', count = 128) {
    assert.ok(/^[a-z-]+$/.test(name) && name.length > 0);
    assert.ok(Number.isInteger(count) && count > 0 && count <= 2 ** 20);
    const path = new URL('../docs/specs/native-rust-kernel/baseline/team-' + name + '-input.json', import.meta.url);
    const {team} = JSON.parse(readFileSync(path, 'utf8'));
    const equipped = team.profiles.flatMap(p => p.artifacts);
    assert.equal(equipped.length, 20);
    const spare = equipped.map((item, i) => {
        const a = structuredClone(item);
        a.id += 1000;
        let k = i % choices.length;
        if (a.main_stat[0] === choices[k]) k = (k + 1) % choices.length;
        const affix = a.sub_stats.find(([key]) => key === choices[k]);
        if (affix) affix[1] += steps[k];
        else if (a.sub_stats.length === 4) a.sub_stats[i % 4] = [choices[k], steps[k]];
        else a.sub_stats.push([choices[k], steps[k]]);
        return a;
    });
    const inventory = [...equipped, ...spare];
    assert.equal(new Set(inventory.map(a => a.id)).size, 40);
    // An odd stride permutes the 20-bit replacement masks without repeats.
    const candidates = Array.from({length: count}, (_, i) => {
        const flags = (i * 104729) % (2 ** 20);
        return team.profiles.map((_, r) => Array.from({length: 5}, (_, k) => {
            const bit = 5 * r + k;
            return (flags & (1 << bit) ? spare : equipped)[bit].id;
        }));
    });
    return {operation: 'joint_batch', team, inventory, candidates, verify: false, detail: false};
}

function evaluate(executable, body) {
    const response = JSON.parse(execFileSync(executable, [], {
        input: JSON.stringify(body), encoding: 'utf8', maxBuffer: 128 * 1024 * 1024,
    }));
    assert.equal(response.complete, true);
    assert.equal(response.evaluated, body.candidates.length);
    return response;
}

function audit(executable) {
    for (const name of names) {
        const request = syntheticBatch(name);
        const measured = evaluate(executable, request);
        const reference = evaluate(executable, {...request, verify: true});
        assert.equal(reference.verified, request.candidates.length);
        assert.deepEqual(reference.rows, measured.rows);
        for (const [index, row] of measured.rows.entries()) {
            assert.deepEqual(row.ids, request.candidates[index]);
            assert.equal(new Set(row.ids.flat()).size, 20);
            assert.ok(Math.abs(row.probability_mass - 1) < 1e-12);
            assert.equal(row.contributions.reduce((a, b) => a + b, 0), row.damage);
            assert.equal(row.damage / row.duration, row.dps);
        }
        const eventCheck = evaluate(executable, {...request, candidates: request.candidates.slice(0, 4), verify: true, detail: true});
        const hits = eventCheck.rows.map(row => row.paths.reduce((n, p) => n + p.report.hits.length, 0));
        console.log(JSON.stringify({name, verified: reference.verified, checkedHits: hits, first: measured.rows[0].damage,
            prepareUs: measured.prepare_us, evaluateUs: measured.evaluate_us,
            evaluationsPerSecond: Math.round(measured.evaluated * 1e6 / measured.evaluate_us)}));
    }
}

if (process.argv[1] && resolve(process.argv[1]) === fileURLToPath(import.meta.url)) {
    if (process.argv[2] === '--request') {
        process.stdout.write(JSON.stringify(syntheticBatch(process.argv[3], Number(process.argv[4]))));
    } else {
        assert.ok(process.argv[2], 'Usage: node beta-tools/native-joint.mjs <kuutar_core executable>');
        audit(process.argv[2]);
    }
}
