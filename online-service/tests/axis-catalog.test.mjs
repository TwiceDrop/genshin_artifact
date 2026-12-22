import assert from 'node:assert/strict'
import test from 'node:test'
import { fixture } from './helpers.mjs'

const characters = ['Furina', 'Mona', 'Escoffier', 'Skirk']
const axis = {
    format: 'mona-action-axis', formatVersion: 1, id: 'synthetic-axis', title: '合成冰水轴', endHit: 'include',
    initialActiveSlot: 'member1', members: characters.map((character, index) => ({ slot: `member${index + 1}`, character })),
    timeline: [{ id: 'synthetic-step', kind: 'action', actor: 'member1', action: 'skill', timeMs: 0 }],
}

test('DSL admins publish, update and unlist axes while the public directory exposes summaries', async t => {
    const service = await fixture()
    t.after(() => service.close())
    const token = 'synthetic-dsl-admin-token'
    service.config.dslAdminToken = token
    const path = '/v1/axis-catalog', admin = '/v1/admin/axis-catalog'
    const description = '合成队伍描述'
    const request = { method: 'POST', body: { axis: { ...axis, inventory: 'synthetic-private-field' }, description } }

    assert.deepEqual((await service.request(path)).body, { entries: [] })
    assert.equal((await service.request(admin, request)).status, 401)
    const published = await service.request(admin, { ...request, token, headers: { Origin: service.base } })
    assert.equal(published.status, 201)
    const { id, revision } = published.body
    const publicList = await fetch(service.base + path, { headers: { Origin: 'https://synthetic.example.test' } })
    assert.equal(publicList.headers.get('access-control-allow-origin'), '*')
    assert.deepEqual(await publicList.json(), { entries: [published.body] })
    assert.deepEqual(published.body.characters, characters)
    assert.equal(published.body.description, description)
    assert.ok(!('axis' in published.body))
    assert.deepEqual((await service.request(`${path}/${id}`)).body, { axis })

    const selections = [{ action: 'synthetic-step', part: 'skill', reactions: ['ElectroCharged'] }]
    const edit = { method: 'PUT', token, body: { revision, description: '更新说明', axis: { ...axis, selections } } }
    const updated = await service.request(`${admin}/${id}`, edit)
    assert.equal(updated.status, 200)
    assert.equal(updated.body.description, '更新说明')
    assert.equal((await service.request(`${admin}/${id}`, edit)).status, 409)
    assert.deepEqual((await service.request(`${path}/${id}`)).body, { axis: { ...axis, selections } })
    assert.equal((await service.request(`${admin}/${id}`, { method: 'DELETE', token, body: { revision: updated.body.revision } })).status, 200)
    assert.equal((await service.request(`${path}/${id}`)).status, 404)
    assert.deepEqual((await service.request(path)).body, { entries: [] })
})
