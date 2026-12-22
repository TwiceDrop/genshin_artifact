import { ocrLabelPattern } from './ocr.js';
import { assertTotals, matchesArtifact, parsePlan, slots } from './plan.js';

export async function runLoadout(readPlan, game, report, debug, progress) {
    const result = { runId: debug.runId, status: 'failed', stage: 'parse', characters: [] };
    let character = null;
    let slot = null;
    const step = stage => {
        result.stage = stage;
        result.current = { character, slot };
        debug.step({ stage, character, slot });
        progress?.({ ...result, status: 'running' });
    };
    try {
        step('parse');
        const plan = parsePlan(await readPlan());
        debug.event('plan-loaded', { version: plan.version, characters: plan.characters.map(({ id, name }) => ({ id, name })) });
        step('open-game');
        await game.start();
        const verified = [];
        for (const role of plan.characters) {
            const outcome = { id: role.id, name: role.name, artifacts: [] };
            result.characters.push(outcome);
            character = role.name;
            slot = null;
            step('character');
            report(`定位角色 ${role.name}`);
            await game.openCharacter(role);
            for (const position of Object.keys(slots)) {
                slot = position;
                const target = role.artifacts.find(item => item.slot === slot);
                const change = { slot, status: 'pending' };
                outcome.artifacts.push(change);
                step('read-slot');
                debug.event('slot-target', { target });
                const current = await game.openSlot(target);
                const worn = current.action?.kind === '卸下';
                if (worn && matchesArtifact(current.artifact, target)) {
                    change.status = 'already-equipped';
                    debug.event('already-equipped');
                    continue;
                }
                const canUse = candidate => {
                    if (candidate.action.kind === '卸下') return true;
                    if (candidate.owner) return !verified.some(role => ocrLabelPattern([role.name], false).test(candidate.owner));
                    const collision = verified.some(role => matchesArtifact(candidate.artifact, role.artifacts.find(item => item.slot === slot)));
                    return !collision || candidate.action.kind === '装备';
                };
                step('filter');
                await game.applyFilters(target);
                step('find');
                if (!await game.find(target, canUse)) throw new Error(`未找到完全匹配且可使用的 ${role.name} ${slots[slot]}（${target.setName}）`);
                step('equip');
                change.status = 'unverified';
                change.status = await game.equip(target, canUse) ? 'equipped' : 'already-equipped';
                debug.event('slot-result', { status: change.status });
                report(`${role.name} ${slots[slot]} 已核对`);
            }
            slot = null;
            step('summary');
            debug.event('summary-expected', { totals: role.artifactTotals });
            outcome.actualTotals = await game.readSummary(role);
            debug.event('summary-observed', { totals: outcome.actualTotals });
            const toleratedTotals = assertTotals(outcome.actualTotals, role.artifactTotals);
            if (toleratedTotals.length) debug.event('summary-within-tolerance', { differences: toleratedTotals });
            await game.closeSummary(role);
            outcome.verified = true;
            verified.push(role);
            report(`${role.name} 圣遗物详情已核对`);
        }
        result.status = 'success';
        character = null;
        step('done');
    } catch (error) {
        result.status = 'failed';
        result.error = error?.message ?? String(error);
        if (error?.name === 'AbortError') result.status = 'cancelled';
        else if (result.stage !== 'parse') {
            try {
                game.saveFailureImage();
                result.screenshot = 'debug-failure.png';
            } catch (imageError) {
                result.screenshotError = imageError?.message ?? String(imageError);
            }
        }
        debug.event('failure', { message: result.error, stack: error?.stack ?? null, screenshot: result.screenshot ?? null,
            screenshotError: result.screenshotError ?? null });
    }
    debug.event('run-end', { status: result.status, characters: result.characters });
    return result;
}
