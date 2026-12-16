// Package existing public display data for native builds with no JS runtime.
// Keep the original property names so table changes remain reviewable.
import assert from 'node:assert/strict'
import { readFileSync, writeFileSync } from 'node:fs'
import catalog from '../../beta-data/roster-attributes.mjs'
import { tiersByStar } from '../../src/algorithms/artifact-roll-tiers.mjs'

const target = new URL('../../kuutar_core/src/roster/tables.json', import.meta.url)
const data = { ...catalog, tiers: tiersByStar }
const lines = Object.entries(data).map(([group, rows]) =>
    JSON.stringify(group) + ': {\n' + Object.entries(rows).map(([k, v]) =>
        '  ' + JSON.stringify(k) + ': ' + JSON.stringify(v)).join(',\n') + '\n}')
const text = '{\n' + lines.join(',\n') + '\n}\n'
if (process.argv.includes('--write')) writeFileSync(target, text)
else assert.equal(readFileSync(target, 'utf8').replaceAll('\r\n', '\n'), text)
console.log(Object.fromEntries(Object.entries(data).map(([key, rows]) => [key, Object.keys(rows).length])))
