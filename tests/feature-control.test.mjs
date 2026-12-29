import assert from 'node:assert/strict'
import test from 'node:test'
import { startFeatureControl, requireFeature } from '../src/platform/feature-control.mjs'
import { createNativeClient } from '../src/native/client.mjs'
import { cloudApi } from '../src/platform/cloud.mjs'
import { loadOnlineAxisCatalog } from '../src/platform/online-axis-catalog.mjs'
import { mysApi } from '../src/platform/mys-api.mjs'
import { createScoreWorkerClient } from '../src/algorithms/artifact-score/worker-client.mjs'

const disabled = { code: 'FEATURE_DISABLED', message: '该功能暂时不可用，请稍后再试。' }
const rule = feature => ({feature, platform:'windows', min:'8.0.9.0', max:'8.0.10.0'})
const offline = () => { throw new TypeError('synthetic offline') }
function device() {
    const store = new Map()
    const host = Object.assign(new EventTarget(), {
        localStorage: { getItem:key => store.get(key) ?? null, setItem:(key, value) => store.set(key,value) },
        document: new EventTarget(),
    })
    return { host, platform:'windows', version:'8.0.10.0', fetchImpl:offline, log:() => {} }
}

test('初次离线可用，断网重启沿用限制，联网恢复后旧响应和错误不再禁用', async t => {
    const options = device()
    let respond = offline
    options.fetchImpl = () => respond()
    let app = startFeatureControl(options)
    t.after(() => app.stop())
    const failures = [offline, () => { throw new DOMException('synthetic timeout','TimeoutError') },
        () => Response.json({revision:100,rules:[rule('search')]}, {status:503}),
        () => Response.json({revision:100,rules:[rule('search')],error:'synthetic failure'}),
        () => new Response('<html>bad gateway</html>'), () => Response.json({revision:101}),
        () => Response.json({revision:102,rules:[rule('search'), {feature:'joint'}]})]
    for (respond of failures) {
        await app.refresh()
        requireFeature('search')
    }
    respond = () => Response.json({revision:2, rules:[rule('search')]})
    await app.refresh()
    assert.throws(() => requireFeature('search'), disabled)
    app.stop()
    respond = offline
    app = startFeatureControl(options)
    assert.throws(() => requireFeature('search'), disabled)
    for (respond of [...failures, () => Response.json({revision:3,rules:[]}, {status:500})]) {
        await app.refresh()
        assert.throws(() => requireFeature('search'), disabled)
    }
    let release
    respond = () => new Promise(resolve => { release = resolve })
    const stale = app.refresh()
    respond = () => Response.json({revision:4,rules:[]})
    options.host.dispatchEvent(new Event('online'))
    await new Promise(resolve => setImmediate(resolve))
    requireFeature('search')
    release(Response.json({revision:3,rules:[rule('search')]}))
    await stale
    requireFeature('search')
    app.stop()
    respond = offline
    app = startFeatureControl(options)
    requireFeature('search')
})

test('十个功能独立拦截，已打开的页面拿到解除规则后可以直接重试', async t => {
    const ids = ['search','team_result','joint','dynamic_score','miyoushe','hoyolab','online-dsl','online-axis','sync','share']
    const payload = {revision:2, rules:ids.map(rule)}
    const app = startFeatureControl({...device(), fetchImpl: () => Response.json(payload)})
    t.after(() => app.stop())
    await app.refresh()
    const run = createNativeClient({ open:async () => ({run:async () => 'ok',close:async () => {}}) })
    for (const operation of ids.slice(0,4)) await assert.rejects(run({operation}), disabled)
    assert.equal(await run({operation:'panel'}), 'ok')
    assert.throws(() => createScoreWorkerClient(() => assert.fail()).run({}), disabled)
    for (const platform of ['miyoushe','hoyolab']) {
        await assert.rejects(mysApi('login','POST',{platform}), disabled)
        await assert.rejects(mysApi('accounts','POST',{platform, cookie:'synthetic'}), disabled)
        await assert.rejects(mysApi('poll','POST',undefined,platform), disabled)
        await assert.rejects(mysApi('import','POST',{uid:'123'},platform), disabled)
    }
    for (const path of ['v1/dsl-catalog/manifest','v1/profiles?includeDeleted=true','v1/cookie-vaults','v1/shares','v1/dsl-shares/abc']) {
        await assert.rejects(cloudApi(path), disabled)
    }
    await assert.rejects(loadOnlineAxisCatalog(), disabled)
    payload.revision++
    payload.rules = [rule('joint')]
    await app.refresh()
    assert.equal(await run({operation:'search'}), 'ok')
    await assert.rejects(run({operation:'joint'}), disabled)
    app.stop()
    const upgraded = startFeatureControl({...device(),version:'8.0.11.0',fetchImpl:() => Response.json(payload)})
    t.after(() => upgraded.stop())
    await upgraded.refresh()
    assert.equal(await run({operation:'joint'}), 'ok')
})
