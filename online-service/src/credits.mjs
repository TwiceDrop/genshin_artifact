import { ApiError, invalid } from './errors.mjs'

function creditsContent({ intro, sponsors, specialThanks, contributors }) {
    const malformed = () => invalid('名单格式不正确')
    if (typeof intro !== 'string' || ![sponsors, specialThanks, contributors].every(Array.isArray)) throw malformed()

    function nameOf(entry) {
        if (typeof entry?.name !== 'string') throw malformed()
        if (!entry.name.trim()) throw invalid('请填写姓名')
        return { name: entry.name.trim() }
    }

    return {
        intro,
        sponsors: sponsors.map(entry => {
            const person = nameOf(entry)
            if (typeof entry.badge !== 'string' || !['gold', 'rose', 'sky'].includes(entry.badgeTone)) throw malformed()
            return { ...person, badge: entry.badge.trim(), badgeTone: entry.badgeTone }
        }),
        specialThanks: specialThanks.map(nameOf),
        contributors: contributors.map(nameOf),
    }
}

export function createCredits(pool) {
    async function read() {
        const { rows: [record] } = await pool.query('SELECT revision, content FROM credits WHERE singleton')
        return record
    }

    async function save({ revision, content }) {
        if (!Number.isInteger(revision) || revision < 1 || revision >= 2147483647 || !content) throw invalid('名单格式不正确')
        const { rows: [record] } = await pool.query(`UPDATE credits SET content=$2, revision=revision+1
            WHERE singleton AND revision=$1 RETURNING revision, content`, [revision, JSON.stringify(creditsContent(content))])
        if (!record) throw new ApiError(409, 'CREDITS_REVISION_CONFLICT', '名单已更新，请重新加载')
        return record
    }
    return { read, save }
}
