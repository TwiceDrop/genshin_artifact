import { api } from './reference.mjs'
import { nativeBatch } from '../native-stream.mjs'

const skills = {
    Kaeya: [11, 'Q1', 'normal'],
    Sandrone: [18, 'ChargedRayStellar', 'direct_stellarswirl'],
    Mitya: [12, 'OverflowStellar', 'direct_stellarconduct'],
}

// Read each candidate independently through the released damage entry. Also
// use a real extra roll as the reference for Rust's gain operation.
export function checkTargets(executable, samples, original, alternate, other, compare) {
    const requests = [], checks = []
    const enqueue = (request, check) => {
        requests.push(request)
        checks.push(check)
    }
    for (const { label, input, reference } of samples) {
        const name = input.character.name
        const [index, token, branch] = skills[name]
        const skill = { index, config: 'NoConfig' }
        const source = 'dmg h = ' + name + '.' + token + '\nresult = h.' + branch + '.e'
        const score = artifacts => api.CalculatorInterface.get_damage_analysis({ ...reference, skill, artifacts }, null)[branch].expectation
        const equipped = { ...input, artifacts: original }
        const base = score(original)
        const boosted = structuredClone(original)
        boosted[0].sub_stats.push(['ATKPercentage', 0.058])
        const gain = score(boosted) - base
        const ranks = [original, alternate].map(items => ({ sand: items[2].id, value: score(items) })).sort((a, b) => b.value - a.value)
        enqueue({ operation: 'hit', input: equipped, skill, branch }, r => compare(r[branch]?.expectation, base, label + '.hit'))
        enqueue({ operation: 'dsl', input: equipped, source }, r => compare(r.result, base, label + '.dsl'))
        enqueue({ operation: 'gain', input: equipped, source, stat: 'ATKPercentage', step: 0.058, count: 1 }, r => {
            compare(r.base, base, label + '.gain.base')
            compare(r.points?.[0].delta, gain, label + '.gain.delta')
        })
        enqueue({ operation: 'search', input, source, inventory: [...original, other], limit: 2, verify: true }, r => {
            compare(r.complete, true, label + '.complete')
            compare(r.rows?.map(row => ({ sand: row.ids[2], value: row.value })), ranks, label + '.ranking')
        })
    }
    for (const [i, result] of nativeBatch(executable, requests).entries()) {
        if (result.error) throw Error(requests[i].operation + ' ' + JSON.stringify(result.error))
        checks[i](result)
    }
}
