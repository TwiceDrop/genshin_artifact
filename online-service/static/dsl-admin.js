'use strict'
const byId = id => document.getElementById(id)
const unlock = byId('unlock'), tokenInput = byId('token'), workspace = byId('workspace')
const roles = byId('roles'), entries = byId('entries'), source = byId('source'), file = byId('file')
const publish = byId('publish'), reload = byId('reload'), add = byId('add'), status = byId('status')
const legalPanel = byId('legal-panel'), legalForm = byId('legal-form'), legalStatus = byId('legal-status')
const legalTerms = byId('legal-terms'), legalPrivacy = byId('legal-privacy')
const legalSave = byId('legal-save'), legalReload = byId('legal-reload')
const legalPath = '/v1/admin/legal'
const creditsPath = '/v1/admin/credits'
const creditsForm = byId('credits-form'), creditsIntro = byId('credits-intro'), creditsStatus = byId('credits-status')
const creditGroups = [...creditsForm.querySelectorAll('[data-credits]')].map(section => ({
    key: section.dataset.credits, list: section.querySelector('ol'), add: section.querySelector('button'),
    count: section.querySelector('h2 span'),
}))
let creditsRevision, savedCredits
const versionPath = '/v1/admin/client-version'
const versionForm = byId('version-form'), versionStatus = byId('version-status')
const versionMode = byId('version-mode'), versionNumber = byId('version-number')
const featurePath = '/v1/admin/feature-policy'
const featureForm = byId('feature-form'), featureStatus = byId('feature-status')
let featureRevision, savedRules, featureFields = []
const axisPanel = byId('axis-catalog-panel'), axisForm = byId('axis-catalog-form'), axisStatus = byId('axis-catalog-status')
const axisEntry = byId('axis-catalog-entry'), axisFile = byId('axis-catalog-file'), axisDescription = byId('axis-catalog-description')
const axisItems = byId('axis-catalog-items')
const axisSave = byId('axis-catalog-save'), axisReload = byId('axis-catalog-reload'), axisRemove = byId('axis-catalog-remove')
const axisAdminPath = '/v1/admin/axis-catalog'
const sections = { dsl: byId('dsl-panel'), axes: axisPanel, legal: legalPanel, versions: byId('version-panel'), features: byId('feature-panel'), credits: byId('credits-panel') }
const navigation = [...document.querySelectorAll('[data-admin-section]')]
const roleData = new Map()
let token = '', current, draft = [], activeId = null, replacingId = null, busy = false
let publishedLegal
let publishedVersion
let axes, editingAxis
let activeSection = 'dsl'
const rolePath = role => '/v1/admin/dsl-catalog/' + encodeURIComponent(role)
const dirty = () => current && JSON.stringify(draft) !== JSON.stringify(current.entries)
const legalDirty = () => publishedLegal && (legalTerms.value !== publishedLegal.terms || legalPrivacy.value !== publishedLegal.privacy)
const selectedVersion = () => versionMode.value === 'off' ? null : versionNumber.value.trim()
const versionDirty = () => publishedVersion && (versionMode.value !== publishedVersion.mode || selectedVersion() !== publishedVersion.version)
const featureDirty = () => featureRevision && JSON.stringify(featureRules()) !== savedRules
const axisDirty = () => axes && (axisFile.files.length > 0 || axisDescription.value !== (editingAxis?.description ?? ''))

function renderNavigation() {
    const drafts = { dsl: dirty(), axes: axisDirty(), legal: legalDirty(), versions: versionDirty(), features: featureDirty(), credits: creditsDirty() }
    for (const button of navigation) {
        button.disabled = busy
        const unsaved = Boolean(drafts[button.dataset.adminSection])
        button.toggleAttribute('data-dirty', unsaved)
        if (unsaved) button.setAttribute('aria-description', '草稿')
        else button.removeAttribute('aria-description')
    }
}

function renderAxisCatalog() {
    axisReload.disabled = busy
    axisEntry.disabled = axisFile.disabled = axisDescription.disabled = busy || !axes
    axisRemove.disabled = busy || !editingAxis
    axisSave.disabled = busy || !axisDirty() || (!editingAxis && !axisFile.files.length)
    for (const button of axisItems.querySelectorAll('[data-axis-entry]')) {
        button.disabled = busy
        button.setAttribute('aria-pressed', String(button.dataset.axisEntry === (editingAxis?.id ?? '')))
    }
}

