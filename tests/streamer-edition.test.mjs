import test from 'node:test'
import assert from 'node:assert/strict'
import { mkdir, readFile, rm, writeFile } from 'node:fs/promises'
import { createMemoryHistory, createRouter } from 'vue-router'
import { createLocalServer } from '../server/local.mjs'

test('特供版只开放本地页面，旧链接返回首页，主线保留在线页面和整队计算', async () => {
    // 使用真实路由和导航守卫，用空页面替代依赖浏览器和 WASM 的页面。
    const source = (await readFile('src/router/router.js', 'utf8'))
        .replace(/^import .*$/gm, '')
        .replace('export default router;', 'return router')
    function routerFor(streamerEdition) {
        const bindings = {
            process: {env: {MONA_STREAMER_EDITION: streamerEdition}}, document: {},
            createWebHistory: createMemoryHistory, accountReady: Promise.resolve(),
            NewArtifactPlanPage: {}, ArtifactsPage: {}, AccountPage: {}, SetupPage: {},
            createRouter: options => createRouter({...options, routes: options.routes.map(route =>
                route.component ? {...route, component: {}} : route)}),
        }
        return new Function(...Object.keys(bindings), source)(...Object.values(bindings))
    }
    const local = routerFor(true), main = routerFor(false)
    for (const path of ['/login', '/online-account', '/feedback', '/team-optimization', '/credits']) {
        assert.ok(main.getRoutes().some(r => r.path === path))
        assert.ok(!local.getRoutes().some(r => r.path === path))
        await local.push(path)
        assert.equal(local.currentRoute.value.name, 'home')
    }
    await local.push('/import?type=artifact&code=sample')
    assert.equal(local.currentRoute.value.name, 'home')
    for (const path of ['/calculate', '/account', '/artifacts', '/uid-data', '/dsl-management', '/calculation-history', '/setup']) {
        await local.push(path)
        assert.equal(local.currentRoute.value.path, path)
    }
})

test('桌面服务从构建页面识别特供版，保留计算会话并移除在线接口', async t => {
    const root = '.cache/test/streamer-local-api'
    await mkdir(root, {recursive: true})
    t.after(() => rm(root, {recursive: true, force: true}))
    const template = await readFile('public/index.html', 'utf8')
    const marker = template.match(/<meta name="mona-streamer-edition"[^>]*>/)[0]
    for (const edition of [marker, '']) {
        await writeFile(root + '/index.html', '<head>' + edition + '</head>')
        const server = createLocalServer({root, updater: {status: () => ({phase: 'idle'})}})
        await new Promise(resolve => server.listen(0, '127.0.0.1', resolve))
        const request = (path, method = 'GET') => fetch('http://127.0.0.1:' + server.address().port + '/api/' + path,
            {method, headers: {'x-mona-local': '1'}})
        try {
            assert.ok((await (await request('calculation/session')).json()).id)
            assert.equal((await request('update/status')).status, edition ? 404 : 200)
            if (!edition) continue
            for (const path of ['cloud/config', 'patch/info', 'patch/overlay', 'mys/accounts', 'enka/1']) {
                assert.equal((await request(path)).status, 404, path)
            }
            for (const path of ['update/latest', 'update/install', 'patch/check', 'mys/login', 'usage-stats', 'feedback']) {
                assert.equal((await request(path, 'POST')).status, 404, path)
            }
        } finally {
            await new Promise(resolve => server.close(resolve))
        }
    }
})
