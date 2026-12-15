// Generate the shared WebView test payload from public, synthetic fixtures only.
// Compare against the Windows CPU executable built from the same source tree.
import { execFileSync } from 'node:child_process'
import { copyFileSync, readFileSync, writeFileSync } from 'node:fs'
import { join, relative, resolve } from 'node:path'
import webpack from 'webpack'
import { markModes, marksCase } from './marks.mjs'
import { rosterModes, rosterCase } from './roster.mjs'
import { syntheticGear } from './gear.mjs'

const [exe, output] = process.argv.slice(2)
const load = path => JSON.parse(readFileSync(path, 'utf8'))
const fixture = name => load('docs/specs/native-rust-kernel/baseline/' + name + '.json')
const single = fixture('single')
const { input, skill, state_source: source } = single.cases.citlali
input.artifacts = []
const amber = single.cases.amber
amber.input.artifacts = []
const target = { name: 'MaxATK', params: 'NoConfig', use_dsl: false, dsl_source: '' }
const metadata = readFileSync('src/assets/_gen_pf.js', 'utf8')
const options = JSON.parse(metadata.split('export default ')[1]).ArtifactEff.config
const pf = { name: 'ArtifactEff', config: { ArtifactEff: Object.fromEntries(options.map(row => [row.name, row.default])) } }
const potentialItems = Array.from({length: 256}, (_, i) => ({
    ...single.inventory[0], id: i + 1, level: i % 21,
    sub_stats: [['CriticalRate', .039], ['ATKPercentage', .058], ['ElementalMastery', 23]]
}))
const { axis } = load('kuutar_core/examples/rotation.json')
const { team } = fixture('team-lunar-input')
const { character, weapon } = team.profiles[0]
const inventory = team.profiles.flatMap(p => p.artifacts)
const ids = team.profiles.map(p => p.artifacts.map(a => a.id))
const candidates = [ids, structuredClone(ids)]
inventory.push({ ...inventory[2], id: 403, main_stat: ['DEFPercentage', 0.583] })
candidates[1][0][2] = 403
const joint = {
    operation: 'joint', team, inventory, limit: 2,
    roles: [{ locked_ids: [1, 2, 4, 5] }, { locked_ids: [101, 102, 104, 105] },
        { lock_current: true }, { lock_current: true }],
}
const run = request => JSON.parse(execFileSync(exe, [], {
    encoding: 'utf8', input: JSON.stringify(request), maxBuffer: 32 * 1024 * 1024,
}))
const hits = run({ operation: 'replay', axis }).events.filter(e => e.before.length)
    .map(e => ({ event_id: e.id, target: 0, before_resistance: 1000, resistance: 0.1, mastery: 0, bonus: 0 }))