function renderLegal() {
    legalReload.disabled = busy
    legalTerms.disabled = legalPrivacy.disabled = busy || !publishedLegal
    legalSave.disabled = busy || !legalDirty()
}

function renderVersion() {
    byId('version-reload').disabled = busy
    versionMode.disabled = busy || !publishedVersion
    byId('version-field').hidden = versionMode.value === 'off'
    versionNumber.disabled = versionMode.disabled || versionMode.value === 'off'
    byId('version-save').disabled = busy || !versionDirty()
}

async function request(path, body, method = body ? 'PUT' : 'GET') {
    const response = await fetch(path, { method, cache: 'no-store',
        headers: { Authorization: 'Bearer ' + token, ...(body ? { 'Content-Type': 'application/json' } : {}) },
        ...(body ? { body: JSON.stringify(body) } : {}) })
    const data = await response.json()
    if (!response.ok) throw Error(data.error?.message || 'HTTP ' + response.status)
    return data
}

function makeButton(label, action, className = '') {
    const button = document.createElement('button')
    button.type = 'button'
    button.className = className
    button.textContent = label
    button.disabled = busy
    button.addEventListener('click', action)
    return button
}

function render() {
    renderCredits()
    renderLegal()
    renderVersion()
    renderFeatures()
    renderAxisCatalog()
    renderNavigation()
    roles.disabled = busy
    reload.disabled = add.disabled = busy || !current
    publish.disabled = busy || !dirty()
    if (!current) return
    byId('role-name').textContent = roleData.get(current.character).name
    byId('revision').textContent = current.revision ? '已发布 · 第 ' + current.revision + ' 版 · ' +
        new Date(current.publishedAt).toLocaleString('zh-CN') : '未发布'
    if (dirty()) byId('revision').textContent += ' · 草稿 ' + draft.length + ' 项'
    const original = new Map(current.entries.map(entry => [entry.id, entry]))
    entries.replaceChildren(...draft.map(entry => {
        const li = document.createElement('li'), heading = document.createElement('div')
        const select = makeButton(entry.document.name, () => { activeId = entry.id; render() }, 'entry-title')
        select.setAttribute('aria-pressed', String(activeId === entry.id))
        heading.append(select)
        if (JSON.stringify(original.get(entry.id)) !== JSON.stringify(entry)) {
            const badge = document.createElement('span')
            badge.className = 'entry-status'
            badge.textContent = '草稿'
            heading.append(badge)
        }
        const actions = document.createElement('div')
        actions.className = 'entry-actions'
        actions.append(
            makeButton('替换 JSON', () => chooseFile(entry.id)),
            makeButton('删除', () => {
                if (!window.confirm('删除「' + entry.document.name + '」？')) return
                draft = draft.filter(item => item.id !== entry.id)
                if (activeId === entry.id) activeId = draft[0]?.id
                render()
            }, 'danger')
        )
        li.append(heading, actions)
        return li
    }))
    const entry = draft.find(dsl => dsl.id === activeId)
    byId('preview-title').textContent = entry ? entry.document.name + ' · 源码' : '源码'
    source.textContent = entry?.document.source || ''
}

async function perform(action, output = status) {
    if (busy) return
    busy = true
    unlock.querySelector('button').disabled = true
    output.textContent = ''
    render()
    try { await action() }
    catch (error) { output.textContent = error.message }
    finally {
        busy = false
        unlock.querySelector('button').disabled = false
        render()
    }
}

function showCatalog(catalog) {
    current = catalog
    draft = [...catalog.entries]
    activeId = draft[0]?.id
    roles.value = current.character
}

unlock.addEventListener('submit', event => {
    event.preventDefault()
    void perform(async () => {
        token = tokenInput.value.trim()
        try {
            const data = await request('/v1/admin/dsl-catalog')
            data.roles.sort((a, b) => a.name.localeCompare(b.name, 'zh-CN'))
            roleData.clear()
            roles.replaceChildren(...data.roles.map(role => {
                roleData.set(role.id, role)
                return new Option(role.name + (role.count ? ' · ' + role.count : ''), role.id)
            }))
            const role = data.roles.find(role => role.count) ?? data.roles[0]
            showCatalog(await request(rolePath(role.id)))
        } catch (error) { token = ''; throw error }
        tokenInput.value = ''
        unlock.hidden = true
        workspace.hidden = false
        // The role selector remains disabled until perform() finishes.
        requestAnimationFrame(() => roles.focus())
    }, byId('unlock-status'))
})

