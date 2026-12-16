// Bind the desktop origin only while the isolated WebView2 host is running.
// A busy port fails the probe before any process is started.
import assert from 'node:assert/strict'
import { execFileSync, spawn } from 'node:child_process'
import { randomUUID } from 'node:crypto'
import { once } from 'node:events'
import { lstatSync, mkdtempSync, readdirSync, readFileSync, realpathSync } from 'node:fs'
import { rm } from 'node:fs/promises'
import { createServer } from 'node:http'
import { basename, dirname, extname, join, sep } from 'node:path'
import { fileURLToPath } from 'node:url'

const adapter = Number(process.argv[2])
assert.ok(Number.isInteger(adapter) && adapter >= 0)
const cache = realpathSync(fileURLToPath(new URL('../../.cache/test/native-transport/', import.meta.url)))
const site = process.argv.includes('--page')
const web = join(cache, site ? 'site' : 'dist')
const prefix = '/' + randomUUID() + '/'
const page = prefix + '?adapter=' + adapter
const files = new Map([[page, ['text/html', 'index.html']]])
if (site) {
    const types = new Map([
        ['.js','text/javascript'],['.css','text/css'],['.json','application/json'],
        ['.svg','image/svg+xml'],['.webp','image/webp'],['.png','image/png'],
        ['.jpg','image/jpeg'],['.ico','image/x-icon'],['.woff2','font/woff2'],['.woff','font/woff'],
    ])
    for (const file of readdirSync(web, {recursive:true})) {
        const path = join(web, file)
        const mime = types.get(extname(file))
        if (!mime || !lstatSync(path).isFile() || !realpathSync(path).startsWith(web+sep)) continue
        files.set('/' + file.split(sep).map(encodeURIComponent).join('/'), [mime,file])
    }
} else for (const [url, resource] of [
    [prefix + 'cases.json', ['application/json', 'cases.json']],
    [prefix + 'probe.js', ['text/javascript', 'probe.js']],
    [prefix + 'LICENSE.miao', ['text/plain', 'LICENSE.miao']],
]) files.set(url, resource)
const report = Promise.withResolvers()
const server = createServer(async (req, res) => {
    try {
        if (req.method === 'GET' && files.has(req.url)) {
            const [mime, name] = files.get(req.url)
            let text = readFileSync(join(web, name))
            if (name === 'index.html') {
                text = text.toString('utf8')
                text += `<script>
const poll=setInterval(() => {
    if (window.nativeProbe) {
        clearInterval(poll)
        fetch('${prefix}result', {method:'POST', body:JSON.stringify(window.nativeProbe)})
    }
}, 40)
</script>`
            }
            res.setHeader('Content-Type', mime.startsWith('text/') ? mime + '; charset=utf-8' : mime)
            res.setHeader('Cache-Control', 'no-store')
            res.end(text)
        } else if (req.method === 'POST' && req.url === prefix + 'result') {
            const parts = []
            for await (const chunk of req) parts.push(chunk)
            res.end('ok')
            report.resolve(JSON.parse(Buffer.concat(parts)))
        } else {
            res.writeHead(404).end()
        }
    } catch (error) {
        res.destroy()
        report.reject(error)
    }
})
server.listen(47504, '127.0.0.1')
await once(server, 'listening')
const profile = mkdtempSync(join(cache, 'webview-'))
const launched = Date.now()
const started = performance.now()
const child = spawn(join(cache, 'target/release/mona-tauri.exe'), [], {
    cwd: cache, windowsHide: true, stdio: ['pipe', 'inherit', 'inherit'],
    env: { ...process.env, WEBVIEW2_USER_DATA_FOLDER: profile, KUUTAR_PROBE_URL: 'http://127.0.0.1:47504' + page,
        ...(site ? { KUUTAR_PROBE_PAGE:'1' } : {}) },
})
const closed = once(child, 'close')
child.once('error', report.reject)
child.once('exit', code => report.reject(Error('WebView2 exited ' + code)))
const timer = setTimeout(() => report.reject(Error('WebView2 probe timed out')), 90000)
try {
    const result = await report.promise
    if (result.ok) result.ready_ms = result.ready_epoch_ms - launched
    delete result.ready_epoch_ms
    result.elapsed_ms = +(performance.now() - started).toFixed(2)
    result.peak_working_set_bytes = Number(execFileSync('powershell.exe',
        ['-NoProfile', '-Command', '(Get-Process -Id ' + child.pid + ').PeakWorkingSet64'],
        { windowsHide: true, encoding: 'utf8' }).trim())
    console.log(JSON.stringify(result))
    assert.equal(result.ok, true)
} finally {
    clearTimeout(timer)
    if (child.pid && child.exitCode === null) child.stdin.end('\n')
    await closed
    server.closeAllConnections()
    server.close()
    const target = realpathSync(profile)
    assert.equal(dirname(target), cache)
    assert.equal(basename(target), basename(profile))
    // The renderer may still be releasing its files after the host exits.
    await rm(target, { recursive: true, force: true, maxRetries: 12, retryDelay: 220 })
}
