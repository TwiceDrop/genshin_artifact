import { ApiError, invalid } from './errors.mjs'
import { validVersion, compareUpdateVersions } from '../../server/feature-policy.mjs'

export function createClientVersionPolicy(pool) {
    async function read() {
        const { rows: [policy] } = await pool.query('SELECT revision, mode, version FROM client_version_policy WHERE singleton')
        return policy
    }

    async function save({ revision, mode, version }) {
        if (!Number.isInteger(revision) || revision < 1 || revision >= 2147483647 ||
            !['off', 'minimum', 'latest'].includes(mode) || (mode === 'off' ? version !== null : !validVersion(version))) {
            throw invalid('版本限制设置无效，请检查访问规则和四段更新号')
        }
        const { rows: [policy] } = await pool.query(`UPDATE client_version_policy
            SET mode=$2, version=$3, revision=revision+1 WHERE singleton AND revision=$1
            RETURNING revision, mode, version`, [revision, mode, version])
        if (!policy) throw new ApiError(409, 'VERSION_POLICY_CONFLICT', '线上版本已变更，请刷新后再保存')
        return policy
    }

    async function check(value) {
        const { mode, version } = await read()
        if (mode === 'off') return
        if (validVersion(value)) {
            const order = compareUpdateVersions(value, version)
            if (order === 0 || (mode === 'minimum' && order > 0)) return
        }
        throw new ApiError(403, 'CLIENT_UPDATE_REQUIRED', '当前版本无法使用在线服务，请更新到最新版本后重试。',
            { mode, requiredVersion: version })
    }

    return { read, save, check }
}
