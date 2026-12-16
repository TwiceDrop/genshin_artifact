// Compare the public import contract without supplying any saved account,
// equipment or character context to the syntax check.
import assert from 'node:assert/strict'
import { api } from '../runtime.mjs'
import { nativeBatch } from '../native-stream.mjs'
import { generateDsl } from '../../src/algorithms/dsl-generator.mjs'

const binary = process.argv[2] ?? process.env.KUUTAR_NATIVE_BIN
assert.ok(binary, 'Provide the path to the kuutar_core CLI')
const cases = new Set([
    "",
    "// comment",
    "result = 1",
    "foo = 1",
    "result = missing",
    "dmg h = Missing.Role({fumo:\"space\"})\nresult = h.unknown.e",
    "prop x = Missing.y\nresult = x",
    "body = bad(1)\nresult = body",
    "result = 1 / 0",
    "result = (true + 2)",
    "result = \"abc\"",
    "dmg a = Amber.X\ndmg a = Amber.X\nresult = 1",
    "dmg h = Amber.X({x:unknown})\nresult = h.normal.e",
    "dmg h = Amber.X({x:1/0})\nresult = h.normal.e",
    "dmg h = Amber.X({x:1}) @missing\nresult = h.normal.e",
    "state named = { buffs:[] }\ndmg h = Amber.X @named\nresult = h.normal.e",
    "buff abc = Mystery({})\nresult = 1",
    "buff one = BennettQ({})\nstate x = {buffs:[one]}\nresult = 1",
    "result = h.moonfall.e",
    "result = h.direct_moonbloom.e",
    "dmg hit = Amber.X\nresult = hit[name].e",
    "foo = [1,2,3]\nresult = foo[1]",
    "result = 1e2",
    "result = .5",
    "result = if true {1} else {2}",
    "print(42)",
    "1+2",
    "dmg hello = X.zz",
    "state x = {buffs:[]}",
    "state s = { buffs:[u] }\nbuff u = NahidaTalent1({max_em: 999})\nresult = 2",
    "result = 1;",
    "prop val = Amber.atk\nresult = val > 0",
    "dmg a = Amber.X\nresult = a[\"moonfall\"].e",
    "result = 1 2",
    "result = 2 +",
    "result = unknown/0",
    "result = unknown/0.0",
    "result = print(1)",
    "result = 1=2",
    "result = false + true",
    "result = 1+true",
    "result = max(1, 2, 3)",
    "result = 0x2",
    "result = 001",
    "// x\nresult = unknown + 2",
    "result = unknown[\"other\"]",
    "result = unknown[foo]",
    "result = (unknown)[foo]",
    "result = (unknown.x)[foo]",
    "result = foo(1)[foo]",
    "dmg h=Amber.Normal11\nresult= h.normal[key]",
    "dmg h=Amber.Normal11\nx=h.normal\nresult= x[key]",
    "foo = \"moonfall\"\nresult = f[foo]",
    "dmg h=Amber.X({x:true,x:false})\nresult= h.normal.e",
    "dmg h=Amber.X({x:missing})\nresult= h.normal.e",
    "state named = {buffs:[]}\ndmg h=Amber.X({x:missing}) @named\nresult= h.normal.e",
    "dmg h=Amber.X({x:1})\nresult= h.normal.e",
    "dmg h=Amber.X({x:null})\nresult= h.normal.e",
    "dmg h=Amber.X(1)\nresult= h.normal.e",
    "dmg h=Amber.X(3,4)\nresult= h.normal.e",
    "dmg h=Amber.X()\nresult= h.normal.e",
    "buff b=ATKFixed({value:1/0})",
    "buff b=ATKFixed({})",
    "buff b=ATKFixed({foo:8})",
    "buff b=ATKFixed({value:80})\nstate a = {buffs:[b,b]}",
    "state x={buffs:[],character:{foo:true},weapon:{x:45}}\nresult=2",
    "state x={bad:2}\nresult=1",
    "state x={}\nresult=1",
    "state x={buffs:[]}\nstate x={buffs:[]}\nresult=1",
    "state x={buffs:[]}\nresult=true+1",
    "state x={buffs:[]}\nresult=1/0",
    "state x={buffs:[]}\ndmg h=Amber.Foo @x\ndmg h=Amber.Hi @x\nresult=1",
    "buff abc=NoSuchBuff({})",
    "result = (select(true, foo, bar)).normal.e",
    "result = inf",
    "//abc\nresult =",
    "foo = 1, 2",
    "result = -1.0 + 3**2",
    "result = 3 == 4",
    "result = false && true",
    "dmg h=Mona.Q1\nresult = h.normal.e ^ 2",
    "result = not_a_number * true",
    "dmg h = Mona.transformative\nresult = h.superconduct"
])
const options = ['', '1', '3,4', 'unknown', 'true', 'false', '"foo"', 'null', 'foo(1)', '1+2', '{fumo:"Pyro", a:unknown}',
    '[1,2]', '{a:[1,2]}', '{x:1,x:2}', '{x:1+2}', '{x:unknown}', '{x:"yes"}']
