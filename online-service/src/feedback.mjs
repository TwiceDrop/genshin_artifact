// Player feedback: takes submissions without login and serves them to the admin page.
// It reads and writes only the feedback tables; accounts, usage stats and game data stay elsewhere.
// The address is used for rate limiting in memory and never stored or logged.
import { readFile } from 'node:fs/promises'
import { ApiError, invalid, missing } from './errors.mjs'
import { transaction } from './db.mjs'
import { requireAdminToken } from './admin-auth.mjs'
import { createMemoryLimiter } from './memory-limiter.mjs'
import { USAGE_PLATFORMS } from '../../server/usage-stats-features.mjs'
import { FEEDBACK_CATEGORIES, FEEDBACK_LIMITS, FEEDBACK_SCREENSHOT_TYPES, FEEDBACK_STATUSES } from '../../server/feedback-rules.mjs'

export const FEEDBACK_RATE = Object.freeze({ requestsPerWindow: 10, windowSeconds: 3600 })
// Requests up to smallBytes (text only) are always taken. Larger ones may each be 36 MB in memory, so only
// `concurrent` are received at once, `perAddress` of them from one address. attachmentBytes caps what is stored.
export const FEEDBACK_CAPACITY = Object.freeze({ concurrent: 2, perAddress: 1, smallBytes: 64 * 1024, attachmentBytes: 2 * 1024 * 1024 * 1024 })
export const FEEDBACK_PAGE_SIZE = 50
export const FEEDBACK_ATTACHMENT_DAYS = 90
const CATEGORY_IDS = new Set(FEEDBACK_CATEGORIES.map(c => c.id))
const STATUS_IDS = new Set(FEEDBACK_STATUSES.map(s => s.id))
const VERSION = /^[0-9A-Za-z][0-9A-Za-z.+-]{0,31}$/
const BASE64 = /^[A-Za-z0-9+/]+={0,2}$/
const DAY_MS = 86400000

// Newlines and tabs stay; other control characters go.
const clean = text => text.replace(/\r\n?/g, '\n').replace(/[\u0000-\u0008\u000B-\u001F\u007F]/g, '').trim()
const length = text => [...text].length

function textField(value, label, max, required = false) {
    if (value === undefined && !required) return ''
    if (typeof value !== 'string') throw invalid(`${label}格式不正确`)
    const text = clean(value)
    if (length(text) > max) throw invalid(`${label}最多 ${max} 字`)
    return text
}

const startsWith = (data, bytes, offset = 0) => data.subarray(offset, offset + bytes.length).equals(Buffer.from(bytes))
const SCREENSHOT_SIGNATURES = {
    'image/png': data => startsWith(data, [0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a]),
    'image/jpeg': data => startsWith(data, [0xff, 0xd8, 0xff]),
    'image/webp': data => startsWith(data, 'RIFF') && startsWith(data, 'WEBP', 8),
}

function fileField(file, label, maxBytes) {
    if (!file || typeof file !== 'object' || Array.isArray(file)) throw invalid(`${label}格式不正确`)
    const name = textField(file.name, `${label}文件名`, FEEDBACK_LIMITS.fileNameMax, true)
    if (!name) throw invalid(`${label}缺少文件名`)
    if (typeof file.data !== 'string' || file.data.length % 4 || !BASE64.test(file.data)) throw invalid(`${label}内容不是 base64`)
    const data = Buffer.from(file.data, 'base64')
    if (data.length > maxBytes) throw invalid(`${label}超过 ${maxBytes / 1024 / 1024} MB`)
    return { name, data }
}

function parseSubmission(input) {
    if (!CATEGORY_IDS.has(input.category)) throw invalid('问题类型不正确')
    const description = textField(input.description, '问题描述', FEEDBACK_LIMITS.descriptionMax, true)
    if (length(description) < FEEDBACK_LIMITS.descriptionMin) throw invalid(`问题描述至少 ${FEEDBACK_LIMITS.descriptionMin} 个字`)
    const expected = textField(input.expected, '实际数值', FEEDBACK_LIMITS.expectedMax)
    const contact = textField(input.contact, '联系方式', FEEDBACK_LIMITS.contactMax)
    if (typeof input.version !== 'string' || !VERSION.test(input.version)) throw invalid('版本格式不正确')
    if (input.patch !== undefined && (typeof input.patch !== 'string' || !VERSION.test(input.patch))) throw invalid('补丁号格式不正确')
    if (!USAGE_PLATFORMS.includes(input.platform)) throw invalid('平台不正确')
    const screenshots = input.screenshots ?? []
    if (!Array.isArray(screenshots) || screenshots.length > FEEDBACK_LIMITS.screenshots) throw invalid(`截图最多 ${FEEDBACK_LIMITS.screenshots} 张`)
    const attachments = screenshots.map(file => {
        if (!FEEDBACK_SCREENSHOT_TYPES.includes(file?.type)) throw invalid('截图只支持 PNG、JPEG、WebP')
        const parsed = fileField(file, '截图', FEEDBACK_LIMITS.screenshotBytes)
        if (!SCREENSHOT_SIGNATURES[file.type](parsed.data)) throw invalid('截图内容和类型不一致')
        return { kind: 'screenshot', mime: file.type, ...parsed }
    })
    // The Debug export is stored as sent and only ever handed back as a download.
    if (input.debug !== undefined) attachments.push({ kind: 'debug', mime: 'application/octet-stream', ...fileField(input.debug, 'Debug 导出包', FEEDBACK_LIMITS.debugBytes) })
    return { category: input.category, description, expected, contact, version: input.version, patch: input.patch ?? '', platform: input.platform, attachments }
}

