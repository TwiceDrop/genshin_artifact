// A transport-only client. Both executable paths receive identical UTF-8 JSON.
// node beta-tools/native-smoke.mjs <Windows exe> [<adb.exe> <emulator serial> <on-device binary>]
import assert from 'node:assert/strict'
import {readFileSync} from 'node:fs'
import {execFileSync} from 'node:child_process'
import {tmpdir} from 'node:os'
import {resolve} from 'node:path'

const [exe, adb, serial, remote] = process.argv.slice(2)
const cases = JSON.parse(readFileSync(new URL('../docs/specs/native-rust-kernel/baseline/single.json',import.meta.url),'utf8'))
const local = resolve(exe)
const options = {cwd:tmpdir(), timeout:30000, encoding:'utf8', windowsHide:true}
function compute(request) {
    const input = JSON.stringify(request)
    const result = JSON.parse(execFileSync(local, [], {...options,input}))
    if (adb) {
        assert.match(serial,/^emulator-[0-9]+$/)
        assert.equal(remote,'/data/local/tmp/mona-native-smoke')
        const other = JSON.parse(execFileSync(adb, ['-s',serial,'shell','-T',remote], {...options,input}))
        for (const key of ['prepare_us','evaluate_us','return_us']) {
            delete other[key]
            delete result[key]
        }
        assert.deepEqual(other,result,request.operation)
    }
    return result
}

function close(expected,actual) {
    assert.ok(Math.abs(expected-actual)<=cases.tolerance*Math.max(1,Math.abs(expected)),actual+' vs '+expected)
}
for (const [role,spec] of Object.entries(cases.cases)) {
    const shield = role === 'citlali'
    const [stat,step,attr] = shield ? ['ElementalMastery',23,'elemental_mastery'] : ['ATKPercentage',0.058,'atk_percentage']
    const {source,skill,expected} = spec
    const input = {...spec.input,artifacts:[]}
    const search = compute({operation:'search',input,source,inventory:cases.inventory,limit:2,verify:true})
    assert.deepEqual(search.rows.map(a=>a.ids[2]),expected.ranked_sands)
    assert.equal(search.verified,2)
    assert.equal(search.complete,true)
    for (const [i,ids] of cases.builds.entries()) {
        input.artifacts=ids.map(id=>cases.inventory.find(a=>a.id===id))
        const panel=compute({operation:'panel',input})
        const hit=compute({operation:'hit',input,skill})
        const score=compute({operation:'dsl',input,source})
        const gain=compute({operation:'gain',input,source,stat,step,count:1})
        close(expected.atk[i],panel.atk)
        close(expected.elemental_mastery[i],panel.elemental_mastery)
        close(expected.expectation[i],hit.normal.expectation)
        close(expected.score[i],score.result)
        close(expected.score[i],search.rows.find(a=>a.ids[2]===ids[2]).value)
        close(expected.gain[attr][i],gain.points[0].relative)
    }
    console.log(role,search.rows.map(r=>[r.ids[2],r.value]), adb ? 'Windows + Android' : 'Windows')
}

const replay = JSON.parse(readFileSync(new URL('../native-kernel/examples/rotation.json', import.meta.url),'utf8'))
const {events} = compute(replay)
const bubble = events.find(e=>e.kind==='MonaBubble')
assert.equal(bubble.at.time,15850)
assert.equal(events.find(e=>e.kind.Manual).parent,bubble.id)
const optionsAtBurst = compute({operation:'reaction_options',axis:replay.axis,action:'mq',part:'bubble'})
assert.deepEqual(optionsAtBurst,['Vaporize','ElectroCharged'])
const hits=events.filter(e=>e.before.length).map(e=>({
    event_id:e.id,target:0,before_resistance:1000,resistance:0.1,mastery:0,bonus:0
}))
const [score] = compute({operation:'score_batch',axis:replay.axis,candidates:[{gates:[],hits}]})
close(2700,score.expectation)
console.log('Mona',bubble.at.time,optionsAtBurst,score.expectation)
