import test from 'node:test'
import assert from 'node:assert/strict'
import { readFileSync } from 'node:fs'
import { api } from '../beta-tools/runtime-team-dps-graph.mjs'
import { capturedTeamGraph } from '../beta-data/team-dps-graph-reader.mjs'
import { mityaInput } from './helpers/team-mitya-fixture.mjs'

test('扩展属性表长度与 Rust 一致，瓦列里的攻击力转换边能被读取', () => {
    const rust = file => readFileSync(new URL('../mona_core/src/attribute/' + file, import.meta.url), 'utf8')
    const variants = rust('attribute_name.rs').match(/pub enum AttributeName\s*\{([^}]+)\}/)[1]
        .replace(/\/\/.*$/gm, '').split(',').map(name => name.trim()).filter(Boolean)
    for (const name of variants) assert.match(name, /^\w+$/)
    const last = rust('complicated_attribute_graph.rs').match(/MAX_ATTRIBUTE_ENTRY:\s*usize\s*=\s*AttributeName::(\w+) as usize \+ 1/)[1]
    assert.equal(variants.at(-1), last)

    const valeriy = mityaInput().single_interfaces[1]
    assert.equal(valeriy.character.name, 'Valeriy')
    const panel = api.CommonInterface.get_attribute(valeriy)
    assert.equal(panel.atk['角色副属性'], 105.6)
    const { nodes, edges } = capturedTeamGraph(true)
    assert.equal(nodes.length, variants.length)
    const conversion = edges.find(edge => edge.label === '角色副属性')
    assert.ok(conversion, '扩展图丢失攻击力转换边')
    assert.equal(variants[conversion.from1], 'ATKBase')
    assert.equal(variants[conversion.to], 'ATKPercentage')
})