async function loadRole(role) {
    if (dirty() && !window.confirm('放弃未发布的更改？')) {
        roles.value = current.character
        return
    }
    await perform(async () => {
        try { showCatalog(await request(rolePath(role))) }
        catch (error) { roles.value = current.character; throw error }
    })
}

roles.addEventListener('change', () => loadRole(roles.value))
reload.addEventListener('click', () => loadRole(current.character))

function chooseFile(id = null) {
    replacingId = id
    file.click()
}
add.addEventListener('click', () => chooseFile())
file.addEventListener('change', () => {
    const selected = file.files[0], replacement = replacingId
    file.value = ''
    if (!selected || !current) return
    void perform(async () => {
        if (selected.size > 524288) throw Error('请求内容过大')
        const data = JSON.parse(await selected.text())
        if (data?.format !== 'mona-dsl-entry' || data.version !== 1) throw Error('kuutar_dsl 文件格式或版本不受支持')
        const document = data.document
        if (document?.character !== current.character) throw Error('kuutar_dsl 条目的角色与当前角色不一致')
        if (typeof document.name !== 'string' || !document.name.trim() || typeof document.source !== 'string' || !document.source.trim()) {
            throw Error('kuutar_dsl 条目缺少名称或源码')
        }
        const entry = { id: replacement || crypto.randomUUID(), document }
        draft = replacement ? draft.map(item => item.id === replacement ? entry : item) : [...draft, entry]
        activeId = entry.id
    })
})

publish.addEventListener('click', () => {
    if (!dirty() || !window.confirm('发布「' + roleData.get(current.character).name + '」的 ' + draft.length + ' 项手法？')) return
    void perform(async () => {
        showCatalog(await request('/v1/dsl-catalog/' + encodeURIComponent(current.character), { revision: current.revision, entries: draft }))
        const role = roleData.get(current.character)
        roles.selectedOptions[0].textContent = role.name + (draft.length ? ' · ' + draft.length : '')
        status.textContent = '已发布 · 第 ' + current.revision + ' 版'
    })
})

function creditsContent() {
    const content = { intro: creditsIntro.value }
    for (const { key, list } of creditGroups) {
        content[key] = [...list.children].map(row => {
            const [name, badge, tone] = row.querySelectorAll('input, select')
            return badge ? { name: name.value, badge: badge.value, badgeTone: tone.value } : { name: name.value }
        })
    }
    return content
}

function creditsDirty() {
    return creditsRevision && JSON.stringify(creditsContent()) !== savedCredits
}

function renderCredits() {
    byId('credits-reload').disabled = busy
    byId('credits-save').disabled = busy || !creditsDirty()
    creditsIntro.disabled = busy || !creditsRevision
    for (const { add, count, list } of creditGroups) {
        add.disabled = creditsIntro.disabled
        count.textContent = list.childElementCount + ' 位'
        for (const row of list.children) {
            for (const field of row.querySelectorAll('input, select, button')) field.disabled = busy
            const [up, down] = row.querySelectorAll('button')
            up.disabled = busy || !row.previousElementSibling
            down.disabled = busy || !row.nextElementSibling
        }
    }
}

function editCredits() {
    creditsStatus.textContent = ''
    renderCredits()
    renderNavigation()
}

function creditRow(group, person) {
    const row = byId('credits-person').content.firstElementChild.cloneNode(true)
    const [name, badge, tone] = row.querySelectorAll('input, select')
    if (person) name.value = person.name
    if (group.key !== 'sponsors') {
        badge.remove()
        tone.remove()
    } else if (person) {
        badge.value = person.badge
        tone.value = person.badgeTone
    }
    const [up, down, remove] = row.querySelectorAll('button')
    up.addEventListener('click', () => { row.previousElementSibling.before(row); editCredits(); name.focus() })
    down.addEventListener('click', () => { row.nextElementSibling.after(row); editCredits(); name.focus() })
    remove.addEventListener('click', () => {
        const neighbor = row.nextElementSibling || row.previousElementSibling
        row.remove()
        editCredits()
        ;(neighbor?.querySelector('input') || group.add).focus()
    })
    return row
}

function showCredits({ revision, content }) {
    creditsRevision = revision
    creditsIntro.value = content.intro
    for (const group of creditGroups) {
        group.list.replaceChildren(...content[group.key].map(person => creditRow(group, person)))
    }
    savedCredits = JSON.stringify(creditsContent())
}

