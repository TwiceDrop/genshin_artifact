import { createGame } from './game.js';
import { runLoadout } from './run.js';
import { createDebug, debugPath } from './debug.js';

// A queued scheduler group must never consume a newer plan.
(async function () {
    const batchId = settings.batchId;
    const checkActive = () => {
        if (!batchId || file.readTextSync('active.txt') !== batchId) {
            const error = new Error('换装已停止');
            error.name = 'AbortError';
            throw error;
        }
    };
    checkActive();
    const plan = file.readTextSync('plan.json');
    if (JSON.parse(plan).batchId !== batchId) throw new Error('换装批次不一致');
    const debug = createDebug((text, append) => file.writeTextSync(debugPath, text, append));
    let current, publishedAt;
    const publish = result => {
        const text = JSON.stringify({ ...result, batchId, trace: debugPath });
        if (!file.writeTextSync('progress.log', text + '\n', true)) throw new Error('无法写入换装进度');
        current = result;
        publishedAt = Date.now();
    };
    const checkProgress = () => {
        checkActive();
        if (current?.status === 'running' && Date.now() - publishedAt >= 5000) publish(current);
    };
    const result = await runLoadout(() => plan, createGame(debug, checkProgress),
        message => log.info(message), debug, publish);
    if (result.status === 'cancelled') return;
    checkActive();
    try {
        if (!file.writeTextSync('result.json', JSON.stringify({ ...result, batchId, trace: debugPath }, null, 2)))
            throw new Error('无法保存 result.json');
    } catch (error) {
        publish({ ...result, status: 'failed', error: error.message || String(error) });
        throw error;
    }
    publish(result);
    if (result.status === 'failed') throw new Error(`圣遗物换装在 ${result.stage} 阶段停止：${result.error}`);
})();
