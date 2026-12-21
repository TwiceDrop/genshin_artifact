export const debugPath = 'debug.log';

export function createDebug(write, now = Date.now) {
    const start = now();
    const runId = new Date(start).toISOString();
    let order = 0;
    let context = { stage: 'parse', character: null, slot: null };

    function event(name, details = {}) {
        const at = now();
        const record = { runId, order: ++order, at: new Date(at).toISOString(), elapsedMs: at - start, ...context, event: name, ...details };
        if (!write(`${JSON.stringify(record)}\n`, order > 1)) throw new Error(`无法写入 ${debugPath}（${name}）`);
    }

    return {
        runId,
        event,
        step(next) {
            context = next;
            event('stage');
        },
    };
}
