// Fetch no external data. The baseline here must not share the new preset
// reader, even when both the legacy and native routes still exist in the app.
import { execFileSync } from 'node:child_process'
import { mkdirSync } from 'node:fs'
import { fileURLToPath } from 'node:url'

const root = new URL('../../', import.meta.url)
const cache = new URL('.cache/test/native-support/reference/', root)
const revision = '089749f8e3bbd617296cf5671f8200bcb32b6766'
const files = [
    'beta-data', 'server/patchable-data.mjs', 'beta-tools/runtime.mjs', 'beta-tools/interface-audit-7108.mjs',
    'mona_wasm/pkg', 'mona_wasm/extension', 'mona_wasm/dsl-expression',
    'src/algorithms/single-artifact-effects.mjs', 'src/algorithms/single-team-context.mjs',
    'src/algorithms/reaction-labels.mjs', 'src/algorithms/stat-gain/curve.mjs',
    'src/utils/preset-workflow.mjs', 'src/import/miyoushe.mjs', 'src/import/character-talents.mjs',
    'src/assets/_gen_*.js',
]

mkdirSync(cache, { recursive: true })
const options = { cwd: fileURLToPath(root), windowsHide: true, maxBuffer: 64 * 1024 * 1024 }
const snapshot = execFileSync('git', ['archive', '--format=tar', revision, ...files], options)
execFileSync('tar', ['-xf', '-', '-C', fileURLToPath(cache)], { ...options, input: snapshot })
const load = file => import(new URL(file, cache))

export const { api, vody, vesna } = await load('beta-tools/runtime.mjs')
export const { fixture, weapon, gear, buffs, chars, sets, weapons } = await load('beta-tools/interface-audit-7108.mjs')
export const { readPanel } = await load('beta-data/panel-search.mjs')
export const { TEAM_BUFF_SOURCES } = await load('beta-data/hybrid-team-optimizer.mjs')
export const { createTeamContextSource, deriveSingleTeamContext } = await load('src/algorithms/single-team-context.mjs')
export const { singleSearchArtifactConfig } = await load('src/algorithms/single-artifact-effects.mjs')
