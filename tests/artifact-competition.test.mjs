import test from 'node:test'
import assert from 'node:assert/strict'
import { analyzePotential, probabilityAtLeast } from '../src/algorithms/artifact-potential.mjs'
import { buildProfiles } from '../src/algorithms/artifact-match-profiles.mjs'
import { createCompetitionAnalyzer } from '../src/algorithms/artifact-competition.mjs'

const role = (name = '雷电将军', key = 'cpct') => ({
    ...buildProfiles([{ name, elem: name === '夜兰' ? 'hydro' : 'electro' }])[0],
    id: name + key, fixed: true, weights: { [key]: 100 }, target: 20,
})
const tag = (name,value) => ({ name, value })
const feather = (id, hits, setName='a') => ({
    id, level:20, star:5, setName, position:'feather', mainTag:tag('attackStatic',311),
    normalTags:[tag('critical',[.039,.078,.117,.156,.195,.233][hits]),tag('criticalDamage',.078),
        tag('attackPercentage',.058), tag('lifeStatic',[1793,1494,1195,896,598,299][hits])],
})
const seed = { ...feather(8,0), level:16, mainTag:tag('attackStatic',258),
    normalTags:[...feather(8,0).normalTags.slice(0,3),tag('lifeStatic',1494)] }
const request = (items, settings={}, profiles=[role()]) => ({ items, profiles, settings, owners:{},
    sets:{ a:'绝缘之旗印', b:'黄金剧团' }, id:items[0].id })
const analyze = createCompetitionAnalyzer()
const near = (a,b) => assert.ok(Math.abs(a-b)<1e-9, a+' != '+b)

test('只用其他满级成品建线，严格超越与同分并列是不同事件', () => {
    const input = request([seed,feather(1,1),feather(2,0),feather(3,2,'b'),{...seed,id:4}],{keep:1})
    const result = analyze(input)
    const [r] = result.rows
    assert.equal(r.setRank,2)
    assert.equal(r.offRank,3)
    assert.equal(r.better,1)
    assert.equal(r.total,2)
    assert.equal(r.line,22.1)
    near(r.chance,1/16)
    near(r.beatBest,0)
    near(r.topN,1/16)
    near(r.expectedRank,31/16)
    assert.equal(r.bestRank,1)
    assert.equal(r.worstRank,2)
    near(result.probability,1/16)
    input.id = 1
    const [self] = analyze(input).rows
    assert.equal(self.line,11)
    assert.equal(self.rank,1)
    assert.equal(self.total,1)
    assert.equal(self.beatBest,1)
    input.settings.keep = 2
    assert.equal(analyze(input).rows[0].line,null)
    input.settings.minimum = 30
    assert.equal(analyze(input).rows[0].chance,0)
})

test('穿戴、保护和独立分配使用同一库存，流派不重复占用', () => {
    const a = role(), b = role('夜兰')
    const input = request([seed,feather(1,3),feather(2,2),feather(3,1)],{keep:1},[a,{...a,id:'alt'},b])
    input.owners = {1:'夜兰',3:'雷电将军'}
    const normal = analyze(input)
    assert.equal(normal.rows[0].worn,22.1)
    assert.equal(normal.rows[0].idle,33.1)
    assert.equal(normal.rows[0].total,3)
    input.settings.mode='hold'
    assert.equal(analyze(input).rows[0].total,2)
    input.settings.mode='protect'
    input.settings.protected=['雷电将军']
    assert.equal(analyze(input).rows[2].total,2)
    input.settings.mode='independent'
    input.settings.priority=['夜兰','雷电将军']
    const [x,y,z] = analyze(input).rows
    assert.equal(x.best,33.1)
    assert.equal(x.best,y.best)
    assert.equal(z.best,44.2)
    assert.equal(x.total + z.total,3)
    input.settings.mode='team'
    input.settings.team=['夜兰']
    assert.equal(analyze(input).rows.length,1)
    assert.equal(analyze(input).rows[0].total,3)
    input.settings.joint=[1,2]
    assert.equal(analyze(input).rows[0].total,1)
})