function parseListQuery(searchParams) {
    const status = searchParams.get('status') || 'new', category = searchParams.get('category') || '', page = searchParams.get('page') || '1'
    if (status !== 'all' && !STATUS_IDS.has(status)) throw invalid('状态不正确')
    if (category && !CATEGORY_IDS.has(category)) throw invalid('问题类型不正确')
    if (!/^[1-9]\d{0,5}$/.test(page)) throw invalid('页码不正确')
    return { status, category, page: Number(page) }
}

// Closed feedback keeps its text; screenshots and Debug exports go after FEEDBACK_ATTACHMENT_DAYS.
export async function pruneFeedbackAttachments(db, now) {
    // FOR UPDATE: if an admin is reopening an item right now, wait for that and read its closing date again.
    await db.query(`WITH due AS (
            SELECT id FROM feedback f WHERE closed_at <= $1
                AND EXISTS (SELECT 1 FROM feedback_attachments a WHERE a.feedback_id = f.id)
            FOR UPDATE),
        gone AS (
            DELETE FROM feedback_attachments WHERE feedback_id IN (SELECT id FROM due) RETURNING feedback_id)
        UPDATE feedback SET purged_at = $2 WHERE id IN (SELECT feedback_id FROM gone)`,
    [new Date(now.getTime() - FEEDBACK_ATTACHMENT_DAYS * DAY_MS), now])
}

