// Run against a completed release build. OCR is the only WASM runtime we ship.
import { readdirSync, readFileSync } from 'node:fs'
import { join, relative } from 'node:path'
import assert from 'node:assert/strict'

const root = process.argv[2]
assert(root, 'node beta-tools/check-native-assets.mjs <dist>')
const wasm = readdirSync(root, { recursive: true })
    .filter(file => file.endsWith('.wasm'))
    .map(file => file.replaceAll('\\', '/'))
const ocr = 'artifact-ocr/paddle-tiny/ort-wasm-simd-threaded.wasm'
assert.deepEqual(wasm, [ocr], 'Only the artifact OCR runtime belongs in the client')
assert(readFileSync(join(root, ocr)).equals(readFileSync(new URL('../public/' + ocr, import.meta.url))),
    'OCR binary differs from public assets')
console.log(relative('.', root), 'OCR intact, no calculation WASM')
