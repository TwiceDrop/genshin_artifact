export function percent(p) {
    if (p > 0 && p < .0001) return '<0.01%'
    if (p < 1 - 1e-12 && p > .9999) return '>99.99%'
    return Number((p * 100).toFixed(2)) + '%'
}
