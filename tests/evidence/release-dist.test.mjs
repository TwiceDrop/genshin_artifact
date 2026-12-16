import test from 'node:test'
import assert from 'node:assert/strict'
import fs from 'node:fs'
import path from 'node:path'
import crypto from 'node:crypto'
import {createLocalServer} from '../../server/local.mjs'

const hash = bytes => crypto.createHash('sha256').update(bytes).digest('hex')
const fileHash = file => hash(fs.readFileSync(file))
const wasmSources = [
    'mona_wasm/pkg/mona_effect_bridge_progress.wasm',
    'mona_wasm/extension/mona_extension_bg_progress.wasm',
    'mona_wasm/dsl-expression/dsl-expression_bg.wasm',
    'beta-data/team-dps-native/native-graph.wasm',
    'beta-data/team-dps-native/extension-graph.wasm',
]

test('生产前端版本、内核文件与本机服务响应一致', async () => {
    const {displayVersion} = JSON.parse(fs.readFileSync('package.json','utf8'))
    const dist = path.resolve(process.env.MONA_RELEASE_DIST || 'dist')
    const index = fs.readFileSync(path.join(dist,'index.html'),'utf8')
    const scripts = fs.readdirSync(path.join(dist,'js')).filter(name => name.endsWith('.js'))
    assert.ok(scripts.some(name => fs.readFileSync(path.join(dist,'js',name),'utf8').includes(displayVersion)))
    const files = fs.readdirSync(dist,{recursive:true}).filter(name => name.endsWith('.wasm'))
    const hashes = new Set(files.map(name => fileHash(path.join(dist,name))))
    for(const source of wasmSources) assert.ok(hashes.has(fileHash(source)),source)

    const server = createLocalServer({root:dist})
    await new Promise((resolve,reject) => {
        server.once('error',reject)
        server.listen(0,'127.0.0.1',resolve)
    })
    try {
        const url = 'http://127.0.0.1:' + server.address().port
        const page = await fetch(url)
        assert.equal(page.status,200)
        const marker = '<meta name="mona-local-program" content="true">'
        assert.ok(index.includes('</head>'))
        assert.equal(await page.text(),index.replace('</head>',marker+'</head>'))
        for(const name of files) {
            const response = await fetch(url + '/' + name.split(path.sep).join('/'))
            assert.equal(response.status,200,name)
            assert.match(response.headers.get('content-type'),/application\/wasm/)
            assert.equal(hash(Buffer.from(await response.arrayBuffer())),fileHash(path.join(dist,name)),name)
        }
    } finally {
        server.closeAllConnections()
        await new Promise(resolve => server.close(resolve))
    }
})
