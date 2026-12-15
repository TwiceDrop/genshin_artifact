// Merge preview inputs without importing either calculation engine.
export function applyDslSegmentState(input, state) {
    if (!state) return input;
    const next = {...input, buffs: state.buffs};
    for (const key of ['character', 'weapon']) {
        if (!state[key] || !Object.keys(state[key]).length) continue;
        const current = input[key];
        next[key] = {...current, params: {[current.name]: {...current.params?.[current.name], ...state[key]}}};
    }
    return next;
}
