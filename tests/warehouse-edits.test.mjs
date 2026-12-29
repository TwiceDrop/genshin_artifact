import test from 'node:test'
import assert from 'node:assert/strict'
import { rosterEquipment } from '../src/import/character-summary.mjs'
import { retainRosterGear } from '../src/import/roster-equipment.mjs'
import { analyzeArtifactSubstats } from '../src/algorithms/artifact-substat-rolls.mjs'
import { detachWarehouseArtifacts, hasEquipmentLinks, mainStatWithinLimit, warehouseArtifactEdit }
    from '../src/import/warehouse-edits.mjs'

function fixture() {
    const ids = [7, -1, -1, 13, -1]
    const row = { key: 'hero', presetName: 'worn', uid: '000000001', artifactIds: [...ids],
        equippedArtifacts: [{ position: 'flower' }, { position: 'cup' }] }
    const data = {
        entries: [row], uidArtifactIds: { [row.uid]: [7, 13] },
        snapshots: { [row.uid]: { characters: [{ relics: [{ pos: 1 }, { pos: 4 }] }] } },
        rosterLoadouts: { hero: { original: [...ids], draft: [...ids], configs: [{ ids: [...ids] }] } }
    }
    const presets = { worn: { item: { artifactIds: [...ids] } }, custom: { item: { artifactIds: [...ids] } } }
    return { data, presets, groups: [{ dir: true }, { artifactIds: [7, null, null, 13, null] }] }
}

test('manual deletion unlinks the piece without restoring it when the character is used again', () => {
    const context = fixture(), { data, presets, groups } = context
    const row = data.entries[0], snapshots = structuredClone(data.snapshots)
    assert.equal(hasEquipmentLinks(context, { id: 7 }), true)
    detachWarehouseArtifacts(context, new Set([7]), { deleted: true })
    assert.equal(hasEquipmentLinks(context, { id: 7 }), false)
    assert.deepEqual(data.uidArtifactIds[row.uid], [13])
    assert.deepEqual(groups[1].artifactIds, [null, null, null, 13, null])
    assert.deepEqual(row.equippedArtifacts, [{ position: 'cup' }])
    const inventory = { artifacts: { value: new Map([[13, { id: 13, position: 'cup' }]]) }, addArtifact: assert.fail }
    const pieces = rosterEquipment(presets.worn.item.artifactIds, inventory.artifacts.value, row.equippedArtifacts)
    assert.deepEqual(retainRosterGear(data, presets, inventory, row, pieces), [-1, -1, -1, 13, -1])
    assert.deepEqual(data.snapshots, snapshots)
})

test('changing the slot of a worn goblet frees its old slot and retains ownership and game lock', () => {
    const context = fixture(), { data, presets, groups } = context
    const item = { id: 13, position: 'cup', equip: '凯亚', good: { location: 'Kaeya', lock: true, initialValues: {} }, normalTags: [] }
    const edit = warehouseArtifactEdit(item, { position: 'flower', normalTags: [] }, [0, 0])
    assert.equal(item.good.location, 'Kaeya')
    assert.equal(edit.good.location, '')
    assert.equal(edit.equip, '')
    assert.equal(edit.good.lock, true)
    detachWarehouseArtifacts(context, new Set([13]), { deleted: false })
    const expected = [7, -1, -1, -1, -1]
    assert.deepEqual(data.entries[0].artifactIds, expected)
    assert.deepEqual(presets.worn.item.artifactIds, expected)
    assert.deepEqual(presets.custom.item.artifactIds, expected)
    assert.deepEqual(data.rosterLoadouts.hero.configs[0].ids, expected)
    assert.deepEqual(groups[1].artifactIds, [7, null, null, null, null])
    assert.deepEqual(data.uidArtifactIds[data.entries[0].uid], [7, 13])
})

test('the main stat accepts the displayed cap and rejects blanks, zero, junk and excessive values', () => {
    for (const value of ['', ' ', '0', '-3', '46.6x', '466']) assert.equal(mainStatWithinLimit(value, '46.6'), false)
    assert.equal(mainStatWithinLimit('46.6', '46.6'), true)
    assert.equal(mainStatWithinLimit('4781', 4780), false)
})

test('manual upgrades update roll totals and retain initial values only for unchanged stats', () => {
    const item = { position: 'feather', star: 5, level: 4, good: { totalRolls: 4, initialValues: { hp: 299, critRate_: 3.9, def: 19 } },
        normalTags: [{ name: 'lifeStatic', value: 299 }, { name: 'critical', value: .039 },
            { name: 'defendStatic', value: 19 }, { name: 'elementalMastery', value: 23 }] }
    const draft = { position: 'feather', star: 5, level: 8,
        normalTags: [{ name: 'lifeStatic', value: 598 }, { name: 'critical', value: .027 }, ...item.normalTags.slice(2)] }
    const rows = ['HPFixed', 'CriticalRate', 'DEFFixed', 'ElementalMastery'].map((key, i) => ({ key, value: draft.normalTags[i].value }))
    const analysis = analyzeArtifactSubstats(5, 8, 'ATKFixed', rows)
    assert.equal(analysis.valid, true)
    const edit = warehouseArtifactEdit(item, draft, analysis.totalRange)
    assert.equal(edit.good.totalRolls, 5)
    assert.deepEqual(edit.good.initialValues, { def: 19 })
    assert.equal(warehouseArtifactEdit(item, draft, [5, 6]).good.totalRolls, undefined)
    assert.equal(item.good.totalRolls, 4)
})

test('activating the fourth stat preserves its initial value and clears the old pending slot', () => {
    const pending = { name: 'recharge', value: .065 }
    const item = { star: 5, level: 0, position: 'flower', good: { totalRolls: 3, initialValues: { enerRech_: 6.5 } },
        normalTags: [{ name: 'critical', value: .039 }, { name: 'criticalDamage', value: .078 },
            { name: 'elementalMastery', value: 23 }], unactivatedTags: [pending] }
    const draft = { star: 5, level: 4, position: 'flower', normalTags: [...item.normalTags, { ...pending }] }
    const edit = warehouseArtifactEdit(item, draft, [4, 4])
    assert.deepEqual(edit.unactivatedTags, [])
    assert.equal(edit.good.totalRolls, 4)
    assert.deepEqual(edit.good.initialValues, { enerRech_: 6.5 })
})
