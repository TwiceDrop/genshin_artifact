// One build, hover, filtered inventory and full character ranking via the
// same adapters that run in the native-enabled Vue pages.
import { createNativeMarks } from '../../src/native/marks.mjs'
import { rankingContext } from '../../src/algorithms/artifact-score/score.mjs'

const items = [
    ['flower','lifeStatic',4780], ['feather','attackStatic',311], ['sand','recharge',.518],
    ['cup','windBonus',.466], ['head','criticalDamage',.622],
].map(([position, name, value], i) => ({
    position, mainTag: { name, value }, star: 5, level: 20, setName: 'test', id: i + 1,
    normalTags: [{ name: 'critical', value: .105 }, { name: 'attackPercentage', value: .058 },
        { name: 'lifePercentage', value: .117 }, { name: 'elementalMastery', value: 23 }],
}))
export const markModes = ['build', 'details', 'inventory', 'ranking']
export function marksCase(mode, request) {
    const native = createNativeMarks(request)
    const context = rankingContext('薇斯纳·星扩散')
    if (mode === 'ranking') return native.ranking(items[3])
    if (mode === 'details') return native.details(items[3], context, items)
    return native[mode](items, context)
}