for (const value of options) {
    const skill = 'dmg h = Amber.X(' + value + ')'
    cases.add(skill + '\nresult = h.n.e')
    cases.add('state s = {buffs:[]}\n' + skill + ' @s\nresult = h.n.e')
}
for (const value of ['1+2', '(1)', '1', 'true', 'false', 'null', '2/2', '0/0', '2==2', '[1,2,3]', '{x:1}']) {
    cases.add('state s = {buffs:[], weapon:{x:' + value + '}}\nresult=1')
}
for (const source of [
    "state s = {\"buffs\":[]}\nresult=1",
    "state s = {buffs:[],\"character\":{\"x\":1}}\nresult=1",
    "buff x = ATKFixed({value:2+5})\nresult=1",
    "buff x = ATKFixed({value:(8)})\nresult=1",
    "x=2\nstate s={buffs:[]}\ndmg h=Mona.Q1({value:x}) @s\nresult=h.n.e",
    "x=2\nstate s={buffs:[]}\ndmg h=Mona.Q1({value:(x+1)}) @s\nresult=h.n.e",
    "x=2\nstate s={buffs:[]}\ndmg x=Mona.Q1 @s\nresult=x.n.e",
    "x=2\nstate s={buffs:[]}\nprop x=Mona.atk @s\nresult=x",
    "state s={buffs:[]}\ndmg x=Mona.Q1 @s\nx=2\nresult=x",
    "dmg h = Amber.X\nresult = h[1].e",
    "dmg h = Amber.X\nresult = h[1 + 2].e",
    "result=2\nalias = x\nx=h\ndmg h = Amber.X\nresult = alias[foo].e",
    "dmg h = Amber.X({x:{a:1}})",
    "dmg h = Amber.X({x:[2]})",
    "dmg h = Amber.X({x:(1)})",
    "dmg h = Amber.X({x:true,})",
    "dmg h = Amber.X({x:1,y:1})",
    "dmg h = Amber.X({x:2+3})",
    "dmg h = Amber.X({x:2<3})",
    "dmg h = Amber.X({x:1+true})",
    "dmg h = Amber.X([1])",
    "dmg h = Amber.X(1/0)",
    "dmg h = Amber.X({\"x\":1})",
    "dmg h = Amber.X({key:value, x:value})",
    "dmg h = Amber.X({x:unknown, y:something})",
    "dmg h = Amber.X(({a:1}))",
    "result = {x:1}",
    "result = ({x:1}).x",
    "result = [1,2]",
    "print({x:1})",
    "state a={buffs:[]}\nresult=missing",
    "dmg h=Mona.Q1 @unknown\nresult = 2",
    "dmg h = Amber.X({x:1/0})",
    "dmg h = Amber.X({})"
]) cases.add(source)
for (const key of ['moonfall', 'moonelectro', 'mooncrystallize', 'stellarconduct', 'stellarswirl_anemo', 'stellarswirl_cryo']) {
    cases.add('dmg h = Mona.Q1\nresult = h.' + key + '.e')
    cases.add('dmg h = Mona.Q1\nx = (h)\nresult = x["' + key + '"].e')
}
const entry = {token:'Normal11', params:{}, reaction:'normal', value:'e', infusion:'None', count:2, weight:1}
cases.add(generateDsl({character:'Amber', entries:[entry]}))
cases.add(generateDsl({character:'Amber', entries:[{...entry, state:'opening', infusion:'Pyro'}],
    states:[{name:'opening', buffs:[{name:'ATKFixed', config:{ATKFixed:{value:110}}}]}]}))

const sources = [...cases]
const results = nativeBatch(binary, sources.map(source => ({operation:'validate_dsl', source})))
const differences = []
let accepted = 0
for (const [i, source] of sources.entries()) {
    let legacyError
    try {
        api.DSLInterface.validateSource(source)
        accepted++
    } catch (error) {
        legacyError = error.message ?? String(error)
    }
    const result = results[i]
    if (result !== true) {
        assert.equal(result.error.stage, 'dsl', source)
        assert.match(result.error.field, /^source\[\d+:\d+\]$/, source)
    }
    if ((result === true) !== (legacyError === undefined)) differences.push({source, legacyError, result})
}
console.log({samples:sources.length, accepted, rejected:sources.length - accepted, differences:differences.length})
assert.deepEqual(differences, [])
