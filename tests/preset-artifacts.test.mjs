import test from 'node:test'
import assert from 'node:assert/strict'
import { mergePresetArtifacts, presetArtifacts } from '../src/import/preset-artifacts.mjs'
import { captureImportState, appendImportRecord, undoImportRecord } from '../src/import/import-history.mjs'

const uid = '111111111'
const catalog = { artifacts: { scarletProof: {} } }
const flower = { id: 10, setName: 'scarletProof', level: 0, position: 'flower', star: 5,
    mainTag: { name: 'lifeStatic', value: 717 },
    normalTags: [{ name: 'critical', value: .039 }, { name: 'criticalDamage', value: .078 }, { name: 'attackPercentage', value: .058 }],
    unactivatedTags: [{ name: 'recharge', value: .065 }] }
const entry = piece => ({ item: { artifactIds: [piece.id,-1,-1,-1,-1] }, artifacts: [piece] })

function destination() {
    const data = { entries: [], snapshots: {}, uidArtifactIds: {} }, presets = {}, inventory = new Map()
    const updateArtifact = (id, piece) => Object.assign(inventory.get(id), piece)
    const draft = { roster: { data: { value: data } }, presets: { presets: { value: presets } },
        inventory: { artifacts: { value: inventory }, updateArtifact, addArtifact(piece) {
            const id = 1000 + inventory.size
            inventory.set(id, { ...piece, id })
            return id
        } } }
    return { data, inventory, presets, updateArtifact, importPieces: pieces =>
        mergePresetArtifacts(uid, presetArtifacts(pieces.map(entry), catalog), draft) }
}

test('角色预设的同一件装备只读取一次，拒绝编号冲突、无效词条和凭据', () => {
    assert.deepEqual(presetArtifacts([entry(flower), entry(structuredClone(flower))], catalog), [flower])
    assert.throws(() => presetArtifacts([entry(flower), entry({ ...flower, level: 1 })], catalog), /不同圣遗物/)
    assert.throws(() => presetArtifacts([entry({ ...flower, mainTag: null })], catalog), /词条无效/)
    assert.throws(() => presetArtifacts([entry({ ...flower, cookie: 'synthetic' })], catalog), /不应传输/)
})

test('角色预设复用无归属的散件，保留同词条副本，不借用其他 UID 的装备', () => {
    const dest = destination()
    for (const id of [70, 71]) dest.inventory.set(id, { ...flower, id })
    dest.data.uidArtifactIds['222222222'] = [70]
    const pieces = [flower, { ...flower, id: 11 }]
    const mapping = dest.importPieces(pieces)
    assert.equal(mapping.get(10), 71)
    assert.notEqual(mapping.get(11), 70)
    assert.notEqual(mapping.get(11), 71)
    assert.deepEqual(dest.importPieces(pieces), mapping)
    assert.equal(dest.inventory.size, 3)
})

test('角色预设的零级和四级预览复用原编号，保留锁定并可撤销校正', () => {
    const preview = { ...flower, level: 4, normalTags: [...flower.normalTags, ...flower.unactivatedTags], unactivatedTags: [] }
    for (const reverse of [false, true]) {
        const dest = destination()
        const saved = { ...structuredClone(reverse ? flower : preview), id: 9000, omit: true }
        dest.inventory.set(saved.id, structuredClone(saved))
        dest.data.uidArtifactIds[uid] = [saved.id]
        const before = captureImportState(dest.data, dest.presets, dest.inventory)
        const mapping = dest.importPieces([reverse ? preview : flower])
        assert.equal(mapping.get(10), saved.id)
        assert.equal(dest.inventory.get(saved.id).level, 0)
        assert.equal(dest.inventory.get(saved.id).normalTags.length, 3)
        assert.equal(dest.inventory.get(saved.id).omit, true)
        const data = appendImportRecord(dest.data, before, dest.presets, dest.inventory, { source: 'synthetic.json', uids: [uid] })
        undoImportRecord(data.importRecords[0].id, { ...dest, data })
        assert.deepEqual(dest.inventory.get(saved.id), saved)
    }
})
