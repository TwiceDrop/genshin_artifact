// The compiled site remains unchanged in source-page. Only the isolated
// copy receives the local fixture and a network policy for the test.
import assert from 'node:assert/strict'
import { copyFileSync, cpSync, existsSync, lstatSync, readFileSync, readdirSync, writeFileSync } from 'node:fs'
import { join } from 'node:path'
import { fileURLToPath } from 'node:url'

const cache = fileURLToPath(new URL('../../.cache/test/native-transport/', import.meta.url))
const source = join(cache, 'source-page')
const site = join(cache, 'site')
const copy = (from, to) => cpSync(from, to, {
    recursive: true,
    filter: path => !path.endsWith('.wasm') && !lstatSync(path).isSymbolicLink(),
})
if (!existsSync(source)) copy(join(cache, '../kuutar-final/dist'), source)
assert(existsSync(join(source, 'index.html')))
copy(source, site)
assert(!readdirSync(site, {recursive: true}).some(name => name.endsWith('.wasm')))
const policy = "default-src 'self' data: blob:; script-src 'self' 'unsafe-inline'; style-src 'self' 'unsafe-inline'; " +
    "connect-src 'self' ipc: http://ipc.localhost https://ipc.localhost; worker-src 'none'; object-src 'none'"
const markup = '<meta http-equiv="Content-Security-Policy" content="' + policy + '"><script src="/page-check.js"></script>'
const html = readFileSync(join(source, 'index.html'), 'utf8')
assert(html.includes('<head>'))
writeFileSync(join(site, 'index.html'), html.replace('<head>', '<head>' + markup))
copyFileSync(new URL('./page-check.js', import.meta.url), join(site, 'page-check.js'))
const axis = JSON.parse(readFileSync(new URL('../../examples/team-dps/zibai-lunar-crystallize.json', import.meta.url)))
axis.selections = [{action:'columbina-e', part:'skill.cycle', reactions:['Vaporize']}]
writeFileSync(join(site, 'synthetic.mona-axis.json'), JSON.stringify(axis))
copyFileSync(new URL('../../src/algorithms/artifact-score/vendor/LICENSE.miao', import.meta.url), join(site, 'LICENSE.miao'))
console.log('Prepared isolated page in ' + site)
