import { ApiError, invalid } from './errors.mjs'

export function createLegalDocuments(pool) {
    async function read() {
        const { rows: [document] } = await pool.query('SELECT revision, terms, privacy FROM legal_documents WHERE singleton')
        return document
    }

    async function save({ revision, terms, privacy }) {
        if (!Number.isInteger(revision) || revision < 1 || revision >= 2147483647 ||
            typeof terms !== 'string' || !terms.trim() || typeof privacy !== 'string' || !privacy.trim()) {
            throw invalid('协议版本或正文无效')
        }
        const { rows: [document] } = await pool.query(`UPDATE legal_documents
            SET terms=$2, privacy=$3, revision=revision+1 WHERE singleton AND revision=$1
            RETURNING revision, terms, privacy`, [revision, terms, privacy])
        if (!document) throw new ApiError(409, 'LEGAL_REVISION_CONFLICT', '线上版本已变更，请刷新后再保存')
        return document
    }

    return { read, save }
}
