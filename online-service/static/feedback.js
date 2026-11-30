// Feedback admin page. Everything a player typed reaches the page through textContent only.
// The token is the one the usage stats page keeps in this tab's sessionStorage, so one sign-in opens both.
import { FEEDBACK_CATEGORIES, FEEDBACK_LIMITS, FEEDBACK_STATUSES } from './feedback-rules.mjs'

const TOKEN_KEY = 'mona-usage-stats-token'
const PLATFORM = { windows: 'Windows', android: 'Android' }
const $ = id => document.getElementById(id)
const el = (tag, className, text) => { const node = document.createElement(tag); if (className) node.className = className; if (text !== undefined) node.textContent = text; return node }
const names = list => Object.fromEntries(list.map(x => [x.id, x.name]))
const CATEGORY = names(FEEDBACK_CATEGORIES), STATUS = names(FEEDBACK_STATUSES)
const time = value => new Date(value).toLocaleString('zh-CN', { hour12: false })

const view = { status: 'new', page: 1, selected: null, imageUrls: [] }

function readToken() { try { return sessionStorage.getItem(TOKEN_KEY) || '' } catch { return '' } }
function writeToken(value) { try { value ? sessionStorage.setItem(TOKEN_KEY, value) : sessionStorage.removeItem(TOKEN_KEY) } catch {} }

function showLogin(message = '') {
    closeDetail()
    $('board').hidden = true
    $('logout').hidden = true
    $('login').hidden = false
    $('login-error').textContent = message
    $('token').focus()
}

async function request(path, { method = 'GET', body } = {}) {
    const response = await fetch(path, { method, cache: 'no-store',
        headers: { Authorization: `Bearer ${readToken()}`, ...(body ? { 'Content-Type': 'application/json' } : {}) },
        ...(body ? { body: JSON.stringify(body) } : {}) })
    if (response.ok) return response
    const data = await response.json().catch(() => ({}))
    const message = data.error?.message || `HTTP ${response.status}`
    if (response.status === 401) { writeToken(''); showLogin(message) }
    throw new Error(message)
}
const json = async (path, options) => (await request(path, options)).json()

function report(error) {
    if ($('board').hidden) return showLogin(error.message)
    $('board-error').textContent = error.message
}
// Every action goes through here so a failure shows on the page.
const run = action => { $('board-error').textContent = ''; return action().catch(report) }

function renderList(data) {
    const total = Object.values(data.counts).reduce((sum, n) => sum + n, 0)
    $('status-filter').replaceChildren(...[...FEEDBACK_STATUSES, { id: 'all', name: '全部' }].map(({ id, name }) => {
        const button = el('button', '', `${name} ${id === 'all' ? total : data.counts[id]}`)
        button.type = 'button'
        button.setAttribute('aria-pressed', String(id === view.status))
        button.addEventListener('click', () => { view.status = id; view.page = 1; run(load) })
        return button
    }))
    $('items').replaceChildren(...data.items.map(item => {
        const tr = el('tr'), open = el('button', 'link num', `#${item.id}`), id = el('td')
        open.type = 'button'
        id.append(open)
        tr.append(id, el('td', 'preview', item.attachmentCount ? `📎 ${item.preview}` : item.preview),
            el('td', 'hide-phone', CATEGORY[item.category] ?? item.category), el('td', 'num hide-phone', item.version), el('td', '', STATUS[item.status] ?? item.status))
        tr.dataset.id = item.id
        tr.setAttribute('aria-selected', String(item.id === view.selected))
        tr.addEventListener('click', () => run(() => openDetail(item.id)))
        return tr
    }))
    if (!data.items.length) {
        const td = el('td', 'muted', '没有反馈'), tr = el('tr')
        td.colSpan = 5
        tr.append(td)
        $('items').append(tr)
    }
    const pages = Math.max(1, Math.ceil(data.total / data.pageSize))
    $('pager').hidden = pages <= 1
    $('page-label').textContent = `${data.page} / ${pages}`
    $('previous').disabled = data.page <= 1
    $('next').disabled = data.page >= pages
}

async function load() {
    if (!readToken()) return showLogin()
    const query = new URLSearchParams({ status: view.status, page: view.page })
    if ($('category').value) query.set('category', $('category').value)
    const data = await json(`/v1/admin/feedback?${query}`)
    // The last item of the last page was closed or deleted.
    const pages = Math.max(1, Math.ceil(data.total / data.pageSize))
    if (view.page > pages) { view.page = pages; return load() }
    renderList(data)
    $('login').hidden = true
    $('logout').hidden = false
    $('board').hidden = false
}