function loadCredits() {
    if (creditsDirty() && !window.confirm('放弃未发布的更改？')) return
    void perform(async () => { showCredits(await request(creditsPath)) }, creditsStatus)
}

for (const group of creditGroups) {
    group.add.addEventListener('click', () => {
        const row = creditRow(group)
        group.list.append(row)
        editCredits()
        row.querySelector('input').focus()
    })
}
byId('credits-reload').addEventListener('click', loadCredits)
creditsForm.addEventListener('input', editCredits)
creditsForm.addEventListener('submit', event => {
    event.preventDefault()
    if (!creditsDirty()) return
    const empty = [...creditsForm.querySelectorAll('li input:first-child')].find(input => !input.value.trim())
    if (empty) {
        creditsStatus.textContent = '请填写姓名'
        empty.focus()
        return
    }
    void perform(async () => {
        showCredits(await request(creditsPath, { revision: creditsRevision, content: creditsContent() }))
        creditsStatus.textContent = '已保存'
    }, creditsStatus)
})

function showLegal(documents) {
    publishedLegal = documents
    legalTerms.value = documents.terms
    legalPrivacy.value = documents.privacy
}

function loadLegal() {
    if (legalDirty() && !window.confirm('放弃未发布的更改？')) return
    void perform(async () => { showLegal(await request(legalPath)) }, legalStatus)
}

legalReload.addEventListener('click', loadLegal)
legalForm.addEventListener('input', () => { renderLegal(); renderNavigation() })
legalForm.addEventListener('submit', event => {
    event.preventDefault()
    if (!legalDirty()) return
    void perform(async () => {
        showLegal(await request(legalPath, { revision: publishedLegal.revision, terms: legalTerms.value, privacy: legalPrivacy.value }))
        legalStatus.textContent = '已保存'
    }, legalStatus)
})

function showVersion(policy) {
    publishedVersion = policy
    versionMode.value = policy.mode
    versionNumber.value = policy.version ?? ''
    byId('version-current').textContent = [versionMode.selectedOptions[0].textContent, policy.version].filter(Boolean).join(' · ')
}

function loadVersion() {
    if (versionDirty() && !window.confirm('放弃未发布的更改？')) return
    void perform(async () => { showVersion(await request(versionPath)) }, versionStatus)
}

byId('version-reload').addEventListener('click', loadVersion)
versionForm.addEventListener('input', () => {
    versionStatus.textContent = ''
    renderVersion()
    renderNavigation()
})
versionForm.addEventListener('submit', event => {
    event.preventDefault()
    if (!versionDirty()) return
    void perform(async () => {
        showVersion(await request(versionPath, {
            revision: publishedVersion.revision, mode: versionMode.value, version: selectedVersion(),
        }))
        versionStatus.textContent = '已保存'
    }, versionStatus)
})

function featureRules() {
    return featureFields.filter(field => field.toggle.checked).map(({feature, platform, lower, upper}) => ({
        feature, platform, min: lower.value.trim() || null, max: upper.value.trim() || null,
    }))
}

function renderFeatures() {
    byId('feature-reload').disabled = busy
    byId('feature-save').disabled = busy || !featureDirty()
    for (const { toggle, bounds, lower, upper } of featureFields) {
        toggle.disabled = busy
        bounds.hidden = !toggle.checked
        lower.disabled = upper.disabled = busy || !toggle.checked
    }
}

function showFeatures({revision, features, rules}) {
    featureFields = []
    featureForm.replaceChildren(...features.map(({id: feature, name}) => {
        const row = document.createElement('section')
        row.className = 'feature-row'
        const heading = document.createElement('h2')
        heading.textContent = name
        row.append(heading)
        for (const [platform, label] of [['windows', 'Windows'], ['android', 'Android']]) {
            const rule = rules.find(item => item.feature === feature && item.platform === platform)
            const block = byId('feature-platform').content.firstElementChild.cloneNode(true)
            const [toggle, lower, upper] = block.querySelectorAll('input')
            block.querySelector('span').textContent = '停用 ' + label
            toggle.setAttribute('aria-label', name + ' · 停用 ' + label)
            toggle.checked = Boolean(rule)
            lower.value = rule?.min ?? ''
            upper.value = rule?.max ?? ''
            featureFields.push({feature, platform, toggle, lower, upper, bounds: block.querySelector('.feature-bounds')})
            row.append(block)
        }
        return row
    }))
    featureRevision = revision
    savedRules = JSON.stringify(featureRules())
    byId('feature-current').textContent = '已生效 · 第 ' + revision + ' 版 · ' + rules.length + ' 条停用规则'
}

