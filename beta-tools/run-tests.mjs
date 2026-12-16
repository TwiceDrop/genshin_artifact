// Old engine contracts must run against the exact code that implemented them.
// Never count results from the archived revision as coverage of the native app.
import { execFileSync, spawnSync } from 'node:child_process'
import { mkdirSync, mkdtempSync, readFileSync, readdirSync, rmSync } from 'node:fs'
import { join } from 'node:path'
import { extract } from 'tar'
import { fileURLToPath } from 'node:url'

const root = fileURLToPath(new URL('../', import.meta.url))
const revision = '216935ffdf480c7465e0b6abb901afc90acc19ef'
const historical = new Set(JSON.parse(readFileSync(new URL('../tests/reference-tests.json', import.meta.url))))
const [mode, ...requested] = process.argv.slice(2)
const current = readdirSync(join(root, 'tests')).filter(name => name.endsWith('.test.mjs'))
    .map(name => 'tests/' + name).filter(file => !historical.has(file))

function run(cwd, files, label) {
    if (!files.length) throw Error('No tests selected')
    console.log(label, files.length, 'files')
    const result = spawnSync(process.execPath, ['--test', ...files], { cwd, stdio:'inherit', windowsHide:true })
    if (result.error) throw result.error
    if (result.status !== 0) process.exitCode = result.status ?? 1
}

function reference(files) {
    const base = join(root, '.cache/test/kernel-reference')
    mkdirSync(base, {recursive:true})
    const dir = mkdtempSync(join(base, 'snapshot-'))
    try {
        const tar = join(dir, 'source.tar')
        execFileSync('git', ['archive', '--format=tar', '--output=' + tar, revision], {cwd:root, windowsHide:true})
        extract({file:tar, cwd:dir, sync:true, strict:true})
        run(dir, files, 'Historical reference ' + revision)
    } finally {
        rmSync(dir, {recursive:true, force:true, maxRetries:3})
    }
}

if (mode === 'local' || mode === 'current') run(root, current, 'Current workspace')
if (mode === 'local' || mode === 'reference' || mode === 'evidence') {
    const files = requested.length ? requested : [...historical].filter(f => f.startsWith('tests/evidence/') === (mode === 'evidence'))
    for (const file of files) if (!historical.has(file)) throw Error('Unknown reference test ' + file)
    reference(files)
}
