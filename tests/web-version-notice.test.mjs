import test from 'node:test'
import assert from 'node:assert/strict'
import {readFile} from 'node:fs/promises'
import {fileURLToPath} from 'node:url'
import {shouldShowWebVersionNotice} from '../src/platform/web-version.mjs'
import {createLocalServer} from '../server/local.mjs'

test('8082 previews the browser restriction during development', () => {
    assert.equal(shouldShowWebVersionNotice({development: true, port: '8082'}), true)
    assert.equal(shouldShowWebVersionNotice({development: true, port: '8080'}), false)
})

test('production web sessions show the migration notice', () => {
    assert.equal(shouldShowWebVersionNotice({development: false, native: false, tauri: false}), true)
})

test('the local Node launcher, Tauri and native Android skip the browser restriction', () => {
    assert.equal(shouldShowWebVersionNotice({localProgram: true, development: true, port: '8082'}), false)
    assert.equal(shouldShowWebVersionNotice({localProgram: true, development: false}), false)
    assert.equal(shouldShowWebVersionNotice({native: false, tauri: true}), false)
    assert.equal(shouldShowWebVersionNotice({native: true, tauri: false}), false)
})

test('the local launcher marks the entry HTML without changing the shared build', async t => {
    const root = fileURLToPath(new URL('../public/', import.meta.url))
    const server = createLocalServer({root, credentialStore: {}})
    await new Promise(resolve => server.listen(0, '127.0.0.1', resolve))
    t.after(() => new Promise(resolve => server.close(resolve)))
    const origin = `http://127.0.0.1:${server.address().port}`
    const marker = /<meta name="mona-local-program" content="true">/
    const entry = await fetch(origin)
    assert.equal(entry.status, 200)
    assert.match(await entry.text(), marker)
    assert.doesNotMatch(await readFile(new URL('../public/index.html', import.meta.url), 'utf8'), marker)
    const head = await fetch(origin, {method: 'HEAD'})
    assert.equal(head.status, 200)
    assert.equal(await head.text(), '')
})