function loadFeatures() {
    if (featureDirty() && !window.confirm('放弃未发布的更改？')) return
    void perform(async () => { showFeatures(await request(featurePath)) }, featureStatus)
}

byId('feature-reload').addEventListener('click', loadFeatures)
featureForm.addEventListener('input', () => {
    featureStatus.textContent = ''
    renderFeatures()
    renderNavigation()
})
featureForm.addEventListener('submit', event => {
    event.preventDefault()
    if (!featureDirty()) return
    void perform(async () => {
        showFeatures(await request(featurePath, {revision: featureRevision, rules: featureRules()}))
        featureStatus.textContent = '已保存'
    }, featureStatus)
})

function editAxis(entry) {
    editingAxis = entry
    axisEntry.value = entry?.id ?? ''
    axisDescription.value = entry?.description ?? ''
    axisFile.value = ''
    renderAxisCatalog()
    renderNavigation()
}

function showAxes(entries, selectedId) {
    axes = entries
    axisEntry.replaceChildren(new Option('新建下发', ''), ...axes.map(entry => new Option(entry.title, entry.id)))
    axisItems.replaceChildren(...[undefined, ...axes].map(entry => {
        const li = document.createElement('li')
        const button = makeButton(entry?.title ?? '新建下发', () => chooseAxis(entry), 'entry-title')
        button.dataset.axisEntry = entry?.id ?? ''
        li.append(button)
        return li
    }))
    editAxis(axes.find(entry => entry.id === selectedId))
}

function loadAxes() {
    if (axisDirty() && !window.confirm('放弃未发布的更改？')) return
    void perform(async () => {
        showAxes((await request(axisAdminPath)).entries, editingAxis?.id)
    }, axisStatus)
}

axisReload.addEventListener('click', loadAxes)
function chooseAxis(entry) {
    if (entry === editingAxis) return
    if (axisDirty() && !window.confirm('放弃未发布的更改？')) {
        axisEntry.value = editingAxis?.id ?? ''
        return
    }
    editAxis(entry)
}
axisEntry.addEventListener('change', () => chooseAxis(axes.find(entry => entry.id === axisEntry.value)))
function updateAxisControls() { renderAxisCatalog(); renderNavigation() }
axisForm.addEventListener('input', updateAxisControls)
axisFile.addEventListener('change', updateAxisControls)
axisForm.addEventListener('submit', event => {
    event.preventDefault()
    if (axisSave.disabled) return
    void perform(async () => {
        const selected = axisFile.files[0]
        const change = { description: axisDescription.value }
        if (selected) change.axis = JSON.parse(await selected.text())
        const saved = editingAxis
            ? await request(`${axisAdminPath}/${editingAxis.id}`, { ...change, revision: editingAxis.revision })
            : await request(axisAdminPath, change, 'POST')
        showAxes([saved, ...axes.filter(entry => entry.id !== saved.id)], saved.id)
        axisStatus.textContent = '已发布'
    }, axisStatus)
})
axisRemove.addEventListener('click', () => {
    if (!editingAxis || !window.confirm('删除「' + editingAxis.title + '」？')) return
    void perform(async () => {
        const { id, revision } = editingAxis
        await request(`${axisAdminPath}/${id}`, { revision }, 'DELETE')
        showAxes(axes.filter(entry => entry.id !== id))
        axisStatus.textContent = '已下架'
    }, axisStatus)
})

for (const button of navigation) {
    button.addEventListener('click', () => {
        const next = button.dataset.adminSection
        if (busy || next === activeSection) return
        activeSection = next
        for (const [id, panel] of Object.entries(sections)) panel.hidden = id !== next
        for (const item of navigation) item.removeAttribute('aria-current')
        button.setAttribute('aria-current', 'page')
        window.scrollTo(0, 0)
        sections[next].querySelector('h1').focus({ preventScroll: true })
        if (next === 'axes' && !axes) loadAxes()
        if (next === 'legal' && !publishedLegal) loadLegal()
        if (next === 'credits' && !creditsRevision) loadCredits()
        if (next === 'versions' && !publishedVersion) loadVersion()
        if (next === 'features' && !featureRevision) loadFeatures()
    })
}
window.addEventListener('beforeunload', event => {
    if (dirty() || legalDirty() || creditsDirty() || axisDirty() || versionDirty() || featureDirty()) { event.preventDefault(); event.returnValue = true }
})
