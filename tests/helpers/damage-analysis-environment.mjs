// The VM executes the panel's script without rendering its Vue children.
import { lunarDetailState, lunarCalculation } from '../../src/algorithms/lunar-detail.mjs'

export const damageAnalysisEnvironment = {
    DamageAnalysisUtil: {}, DamageMetrics: {}, StellarDamageDetail: {},
    LunarDamageDetail: {}, UiSegmentedControl: {},
    lunarDetailState, lunarCalculation,
}
