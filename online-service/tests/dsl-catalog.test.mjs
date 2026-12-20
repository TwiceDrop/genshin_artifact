import assert from 'node:assert/strict'
import { randomUUID } from 'node:crypto'
import test from 'node:test'
import { fixture } from './helpers.mjs'
import { generateDsl, skillRows } from '../../src/algorithms/dsl-generator.mjs'
import characters from '../../src/assets/_gen_character.js'
import skillNames from '../../beta-data/dsl-skill-names.json' with { type: 'json' }

test('public DSL manifest covers all published roles and downloads only requested entries', async t => {
    const f = await fixture()
    t.after(() => f.close())
    const token = f.config.dslAdminToken = 'synthetic-admin-token'
    const base = '/v1/dsl-catalog/'
    const publish = async (character, revision, entries) => {
        const result = await f.request(base + character, { method:'PUT', token, body:{revision, entries} })
        assert.equal(result.status, 200, JSON.stringify(result.body))
    }
    const entry = character => ({ id:randomUUID(), document:{
        name:'合成手法', character, source:'result = 1', generator:null, weapon:null,
    } })
    const a = entry('Amber'), b = entry('Amber'), c = entry('Lisa')
    await publish('Amber', 0, [a,b])
    await publish('Lisa', 0, [c])
    const manifest = async () => (await f.request(base + 'manifest')).body.roles
    const roles = await manifest()
    assert.deepEqual(await manifest(), roles)
    assert.deepEqual(roles.map(role => role.character), ['Amber','Lisa'])
    assert.deepEqual(roles[0].entries.map(item => item.id), [a.id,b.id])
    assert.equal(JSON.stringify(roles).includes('result ='), false)
    const download = await f.request(base + 'batch?ids=' + [b.id,c.id].join(','))
    assert.deepEqual(download.body.entries, [{...b,revision:1},{...c,revision:1}])
    assert.equal((await f.request(base + 'batch?ids=x')).status, 400)

    b.document.source = 'result = 2'
    await publish('Amber', 1, [a,b])
    await publish('Lisa', 1, [])
    const [amber, lisa] = await manifest()
    assert.equal(amber.revision, 2)
    assert.equal(amber.entries[0].digest, roles[0].entries[0].digest)
    assert.notEqual(amber.entries[1].digest, roles[0].entries[1].digest)
    assert.deepEqual(lisa, {character:'Lisa', revision:2, entries:[]})
})

test('DSL catalogs require the admin token and preserve generated documents through updates', async t => {
    const f = await fixture()
    t.after(() => f.close())
    const token = 'synthetic-admin-token'
    const path = '/v1/dsl-catalog/Amber'
    const put = (body, adminToken = token) => f.request(path, { method:'PUT', body, token:adminToken,
        headers:{ Origin:f.base } })
    const anonymous = await f.request(path)
    assert.deepEqual(anonymous.body, { character:'Amber', revision:0, publishedAt:null, entries:[] })
    assert.equal((await put({ revision:0, entries:[] })).status, 503)
    f.config.dslAdminToken = token
    const player = await f.login()
    assert.equal((await put({ revision:0, entries:[] }, player.sessionToken)).status, 401)
    assert.equal((await f.request('/v1/admin/dsl-catalog')).status, 401)
    assert.ok((await f.request('/v1/admin/dsl-catalog', { token })).body.roles.some(role => role.id === 'Amber'))
    assert.equal((await fetch(f.base + '/admin/dsl')).status, 200)

    const { index, text, token:skill } = skillRows(characters.Amber, skillNames.Amber)[0]
    const generator = { character:'Amber', entries:[{ index, text, token:skill, reaction:'normal', value:'e', infusion:'None',
        params:Object.fromEntries(characters.Amber.configSkill.map(config => [config.name, config.default])),
        weight:1, count:1 }] }
    const document = { name:'合成手法', character:'Amber', source:generateDsl(generator), generator, weapon:null }
    const entry = { id:randomUUID(), document }
    const first = await put({ revision:0, entries:[entry] })
    assert.equal(first.status, 200, JSON.stringify(first.body))
    assert.equal(first.body.revision, 1)
    const downloaded = await f.request(path)
    assert.deepEqual(downloaded.body.entries, [entry])
    assert.equal(generateDsl(downloaded.body.entries[0].document.generator), document.source)

    const wrongRole = { ...entry, document:{ ...document, character:'Lisa' } }
    assert.equal((await put({ revision:1, entries:[wrongRole] })).status, 400)
    assert.equal((await put({ revision:1, entries:[entry, entry] })).status, 400)
    const mismatchedSource = { ...entry, document:{ ...document, source:'result = 123' } }
    assert.equal((await put({ revision:1, entries:[mismatchedSource] })).status, 400)
    assert.equal((await put({ revision:0, entries:[] })).status, 409)
    assert.equal((await f.request(path)).body.revision, 1)
    const second = await put({ revision:1, entries:downloaded.body.entries })
    assert.equal(second.body.revision, 2)
    const removed = await put({ revision:2, entries:[] })
    assert.deepEqual(removed.body.entries, [])
    assert.equal((await f.request(path)).body.revision, 3)
})
