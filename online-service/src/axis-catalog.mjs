import { randomUUID } from 'node:crypto'
import { onlineAxis } from './online-axis.mjs'
import { ApiError, invalid, missing } from './errors.mjs'

const columns = "id, revision, description, published_at, axis->>'title' AS title, axis->'members' AS members"
const uuid = /^[0-9a-f]{8}-(?:[0-9a-f]{4}-){3}[0-9a-f]{12}$/i

function summary(row) {
    return { id: row.id, revision: row.revision, title: row.title, description: row.description,
        characters: row.members.map(member => member.character), publishedAt: row.published_at }
}

function snapshot(input) {
    try { return JSON.stringify(onlineAxis(input, { includeSelections: true })) }
    catch (error) { throw invalid(error.message) }
}

function requireRevision(id, revision) {
    if (!uuid.test(id)) throw missing()
    if (!Number.isInteger(revision) || revision < 1 || revision >= 2147483647) throw invalid('发布版本无效')
}

function changed(row) {
    if (!row) throw new ApiError(409, 'AXIS_CATALOG_CONFLICT', '线上版本已变更，请刷新后再发布')
    return row
}

export function createAxisCatalog(pool) {
    return {
        async list() {
            const { rows } = await pool.query(`SELECT ${columns} FROM axis_catalog ORDER BY published_at DESC,id`)
            return { entries: rows.map(summary) }
        },
        async read(id) {
            if (!uuid.test(id)) throw missing()
            const { rows: [row] } = await pool.query('SELECT axis FROM axis_catalog WHERE id=$1', [id])
            if (!row) throw missing()
            return { axis: row.axis }
        },
        async publish({ axis, description }) {
            if (typeof description !== 'string') throw invalid('描述格式无效')
            const { rows: [row] } = await pool.query(`INSERT INTO axis_catalog(id,axis,description)
                VALUES($1,$2,$3) RETURNING ${columns}`, [randomUUID(), snapshot(axis), description])
            return summary(row)
        },
        async update(id, { axis, description, revision }) {
            requireRevision(id, revision)
            if (typeof description !== 'string') throw invalid('描述格式无效')
            const { rows: [row] } = await pool.query(`UPDATE axis_catalog SET axis=COALESCE($2::jsonb,axis),
                description=$3,revision=revision+1,published_at=CURRENT_TIMESTAMP WHERE id=$1 AND revision=$4 RETURNING ${columns}`,
            [id, axis === undefined ? null : snapshot(axis), description, revision])
            return summary(changed(row))
        },
        async remove(id, { revision }) {
            requireRevision(id, revision)
            const { rows: [row] } = await pool.query('DELETE FROM axis_catalog WHERE id=$1 AND revision=$2 RETURNING id', [id, revision])
            changed(row)
            return { ok: true }
        },
    }
}
