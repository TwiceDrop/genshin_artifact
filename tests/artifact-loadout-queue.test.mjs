import assert from 'node:assert/strict'
import test from 'node:test'
import { readFileSync } from 'node:fs'
import { runInNewContext } from 'node:vm'
import { createLoadoutQueue } from '../src/algorithms/artifact-loadout-queue.mjs'
import { parsePlan, matchesArtifact, matchesOcrValue } from '../tauri-exe/loadout/plan.js'
import { readArtifact } from '../tauri-exe/loadout/ocr.js'
import { runLoadout } from '../tauri-exe/loadout/run.js'
import { createDebug } from '../tauri-exe/loadout/debug.js'

function build(id, start) {
    const keys = ['hp','atk','atk_','pyro_dmg_','critRate_']
    const values = ['4780','311','46.6%','46.6%','31.1%']
    return { ids: keys.map((_, i) => start + i), role: { id, name: id, artifactTotals: { 攻击力: '311' },
        artifacts: ['flower','plume','sands','goblet','circlet'].map((slot, i) => ({
            slot, setName: id + '套', level: 20, rarity: 5, mainStat: {key:keys[i],value:values[i]}, subStats: [],
        })) } }
}

test('BetterGI reports ongoing scans and publishes a terminal error if saving the result fails', async () => {
    const main = readFileSync(new URL('../tauri-exe/loadout/main.js', import.meta.url), 'utf8')
    const q = createLoadoutQueue()
    q.add([build('安柏', 1)])
    const settings = { batchId: 'synthetic' }
    const plan = JSON.stringify({ ...q.plan(), ...settings })
    const progress = []
    let now = 0
    const file = {
        readTextSync(path) { return path === 'active.txt' ? settings.batchId : plan },
        writeTextSync(path, text) {
            if (path === 'progress.log') progress.push({ ...JSON.parse(text), now })
            return path !== 'result.json'
        }
    }
    const createGame = (_, check) => ({
        start() {}, closeSummary() {},
        openCharacter() {
            for (let i = 0; i < 75; i++) { now += 1000; check() }
        },
        openSlot(artifact) { return { artifact, action: { kind: '卸下' } } },
        readSummary() { return { 攻击力: '311' } },
    })
    const run = runInNewContext(main.replace(/^import .*$/gm, ''), {
        createGame, runLoadout, createDebug, debugPath: 'debug.log', file, settings,
        Date: { now: () => now }, log: { info() {} }
    })
    await assert.rejects(run, /无法保存 result.json/)
    assert.deepEqual(progress.filter(p => p.stage === 'character').map(p => p.now),
        Array.from({length: 16}, (_, i) => i * 5000))
    assert.equal(progress.at(-1).status, 'failed')
    assert.equal(progress.at(-1).error, '无法保存 result.json')
})

test('queue replaces in place, reports both owners and never exports inventory IDs', () => {
    const q = createLoadoutQueue()
    q.add([build('安柏', 1), build('丽莎', 6)])
    const next = build('安柏', 11)
    next.ids[1] = 7
    q.add([next])
    assert.deepEqual(q.conflicts(), [{id:7, slot:'plume', owners:['安柏','丽莎']}])
    assert.throws(() => q.plan(), /安柏.*丽莎/)
    q.add([build('丽莎', 16)])
    const plan = parsePlan(JSON.stringify(q.plan()))
    assert.deepEqual(plan.characters.map(c=>c.id), ['安柏','丽莎'])
    assert.equal('ids' in plan.characters[0], false)
    q.remove('安柏')
    assert.equal(q.plan().characters.length, 1)
})

test('one batch verifies both characters, skips worn pieces and protects the previous owner during exchanges', async () => {
    const q = createLoadoutQueue()
    q.add([build('安柏', 1), build('丽莎', 6)])
    const plan = JSON.stringify(q.plan())
    const changes = [], progress = []
    const game = {
        start() {}, openCharacter() {}, applyFilters() {}, closeSummary() {},
        openSlot(artifact) {
            return { artifact, action: {kind:artifact.slot === 'sands' ? '替换' : '卸下'} }
        },
        find(artifact, canUse) {
            if (artifact.setName === '丽莎套') {
                assert.equal(canUse({artifact, owner:'安柏', action:{kind:'替换'}}), false)
            }
            return canUse({artifact, owner:'凯亚', action:{kind:'替换'}})
        },
        equip(target) { changes.push(target.setName); return true },
        readSummary() { return {攻击力:'311'} },
    }
    const run = () => runLoadout(() => plan, game, () => {}, createDebug(() => true),
        state => progress.push(state.current))
    const result = await run()
    assert.equal(result.status, 'success')
    assert.deepEqual(changes, ['安柏套','丽莎套'])
    assert.equal(progress.filter(s=>s.slot==='flower').length, 2)
    assert.deepEqual(result.characters.map(c=>c.artifacts.filter(a=>a.status==='already-equipped').length), [4,4])
    game.readSummary = () => ({攻击力:'420'})
    assert.equal((await run()).stage, 'summary')
    game.openSlot = () => {throw new DOMException('停止', 'AbortError')}
    const stopped = await run()
    assert.equal(stopped.status, 'cancelled')
    assert.equal(stopped.characters.length, 1)
})

test('圣遗物详情允许烬城的烬误读为炽或炊，仍核对其余套装名和词条', () => {
    const target = { ...build('安柏', 1).role.artifacts[2], setName: '烬城勇者绘卷',
        subStats: [{ key: 'critRate_', value: '7.0%' }] }
    const matches = (name, value = '7.0%') => {
        const cells = [
            { text: '时之沙', x: 1500, y: 185 },
            { text: '攻击力46.6%', x: 1600, y: 230 },
            { text: '+20', x: 1490, y: 320 },
            { text: '·暴击率+' + value, x: 1550, y: 365 },
            { text: name + '：(1)', x: 1560, y: 400 },
        ]
        return matchesArtifact(readArtifact(cells, 5, target).artifact, target)
    }
    for (const name of ['烬城勇者绘卷', '炽城勇者绘卷', '炊城勇者绘卷']) {
        assert.equal(matches(name), true, name)
    }
    assert.equal(matches('炽城勇士绘卷'), false)
    assert.equal(matches('炊城勇者绘卷', '3.5%'), false)
})

test('retain the supplied script’s OCR tolerance for extra digits and missing decimal points', () => {
    assert.equal(matchesOcrValue('17.8%', '7.8%'), true)
    assert.equal(matchesOcrValue('+78%', '7.8%'), true)
    assert.equal(matchesOcrValue('7.0%', '7.8%'), false)
})
