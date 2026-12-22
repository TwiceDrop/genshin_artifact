import test from 'node:test'
import assert from 'node:assert/strict'
import { createMysConverter } from '../src/import/miyoushe.mjs'

const converter = createMysConverter({
    characters:{Durin:{nameLocale:0, weapon:'Sword', skillName1:1, skillName2:2, skillName3:3}},
    locale:['杜林','普通攻击·弗朗茨的礼仪','双重诞生','原初融合','测试剑','测试套装'],
    weapons:{TestSword:{type:'Sword',nameLocale:4}}, artifacts:{TestSet:{nameLocale:5}},
    targets:{test:{for:'Durin',name:'test'}}
})
const raw = {
    base:{id:123,name:'杜林',level:90,actived_constellation_num:3},
    skills:[{skill_type:1,name:'未知形态',level:9},{skill_type:2,name:'被动天赋'}],
    weapon:{name:'测试剑',level:87,promote_level:6,affix_level:4},
    relics:[{pos:1,set:{name:'测试套装'},rarity:5,level:20,main_property:{property_type:2,value:4780},sub_property_list:[]}]
}

test('Durin talent mismatch takes three explicit levels and retains all other imported fields', async () => {
    const original = structuredClone(raw)
    assert.throws(()=>converter.character(raw,'111111111'),/对应关系/)
    const fixed = await converter.prepareTalents(raw,async label=>{
        assert.equal(label,'杜林')
        return [6,10,13]
    })
    const {preset,gear} = converter.character(fixed,'111111111')
    const c = preset.character
    assert.deepEqual([c.skill1,c.skill2,c.skill3,c.level,c.constellation],[5,9,12,90,3])
    assert.deepEqual([preset.weapon.name,preset.weapon.level,preset.weapon.refine],['TestSword',87,4])
    assert.equal(gear[0].mainTag.value,4780)
    assert.equal(preset.targetFunction.name,'test')
    assert.deepEqual(raw,original)
    assert.equal(await converter.prepareTalents(fixed,assert.fail),fixed)
    assert.equal(await converter.prepareTalents(raw,async()=>null),raw)
    assert.throws(()=>converter.character({...fixed,weapon:null},'111111111'),/未知武器/)
    await assert.rejects(converter.prepareTalents(raw,async()=>[6,0,13]),/范围/)
})
