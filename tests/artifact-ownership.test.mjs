import test from 'node:test'
import assert from 'node:assert/strict'
import { otherCharacterArtifactIds, protectedPresetArtifactIds, singleSearchReservedIds } from '../src/algorithms/artifact-ownership.mjs'

test('only the active game preset releases its own in-game equipment for single search', () => {
    const inventory = new Map([0,1,2,3,4,5,6].map(id => [id, {}]))
    const current = {key:'own', artifactIds:[0,1,2,3,4]}
    const groups = [
        {key:'own', choices:[
            {key:'current', game:true, ids:[0,1,2,3,5]},
            {key:'role:custom', game:false, ids:[1]},
            {key:'saved:other', game:false, ids:[2]},
        ]},
        {key:'other', choices:[{key:'current', game:true, ids:[3,6]}]},
    ]
    const selected = {own:['current','role:custom','saved:other'], other:['current']}
    const before = structuredClone({groups, selected})
    const reserved = entry => [...singleSearchReservedIds(groups, selected, entry, inventory)].sort()
    assert.deepEqual(reserved(current), [1,2,3,5,6])
    assert.deepEqual(reserved(undefined), [0,1,2,3,5,6])
    assert.deepEqual({groups, selected}, before)
})

test('explicit preset exclusions combine with ownership rules and follow the selected equipment IDs', () => {
    const inventory = new Map([0, 1, 2, 3, 4, 5].map(id => [id, {}]))
    const first = { ids: [0, 2, -1] }, second = { ids: [2, 3, 99] }
    const run = (excludedPresets, gameAllowed = true) => [...protectedPresetArtifactIds({
        entries: [{ uid: '1', key: 'other', artifactIds: [5] }], uid: '1', inventory, presets: [],
        character: 'Amber', enabled: true, customAllowed: true, gameAllowed, excludedPresets,
    })].sort()
    assert.deepEqual(run([first, second]), [0, 2, 3])
    assert.deepEqual(run([second], false), [2, 3, 5])
    second.ids = [4]
    assert.deepEqual(run([second]), [4])
})

test('two source permissions protect shared gear, exempt all own custom presets and use actual game equipment', () => {
    const inventory = new Map([0,1,2,3,4,5,6].map(id => [id, {id}]))
    const game = [{uid:'111111111',key:'own',artifactIds:[0]}, {uid:'111111111',key:'other',artifactIds:[1,2]}]
    const presets = [
        {item:{character:{name:'Amber'},artifactIds:[3]}},
        {item:{character:{name:'Amber'},artifactIds:[4]}},
        {item:{character:{name:'Lisa'},artifactIds:[2,5]}},
        {item:{character:{name:'Lisa'},miyousheKey:'other',artifactIds:[6]}},
    ]
    const run = (enabled, gameAllowed, customAllowed) => [...protectedPresetArtifactIds({
        entries:game, uid:'111111111', currentKey:'own', inventory, presets, character:'Amber',
        enabled, gameAllowed, customAllowed,
    })].sort()
    assert.deepEqual(run(false, true, true), [1,2,5])
    assert.deepEqual(run(true, false, false), [1,2,5])
    assert.deepEqual(run(true, true, false), [2,5])
    assert.deepEqual(run(true, false, true), [1,2])
    assert.deepEqual(run(true, true, true), [])
})

test('protect game equipment of other characters in the selected UID while retaining own and idle copies', () => {
    const inventory = new Map([0,1,2,3,4,5,6].map(id => [id,{id}]))
    const entries = [
        {uid:'111111111',key:'own',artifactIds:[0,1,-1,-1,-1]},
        {uid:'111111111',key:'other',artifactIds:[2,3,-1,-1,-1]},
        // Cross-UID imports can share deduplicated inventory IDs, including own items.
        {uid:'222222222',key:'foreign',artifactIds:[0,5,-1,-1,-1]},
    ]
    const reserved = otherCharacterArtifactIds(entries,'111111111','own',inventory)
    assert.deepEqual([...reserved],[2,3])
    assert.deepEqual([...inventory.keys()].filter(id => !reserved.has(id)),[0,1,4,5,6])
    assert.deepEqual([...otherCharacterArtifactIds(entries,'222222222','foreign',inventory)],[])
    // A manually selected, unimported character can use idle pieces only.
    assert.deepEqual([...otherCharacterArtifactIds(entries,'111111111',undefined,inventory)],[0,1,2,3])
    assert.equal(otherCharacterArtifactIds(entries,'',undefined,inventory).size,0)
})

test('protection follows imported IDs through sync, ignores deleted items and preserves equal-stat idle copies', () => {
    const inventory = new Map([[10,{id:10,stats:'identical'}],[11,{id:11,stats:'identical'}],[12,{id:12}]])
    const entry = {uid:'111111111',key:'other',artifactIds:[10,99,-1,null,undefined],presetName:'edited preset'}
    assert.deepEqual([...otherCharacterArtifactIds([entry],'111111111','own',inventory)],[10])
    entry.artifactIds = [12,-1,-1,-1,-1]
    assert.deepEqual([...otherCharacterArtifactIds([entry],'111111111','own',inventory)],[12])
    inventory.delete(12)
    assert.equal(otherCharacterArtifactIds([entry],'111111111','own',inventory).size,0)
})