test('严格属性支配只看同套同主，空闲目标独立统计，未满级按所有可能强化上界', () => {
    const input = request([seed,feather(1,1),feather(2,2),feather(3,3,'b')],{
        keep:1, rules:[{set:'a',slot:'feather',main:'attackStatic',tags:['critical'],reserve:3}],
    })
    input.owners = {1:'雷电将军'}
    const result = analyze(input)
    assert.equal(result.scarcity.total,3)
    assert.equal(result.scarcity.idle,1)
    assert.equal(result.scarcity.gap,-2)
    assert.equal(result.rows[0].dominant,2)
    assert.equal(result.rows[0].freeDominant,1)
    assert.equal(result.rows[0].ceilingDominant,1)
    input.profiles[0].minRecharge = 1.8
    const r = analyze(input).rows[0]
    assert.equal(r.review,true)
    assert.equal(r.dominant,null)
})

test('共同强化结果求并集，成品强度、保留量、追加和删除后同步变化', () => {
    const input = request([seed,feather(1,0)],{ keep:1, minimum:15 },[role(),role('夜兰','cdmg')])
    near(analyze(input).probability,.5)
    input.items.push(feather(2,2))
    near(analyze(input).probability,.25)
    input.items.pop()
    near(analyze(input).probability,.5)
    input.settings.keep=3
    input.settings.minimum=null
    assert.equal(analyze(input).probability,null)
})

test('分主词条和综合比较，条件主属性与面板约束保留独立排名', () => {
    const sand = (id,hits,name,value) => ({ ...feather(id,hits), position:'sand', mainTag:tag(name,value) })
    const profile = {...role(),weights:{cpct:100,recharge:100,hp:100}}
    profile.mains = { ...profile.mains,sand:{first:['recharge'],optional:['lifePercentage'],conditional:[]} }
    const input = request([sand(1,0,'recharge',.518),sand(2,3,'lifePercentage',.466)],{keep:1},[profile])
    assert.equal(analyze(input).rows[0].total,0)
    input.settings.mixed=true
    assert.equal(analyze(input).rows[0].total,1)
    profile.mains.sand = {first:['lifePercentage'],optional:[],conditional:['recharge']}
    assert.equal(analyze(input).rows[0].total,0)
})

test('批量组合条件在同一流派满足，升降序稳定，未设置合格线不误判', () => {
    const input = request([feather(1,0),feather(2,2),feather(3,1)],{keep:1})
    delete input.id
    input.filter={rank:2, sort:'rank',desc:true}
    assert.deepEqual(analyze(input).ids,[3,2])
    input.filter={none:true,sort:'rank'}
    assert.deepEqual(analyze(input).ids,[3,1])
    input.settings.keep=5
    assert.deepEqual(analyze(input).ids,[])
})

test('总替代包含他人穿戴，实际可用与空闲按模式扣除，候选组共同排除', () => {
    const input = request([seed,feather(1,2),feather(2,3)],{mode:'hold',keep:1})
    input.owners[1] = '夜兰'
    input.profileId = input.profiles[0].id
    const result = analyze(input)
    const row = result.rows[0]
    assert.equal(row.dominant,2)
    assert.equal(row.availableDominant,1)
    assert.equal(row.freeDominant,1)
    assert.equal(row.ceilingDominant,2)
    assert.equal(result.competitors.find(r => r.item.id === 1).available,false)
    input.settings.joint=[2]
    assert.equal(analyze(input).rows[0].freeDominant,0)
    assert.equal(analyze(input).rows[0].total,0)
})

test('异常胚子不阻断正常竞争池，胚子适配人数按实际能达标的角色去重', () => {
    const p = role()
    const input = request([seed,feather(1,1),{...seed,id:2,normalTags:[]}],{keep:1},
        [p,{...p,id:'alt'},{...role('夜兰'),target:60}])
    input.profileId=p.id
    const detail = analyze(input)
    assert.equal(detail.invalid,1)
    assert.equal(detail.seeds.length,1)
    assert.equal(detail.seeds[0].scope,1)
    assert.equal(detail.scarcity.total,2)
    assert.equal(detail.rows[0].top10,1)
    assert.deepEqual(analyze({...input,id:undefined,filter:{shortage:true}}).ids,[1])
})