function closeDetail() {
    view.selected = null
    for (const url of view.imageUrls) URL.revokeObjectURL(url)
    view.imageUrls = []
    $('detail').hidden = true
}

function renderDetail(item) {
    $('detail-title').textContent = `#${item.id} ${CATEGORY[item.category] ?? item.category}`
    $('detail-time').textContent = time(item.createdAt)
    $('description').textContent = item.description
    const facts = [
        ['实际数值', item.expected], ['联系方式', item.contact], ['版本', item.version], ['补丁', item.patch],
        ['平台', PLATFORM[item.platform] ?? item.platform], ['结案时间', item.closedAt && time(item.closedAt)],
        ['附件删除时间', item.purgedAt && time(item.purgedAt)],
    ].filter(([, value]) => value)
    $('facts').replaceChildren(...facts.flatMap(([label, value]) => [el('dt', '', label), el('dd', '', value)]))
    $('status').value = item.status
    $('note').value = item.note
    $('saved').textContent = ''
}

async function openDetail(id) {
    const item = await json(`/v1/admin/feedback/${id}`)
    closeDetail()
    view.selected = id
    for (const tr of $('items').children) tr.setAttribute('aria-selected', String(Number(tr.dataset.id) === id))
    renderDetail(item)
    const base = `/v1/admin/feedback/${id}/attachments/`
    // Download names come from us, not from whoever submitted: the extension decides what a double click opens.
    const EXTENSION = { 'image/png': 'png', 'image/jpeg': 'jpg', 'image/webp': 'webp' }
    const files = item.attachments.map(file => {
        const button = el('button', 'btn', `下载 ${file.name}（${(file.size / 1024).toFixed(0)} KB）`)
        button.type = 'button'
        button.addEventListener('click', () => run(async () => {
            const url = URL.createObjectURL(await (await request(base + file.id)).blob())
            const link = el('a')
            link.href = url
            link.download = file.kind === 'debug' ? `feedback-${id}-debug.json` : `feedback-${id}-${file.id}.${EXTENSION[file.type]}`
            link.click()
            URL.revokeObjectURL(url)
        }))
        return button
    })
    $('files').replaceChildren(...files)
    $('screenshots').replaceChildren()
    $('detail').hidden = false
    for (const file of item.attachments.filter(a => a.kind === 'screenshot')) {
        const blob = await (await request(base + file.id)).blob()
        // Another row was opened while this picture was on its way.
        if (view.selected !== id) return
        const img = el('img')
        img.alt = file.name
        img.src = URL.createObjectURL(blob)
        view.imageUrls.push(img.src)
        $('screenshots').append(img)
    }
}

$('category').append(...FEEDBACK_CATEGORIES.map(({ id, name }) => new Option(name, id)))
$('status').append(...FEEDBACK_STATUSES.map(({ id, name }) => new Option(name, id)))
$('note').maxLength = FEEDBACK_LIMITS.noteMax
$('login').addEventListener('submit', event => {
    event.preventDefault()
    writeToken($('token').value.trim())
    $('token').value = ''
    load().catch(report)
})
$('logout').addEventListener('click', () => { writeToken(''); showLogin() })
$('category').addEventListener('change', () => { view.page = 1; run(load) })
$('refresh').addEventListener('click', () => run(load))
$('previous').addEventListener('click', () => { view.page -= 1; run(load) })
$('next').addEventListener('click', () => { view.page += 1; run(load) })
$('save').addEventListener('click', () => run(async () => {
    const item = await json(`/v1/admin/feedback/${view.selected}`, { method: 'PATCH', body: { status: $('status').value, note: $('note').value } })
    // Another row may have been opened while this was being saved; leave its form alone.
    if (view.selected === item.id) renderDetail(item)
    await load()
    if (view.selected === item.id) $('saved').textContent = '已保存'
}))
$('remove').addEventListener('click', () => run(async () => {
    if (!window.confirm(`删除反馈 #${view.selected}？附件一起删除，无法恢复。`)) return
    await request(`/v1/admin/feedback/${view.selected}`, { method: 'DELETE' })
    closeDetail()
    await load()
}))
load().catch(report)
