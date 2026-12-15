import { TEAM_ACTION_CATALOG } from '../../../beta-data/team-engine/action-catalog.mjs'

// Axis IDs belong to the saved library. Action IDs belong to the current
// timeline and survive drag, sorting and alternate constellation timings.
export const hasSelections = axis => !!axis && Object.hasOwn(axis, 'selections')

export function teamDevices(gpu) {
    return [
        {value:'cpu',label:'CPU 多线程'},
        ...gpu
            .filter(d => !d.unavailable && !d.software && d.double_precision && d.extended_doubles)
            .map(d => ({value:'gpu/'+d.index,label:'CPU＋GPU · '+d.name})),
    ]
}

export function sessionBackend(device) {
    if (device === 'cpu') return { compute_backend:'cpu' }
    return { compute_backend:'gpu', adapter:Number(device.slice('gpu/'.length)) }
}

export function copyAsNativeAxis(axis, id) {
    const copy = JSON.parse(JSON.stringify(axis))
    copy.id = id
    copy.title += '（副本）'
    copy.selections = []
    return copy
}

export function copyAction(axis, id) {
    const index = axis.timeline.findIndex(row => row.id === id)
    const source = axis.timeline[index]
    const ids = new Set(axis.timeline.map(item => item.id))
    let next = 1
    while (ids.has('action-' + next)) next++
    const copy = JSON.parse(JSON.stringify(source))
    copy.id = 'action-' + next
    axis.timeline.splice(index + 1, 0, copy)
    for (const saved of axis.selections.filter(item => item.action === id)) {
        axis.selections.push({ ...JSON.parse(JSON.stringify(saved)), action: copy.id })
    }
    return copy.id
}

export function clearActionSelections(axis, id) {
    if (hasSelections(axis)) axis.selections = axis.selections.filter(row => row.action !== id)
}

export function replaceTimeline(axis, rows) {
    if (hasSelections(axis)) {
        const next = new Map(rows.map(row => [row.id, row]))
        const unchanged = new Set(axis.timeline.filter(row => {
            const entry = next.get(row.id)
            return entry && entry.kind === row.kind && entry.actor === row.actor && entry.action === row.action
        }).map(row => row.id))
        axis.selections = axis.selections.filter(row => unchanged.has(row.action))
    }
    axis.timeline = rows
}

export const colors = { Cryo: '冰', Hydro: '水', Electro: '雷', Pyro: '火', Anemo: '风', Geo: '岩', Dendro: '草', Physical: '物理' }
const simple = { Melt: '融化', Vaporize: '蒸发', Superconduct: '超导', ElectroCharged: '感电', Burning: '燃烧', Overload: '超载' }
export function reactionLabel(reaction) {
    if (typeof reaction === 'string') return simple[reaction]
    if (reaction.Swirl) return colors[reaction.Swirl] + '扩散'
    if (reaction.Crystallize) return colors[reaction.Crystallize] + '结晶'
}

// Translate command IDs using the editor's existing action labels. A
// coordinated attack may belong to a different character than its command.
function commandLabels(axis) {
    const lookup = new Map(axis.timeline.filter(a => a.kind === 'action').map(a => {
        const role = axis.members.findIndex(member => member.slot === a.actor)
        const entry = TEAM_ACTION_CATALOG[axis.members[role].character].find(item => item.id === a.action)
        return [a.id, { role, label:entry.label }]
    }))
    return (hit, role) => {
        const command = lookup.get(hit.action)
        if (command?.role !== role || !/^[A-Za-z][A-Za-z0-9_]*$/.test(hit.label)) return hit
        return { ...hit, label: command.label }
    }
}

export function previewLabels(axis, preview) {
    const display = commandLabels(axis)
    return { ...preview, roles: preview.roles.map((r,i) => ({
        ...r, hits:r.hits.map(hit => display(hit,i)),
    })) }
}

export function traceLabels(axis, trace) {
    const display = commandLabels(axis)
    return { ...trace, events:trace.events.map(event => {
        if (!['applications', 'effects', 'hits'].includes(event.channel)) return event
        return { ...event, states:event.states.map(state => {
            const hit = state.value
            const value = { ...hit }
            if (event.channel === 'hits') value.label = display(hit,hit.role).label
            if (event.channel === 'applications') value.label = '施加' + colors[hit.element] + '元素'
            if (hit.reaction) value.label = reactionLabel(hit.reaction)
            const parts = []
            if (event.channel === 'hits') parts.push(colors[hit.element])
            if (hit.part != null) parts.push('第' + (hit.part + 1) + '段')
            if (hit.target != null) parts.push('目标 ' + (hit.target + 1))
            if (hit.targets?.length) parts.push('目标 ' + hit.targets.map(target => target + 1).join(' / '))
            if (event.channel === 'applications') parts.push(hit.gauge + 'U', hit.accepted ? '生效' : '未触发')
            value.eventContext = parts.join(' · ')
            return { ...state, value }
        }) }
    }) }
}

export const choiceKey = value => JSON.stringify(value)
const same = (a, b) => choiceKey(a) === choiceKey(b)
const conflicts = (a, b) => a === 'Melt' && b === 'Vaporize' || a === 'Vaporize' && b === 'Melt'

export function updateReaction(rows, action, part, reaction, checked) {
    const selected = rows.find(row => row.action === action && row.part === part)
    const before = selected?.reactions ?? []
    const reactions = before.filter(item => !same(item, reaction) && !(checked && conflicts(item, reaction)))
    if (checked) reactions.push(reaction)
    const next = rows.filter(row => row !== selected)
    if (reactions.length) next.push({ action, part, reactions })
    return next
}

export function reactionParts(compiled, action, selections) {
    const parts = new Map()
    const order = new Set()
    for (const segment of compiled?.segments ?? []) {
        if (segment.action !== action || order.has(segment.part)) continue
        order.add(segment.part)
        if (!segment.options.length) continue
        parts.set(segment.part, { ...segment, ordinal: order.size, chosen: [] })
    }
    // A build change can remove a segment or alter its element. A saved
    // selection remains visible so it can be cleared as well as restored.
    for (const row of selections.filter(row => row.action === action)) {
        const slot = parts.get(row.part) ?? { part:row.part, options:[] }
        slot.chosen = row.reactions
        slot.options = [...slot.options, ...row.reactions.filter(r => !slot.options.some(o => same(o,r)))]
        parts.set(row.part, slot)
    }
    return [...parts.values()]
}