test('同部位缓存随主词条、账号、占用与合格线变化失效，重复批量排序与详情一致', () => {
    const input = request([seed,feather(1,1)],{keep:1,mode:'hold'})
    delete input.id
    input.account='sample-a'
    input.filter={chance:0.05}
    assert.deepEqual(analyze(input).ids,[8])
    assert.deepEqual(analyze(input).ids,[8])
    input.settings.minimum=30
    assert.deepEqual(analyze(input).ids,[])
    input.settings.minimum=null
    input.owners[1]='夜兰'
    assert.deepEqual(analyze(input).ids,[])
    input.account='sample-b'
    input.owners={}
    assert.deepEqual(analyze(input).ids,[8])
})

test('覆盖最高分结果的替代品不必同时覆盖每条副词条的单独上限', () => {
    const input = request([seed,feather(1,2)],{keep:1},[{...role(),weights:{cpct:100,cdmg:20}}])
    input.profileId = input.profiles[0].id
    const [row] = analyze(input).rows
    assert.equal(row.ceilingDominant,0)
    assert.equal(row.bestDominant,1)
    assert.deepEqual(row.bestIds,[1])
    assert.equal(analyze(request([feather(4,4)])).rows[0].rank,1)
})

test('三词条胚子以第一阶段喵喵分布逐项计算期望排名、严格超越和正向收益', () => {
    const piece = {...seed,level:3,mainTag:tag('attackStatic',86),normalTags:seed.normalTags.slice(0,3)}
    const single = analyzePotential(piece,{character:'雷电将军'})
    const stock = [feather(1,2),feather(2,1),feather(3,0)]
    const scores = stock.map(a => analyzePotential(a,{character:'雷电将军'}).current).sort((a,b)=>b-a)
    const p = buildProfiles([{name:'雷电将军',elem:'electro'}])[0]
    const result = analyze(request([piece,...stock],{keep:2},[p,{...p,id:'same'}]))
    const row = result.rows[0]
    const average = fn => single.distribution.reduce((sum,r) => sum + r.probability * fn(r.score),0)
    near(row.line,scores[1])
    near(row.expected,single.expected)
    near(row.expectedRank,average(score => 1 + scores.filter(x => x > score).length))
    near(row.chance,probabilityAtLeast(single.distribution,row.line))
    near(result.probability,row.chance)
    near(row.beatBest,average(score => Number(score > scores[0])))
    near(row.gainBest,average(score => Math.max(0,score-scores[0])))
})

test('特殊主词条规则可跨套装，联合评估排除候选组后再算空闲缺口', () => {
    const cup = (id,set) => ({ ...feather(id,0,set), position:'cup', mainTag:tag('elementalMastery',187) })
    const rules = [{slot:'cup',main:'elementalMastery',tags:['critical'],reserve:2}]
    const input = request([cup(1,'a'),cup(2,'b'),cup(3,'b')],{rules,joint:[1,2]})
    const result = analyze(input)
    assert.equal(result.scarcity.total,1)
    assert.equal(result.scarcity.rules[0].available,1)
    assert.equal(result.scarcity.gap,-1)
    delete input.id
    input.filter={reserve:'short'}
    assert.deepEqual(analyze(input).ids,[1,2,3])
    input.settings.joint=[]
    input.filter={reserve:'extra'}
    assert.deepEqual(analyze(input).ids,[1,2,3])
})

test('批量竞争结果保留每件的联合概率、并列达标和储备，坏数据按编号返回', () => {
    const input = request([seed, feather(1,1), feather(2,1), feather(3,0),
        {...seed,id:99,level:0}], {keep:1}, [role(),{...role(),id:'copy'}])
    delete input.id
    const report = analyze({...input, report:true})
    assert.deepEqual(report.invalidIds,[99])
    const entry = id => report.entries.find(r => r.id === id)
    near(entry(8).probability,1/16)
    assert.equal(entry(1).probability,1)
    assert.equal(entry(3).probability,0)
    assert.equal(entry(8).scarcity.finished,3)
    assert.equal(entry(8).rows[0].third,11)
    assert.equal(entry(8).rows[0].line,22.1)
    assert.equal(entry(8).rows[0].distribution,undefined)
})
