import assert from 'node:assert/strict'

// One skill contact can have a separate damage record for each enemy.
export function hitsByContact(rows, count, targets = [0, 1, 2]) {
    const groups = Map.groupBy(rows, hit => JSON.stringify([hit.eventId,hit.part]))
    assert.equal(groups.size, count)
    for (const [id, hits] of groups) {
        assert.deepEqual(hits.map(h => h.targetIds).sort(), targets.map(target => [target]), id)
        for (const hit of hits) {
            assert.equal(hit.analysis.target_count, 1, id)
            assert.equal(hit.time, hits[0].time, id)
        }
    }
    return [...groups.values()]
}
