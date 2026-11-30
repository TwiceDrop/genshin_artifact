import test from 'node:test'
import assert from 'node:assert/strict'
import {readFile} from 'node:fs/promises'
import {fileURLToPath} from 'node:url'
import {shouldShowWebVersionNotice} from '../src/platform/web-version.mjs'
import {createLocalServer} from '../server/local.mjs'

test('development browser sessions skip the migration notice and restriction', () => {
    assert.equal(shouldShowWebVersionNotice({development: true, native: false, tauri: false}), false)
})

test('production web sessions show the migration notice', () => {
    assert.equal(shouldShowWebVersionNotice({development: false, native: false, tauri: false}), true)
})

test('Tauri and native Android skip the browser restriction', () => {
    assert.equal(shouldShowWebVersionNotice({native: false, tauri: true}), false)
    assert.equal(shouldShowWebVersionNotice({native: true, tauri: false}), false)
})

test('the production browser served by the local Node launcher shows the migration notice', async t => {
    const root = fileURLToPath(new URL('../public/', import.meta.url))
    const server = createLocalServer({root, credentialStore: {}})
    await new Promise(resolve => server.listen(0, '127.0.0.1', resolve))
    t.after(() => new Promise(resolve => server.close(resolve)))
    const origin = `http://127.0.0.1:${server.address().port}`
    const marker = /<meta name="mona-local-program" content="true">/
    const entry = await fetch(origin)
    assert.equal(entry.status, 200)
    const html = await entry.text()
    assert.match(html, marker)
    assert.equal(shouldShowWebVersionNotice({localProgram: marker.test(html), development: false, native: false, tauri: false}), true)
    assert.doesNotMatch(await readFile(new URL('../public/index.html', import.meta.url), 'utf8'), marker)
    const head = await fetch(origin, {method: 'HEAD'})
    assert.equal(head.status, 200)
    assert.equal(await head.text(), '')
})