const requests = [
    { operation: 'panel', input }, { operation: 'hit', input, skill },
    { operation: 'attributes', input }, { operation: 'analysis', input, skill },
    { operation: 'character_preview', input, skills: [skill] }, { operation: 'ascension_hp' },
    { operation: 'build_previews', input, skill, infusion: null, builds: [[], syntheticGear(), []] },
    { operation: 'support', character: 'Sandrone', target: 'SandroneDefault', buffs: [], artifact_effect_mode: 'auto',
        sources: [{ source_id: 'sample', triggers: { qiqiTalisman: true, qiqiC6: true, recipientOnField: true },
            input: {character: {name:'Qiqi',level:90,ascend:false,constellation:6,skill1:9,skill2:9,skill3:9,
                params:{Qiqi:{stellar_conduct_state:true}}}, weapon: {name:'DullBlade',level:90,ascend:false,refine:1,params:'NoConfig'},
                artifacts:[], buffs:[]} }] },
    { operation: 'transformative', input }, { operation: 'validate_dsl', source }, { operation: 'dsl', input, source },
    { operation: 'score', input, source },
    { operation: 'gain', input, source, stat: 'ElementalMastery', step: 23, count: 2 },
    { operation: 'bonus_per_stat', input: amber.input, goal: target },
    { operation: 'curve', input: amber.input, skill: amber.skill, reaction: 'normal',
        options: { stats: ['ATKPercentage','CriticalRate','CriticalDamage'], tier: 'average', maxRolls: 3 } },
    { operation: 'dynamic_score', input: { ...amber.input, artifacts: syntheticGear() },
        objective: { kind: 'skill', skill: amber.skill, reaction: 'normal' }, basis: 'A',
        sets: ['GladiatorsFinale'], search: { starts: 1, passes: 2, finalists: 1 } },
    { operation: 'potential', inventory: potentialItems, pf },
    { operation: 'artifact_rank', input: { character, weapon, artifacts: [], buffs: [] },
        goal: { name: 'ZibaiDefault', params: 'NoConfig' }, inventory: single.inventory },
    { operation: 'theoretical_set', input: amber.input, goal: target, seed: 321 },
    { operation: 'search', input, source, inventory: single.inventory, limit: 2, verify: true },
    { operation: 'reaction_options', axis, action: 'mq', part: 'bubble' }, { operation: 'replay', axis },
    { operation: 'score_batch', axis, candidates: [{ gates: [], hits }] },
    { operation: 'rotation', rotation: team.rotation }, { operation: 'team', team },
    { operation: 'team_expectation', team }, { operation: 'team_result', team }, { operation: 'team_preview', team },
    { operation: 'joint_batch', team, inventory, candidates, verify: true },
    joint,
]
const cases = requests.map(request => ({ request, expected: run(request) }))
for (const [modes, prepare] of [[markModes, marksCase], [rosterModes, rosterCase]]) {
    for (const mode of modes) {
        let request
        const expected = await prepare(mode, raw => {
            request = raw
            return run(raw)
        })
        cases.push({ mode, request, expected })
    }
}
writeFileSync(join(output, 'cases.json'), JSON.stringify(cases))
copyFileSync('src/algorithms/artifact-score/vendor/LICENSE.miao', join(output, 'LICENSE.miao'))
writeFileSync(join(output, 'index.html'), `<!doctype html><html><head><meta charset="utf-8">
<script>
window.addEventListener('error', e => { window.nativeProbe = {ok:false, message:e.message} })
window.addEventListener('unhandledrejection', e => { window.nativeProbe = {ok:false, message:String(e.reason)} })
Object.defineProperty(window, 'WebAssembly', { value: undefined })
</script><script defer src="probe.js"></script></head><body></body></html>`)
await new Promise((done, reject) => {
    webpack({
        mode: 'production',
        devtool: false,
        entry: resolve('beta-tools/native-transport/probe.mjs'),
        output: { path: resolve(output), filename: 'probe.js' },
        plugins: [new webpack.DefinePlugin({ 'process.env.VUE_APP_KUUTAR_NATIVE': JSON.stringify('1') })],
    }, (error, stats) => {
        if (error) return reject(error)
        if (stats.hasErrors()) return reject(new Error(stats.toString({ all: false, errors: true })))
        if (stats.compilation.getAssets().some(asset => asset.name.endsWith('.wasm'))) return reject(new Error('Unexpected WASM asset'))
        // An inlined WASM blob or a bundled JS calculator would not produce
        // a .wasm file. Check the inputs as well as the resulting assets.
        for (const file of stats.compilation.fileDependencies) {
            const path = relative(process.cwd(), file).replaceAll('\\', '/')
            if (/^(?:mona_wasm|beta-data|src\/wasm)\//.test(path) ||
                /^src\/algorithms\/roster-(?:attributes|panel-rolls)\.mjs$/.test(path)) {
                return reject(new Error('Unexpected legacy calculator in native probe: ' + path))
            }
        }
        done()
    })
})
console.log('Prepared ' + cases.length + ' synthetic requests with the shared client')
