import { createGame } from './game.js';
import { runLoadout } from './run.js';
import { createDebug, debugPath } from './debug.js';

// A queued Pulonia request must never consume a newer plan.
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
    const publish = result => {
        const text = JSON.stringify({ ...result, batchId, trace: debugPath });
        if (!file.writeTextSync('progress.log', text + '\n', true)) throw new Error('无法写入换装进度');
    };
    const result = await runLoadout(() => plan, createGame(debug, checkActive),
        message => log.info(message), debug, publish);
    if (result.status === 'cancelled') return;
    checkActive();
    if (!file.writeTextSync('result.json', JSON.stringify({ ...result, batchId, trace: debugPath }, null, 2)))
        throw new Error('无法保存 result.json');
    publish(result);
    if (result.status === 'failed') throw new Error(`圣遗物换装在 ${result.stage} 阶段停止：${result.error}`);
})();
