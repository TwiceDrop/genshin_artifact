import { disabledMessage, features, isDisabled, onlineFeature, validPolicy, validVersion } from '../../server/feature-policy.mjs'
import { ApiError, invalid } from './errors.mjs'

export function createFeaturePolicy(pool) {
    async function read() {
        const { rows: [policy] } = await pool.query('SELECT revision, rules FROM feature_policy WHERE singleton')
        return policy
    }
    async function save(policy) {
        if (!validPolicy(policy) || policy.revision >= 2147483647) throw invalid('请检查功能、平台和四段更新号范围')
        const { rows: [saved] } = await pool.query(`UPDATE feature_policy
            SET rules=$2, revision=revision+1 WHERE singleton AND revision=$1 RETURNING revision, rules`,
            [policy.revision, JSON.stringify(policy.rules)])
        if (!saved) throw new ApiError(409, 'FEATURE_POLICY_CONFLICT', '线上版本已变更，请刷新后再保存')
        return saved
    }
    async function check(path, platform, version) {
        const feature = onlineFeature(path)
        // 未上报平台的旧包由现有的版本限制管理。
        if (!feature || !platform || !validVersion(version)) return
        const { rules } = await read()
        if (isDisabled(rules, feature, platform, version)) {
            throw new ApiError(403, 'FEATURE_DISABLED', disabledMessage, { feature })
        }
    }
    return { read, save, check, features }
}