export function createFeedback({ pool, config, clock = () => new Date() }) {
    const authorize = header => requireAdminToken(config, header, '后台口令不正确')
    const limit = createMemoryLimiter(clock, FEEDBACK_RATE.requestsPerWindow, FEEDBACK_RATE.windowSeconds, '提交过于频繁，请稍后再试')

    async function submit(input) {
        const f = parseSubmission(input), now = clock()
        const id = await transaction(pool, async db => {
            if (f.attachments.length) {
                // Held until commit, so uploads running side by side count each other. Reading stays possible.
                await db.query('LOCK TABLE feedback_attachments IN EXCLUSIVE MODE')
                const stored = await db.query('SELECT COALESCE(sum(size), 0)::float8 AS bytes FROM feedback_attachments')
                const added = f.attachments.reduce((sum, a) => sum + a.data.length, 0)
                if (stored.rows[0].bytes + added > FEEDBACK_CAPACITY.attachmentBytes)
                    throw new ApiError(503, 'FEEDBACK_STORAGE_FULL', '附件空间已满，请去掉附件后再提交')
            }
            const { rows } = await db.query(`INSERT INTO feedback(created_at, category, description, expected, contact, version, patch, platform, updated_at)
                VALUES($1,$2,$3,$4,$5,$6,$7,$8,$1) RETURNING id`, [now, f.category, f.description, f.expected, f.contact, f.version, f.patch, f.platform])
            for (const a of f.attachments) {
                await db.query('INSERT INTO feedback_attachments(feedback_id, kind, name, mime, size, data) VALUES($1,$2,$3,$4,$5,$6)',
                    [rows[0].id, a.kind, a.name, a.mime, a.data.length, a.data])
            }
            return rows[0].id
        })
        return { id }
    }

    // The address of each large upload being received.
    const receiving = []
    // Both limits are checked before the body is read. A busy service does not use up the address's hourly quota.
    // size is the declared Content-Length; a request without one counts as large.
    async function receive(address, size, readBody) {
        const large = !(size <= FEEDBACK_CAPACITY.smallBytes)
        if (large && (receiving.length >= FEEDBACK_CAPACITY.concurrent
            || receiving.filter(a => a === address).length >= FEEDBACK_CAPACITY.perAddress))
            throw new ApiError(503, 'FEEDBACK_BUSY', '提交的人太多，请稍后再试', { retryAfterSeconds: 30 })
        limit(address)
        if (large) receiving.push(address)
        try { return await submit(await readBody()) }
        finally { if (large) receiving.splice(receiving.indexOf(address), 1) }
    }

    async function list(searchParams) {
        const { status, category, page } = parseListQuery(searchParams)
        const where = [], values = []
        if (status !== 'all') { values.push(status); where.push(`status = $${values.length}`) }
        if (category) { values.push(category); where.push(`category = $${values.length}`) }
        const filter = where.length ? `WHERE ${where.join(' AND ')}` : ''
        const [items, total, counts] = await Promise.all([
            pool.query(`SELECT id, created_at AS "createdAt", status, category, left(description, 60) AS preview, version, platform, patch,
                    (SELECT count(*)::int FROM feedback_attachments a WHERE a.feedback_id = feedback.id) AS "attachmentCount"
                FROM feedback ${filter} ORDER BY id DESC LIMIT ${FEEDBACK_PAGE_SIZE} OFFSET ${(page - 1) * FEEDBACK_PAGE_SIZE}`, values),
            pool.query(`SELECT count(*)::int AS n FROM feedback ${filter}`, values),
            pool.query('SELECT status, count(*)::int AS n FROM feedback GROUP BY status'),
        ])
        const byStatus = Object.fromEntries(FEEDBACK_STATUSES.map(s => [s.id, 0]))
        for (const row of counts.rows) byStatus[row.status] = row.n
        return { items: items.rows, total: total.rows[0].n, page, pageSize: FEEDBACK_PAGE_SIZE, counts: byStatus }
    }

    async function detail(id) {
        const { rows } = await pool.query(`SELECT id, created_at AS "createdAt", status, category, description, expected, contact, version, platform, patch,
                note, updated_at AS "updatedAt", closed_at AS "closedAt", purged_at AS "purgedAt" FROM feedback WHERE id = $1`, [id])
        if (!rows.length) throw missing()
        const attachments = await pool.query('SELECT id, kind, name, mime AS type, size FROM feedback_attachments WHERE feedback_id = $1 ORDER BY id', [id])
        return { ...rows[0], attachments: attachments.rows }
    }

    async function update(id, { status, note }) {
        if (status !== undefined && !STATUS_IDS.has(status)) throw invalid('状态不正确')
        const text = note === undefined ? null : textField(note, '备注', FEEDBACK_LIMITS.noteMax, true)
        // The closing date starts when the item first becomes done or ignored; notes and switching between the two keep it.
        const { rows } = await pool.query(`UPDATE feedback SET status = COALESCE($2::text, status), note = COALESCE($3::text, note), updated_at = $4::timestamptz,
                closed_at = CASE WHEN COALESCE($2::text, status) IN ('done', 'ignored') THEN COALESCE(closed_at, $4::timestamptz) END
            WHERE id = $1 RETURNING id`, [id, status ?? null, text, clock()])
        if (!rows.length) throw missing()
        return detail(id)
    }

    async function remove(id) {
        const { rows } = await pool.query('DELETE FROM feedback WHERE id = $1 RETURNING id', [id])
        if (!rows.length) throw missing()
        return { ok: true }
    }

    async function attachment(id, attachmentId) {
        const { rows } = await pool.query('SELECT name, mime, data FROM feedback_attachments WHERE feedback_id = $1 AND id = $2', [id, attachmentId])
        if (!rows.length) throw missing()
        return { name: rows[0].name, mime: rows[0].mime, data: Buffer.from(rows[0].data) }
    }

    return { authorize, receive, list, detail, update, remove, attachment }
}

// The admin page: a fixed set of files. Screenshots are fetched with the token and shown from blob: URLs.
export const FEEDBACK_PAGE_POLICY = "default-src 'none'; script-src 'self'; style-src 'self'; connect-src 'self'; img-src 'self' blob:; base-uri 'none'; form-action 'none'; frame-ancestors 'none'"
const PAGE_FILES = new Map([
    ['/admin/feedback', ['../static/feedback.html', 'text/html; charset=utf-8']],
    ['/admin/feedback.js', ['../static/feedback.js', 'text/javascript; charset=utf-8']],
    ['/admin/feedback.css', ['../static/feedback.css', 'text/css; charset=utf-8']],
    ['/admin/feedback-rules.mjs', ['../../server/feedback-rules.mjs', 'text/javascript; charset=utf-8']],
])

export async function feedbackPageFile(path) {
    const entry = PAGE_FILES.get(path)
    if (!entry) return null
    return { type: entry[1], policy: FEEDBACK_PAGE_POLICY, body: await readFile(new URL(entry[0], import.meta.url)) }
}
