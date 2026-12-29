import assert from 'node:assert/strict'
import test from 'node:test'
import { JSDOM } from 'jsdom'
import { loadSimpleCalculator, loadSimpleComponent } from './helpers/simple-calculator.mjs'

const { window } = new JSDOM('<main></main>')
for (const key of ['window', 'document', 'Element', 'HTMLElement', 'SVGElement', 'Node']) globalThis[key] = window[key]
const vue = await import('vue')
const { h, ref, nextTick } = vue

function profile(name, level, weapon) {
    return { name, item: {
        character: { name: 'Amber', level, constellation: 2, skill3: 7 }, weapon: { name: weapon },
        artifactIds: [40, 15, 78, 21, 53],
    } }
}
function setup(t, index, list, entries = []) {
    const inventory = new Map(list[0].item.artifactIds.map(id => [id, { id }]))
    const presets = ref(Object.fromEntries(list.map(p => [p.name, p])))
    const controls = ({ options, ...props }) => options.map(o =>
        h('button', { onClick: () => props['onUpdate:modelValue'](o.value) }, o.label))
    const imports = {
        vue,
        '@/store/pinia/preset': { usePresetStore: () => ({
            getPreset: name => presets.value[name], allFlat: ref(list), presets, displayName: String,
        }) },
        '@/store/pinia/miyoushe': { useMiyousheStore: () => ({ data: ref({ entries }), selectedUid: ref('test') }) },
        '@/store/pinia/artifact': { useArtifactStore: () => ({ artifacts: ref(inventory), getArtifact: id => inventory.get(id) }) },
        '@/store/pinia/account': { useAccountStore: () => ({}) },
        '@/utils/artifacts': { newDefaultArtifactConfigForWasm: () => ({}) },
        '@/import/role-presets': { artifactExclusionGroups: () => [] },
        '@/algorithms/artifact-ownership.mjs': { singleSearchReservedIds: () => new Set() },
        '@/algorithms/simple-calculation.mjs': { companions: ['Amber'], representativeHits: { Amber: 1 } },
        '@/assets/_gen_character': { default: { Amber: { nameLocale: '安柏' } } },
        '@weapon': { weaponData: { HuntersBow: { nameLocale: '猎弓' }, PolarStar: { nameLocale: '冬极白星' } } },
        '@/i18n/i18n': { useI18n: () => ({ ta: String }) },
        '@/components/ui/UiButton.vue': { default: 'button' },
        '@/components/ui/UiDialog.vue': { default: ({ modelValue }, { slots }) => modelValue && slots.default({}) },
        '@/components/ui/UiSegmentedControl.vue': { default: controls },
        '@/components/ui/UiSelect.vue': { default: controls },
        '@/components/select/CharacterAvatarOptions.vue': { default: ({ onSelect }) => h('button', { onClick: () => onSelect('Amber') }, '选安柏') },
        './SimpleSetPicker.vue': { default: ({ onSelect }) => h('button', { onClick: () => onSelect('noblesseOblige') }, '指定宗室') },
    }
    const Member = loadSimpleComponent('SimpleMember.vue', imports)
    const useSimpleCalculation = loadSimpleCalculator(imports)
    let vm
    const app = vue.createApp({ setup() {
        vm = useSimpleCalculation({
            gameEquipment: entry => entry && { items: entry.items },
            reservedPieces: () => new Set(),
        }, () => {}, String)
        return () => h(Member, { index, member: vm.members.value[index], taken: [],
            onChange: choice => { vm.slots.value[index] = choice } })
    } })
    app.component('i-ep-arrow-down', () => null)
    const root = document.querySelector('main')
    app.mount(root)
    t.after(() => app.unmount())
    return {
        member: () => vm.members.value[index],
        async press(...labels) {
            for (const label of labels) {
                const button = [...root.querySelectorAll('button')].find(b => b.textContent.includes(label))
                assert.ok(button, label)
                button.click()
                await nextTick()
            }
        },
    }
}

test('只有自建预设的队友跳过装备并指定套装后，保留养成和武器', async t => {
    const custom = profile('自建', 90, 'PolarStar')
    const { member, press } = setup(t, 1, [custom])
    await press('添加队友', '选安柏', '跳过预设', '指定宗室')
    assert.deepEqual(member().character, custom.item.character)
    assert.equal(member().weapon.name, 'PolarStar')
    assert.equal(member().set, 'noblesseOblige')
    assert.deepEqual(member().items, [])
    await press('预设')
    assert.deepEqual(member().items.map(piece => piece.id), custom.item.artifactIds)
})

test('多份自建预设由玩家选择资料，先跳过再选资料也不带入装备', async t => {
    const list = [profile('方案甲', 70, 'HuntersBow'), profile('方案乙', 90, 'PolarStar')]
    const { member, press } = setup(t, 1, list)
    await press('添加队友', '选安柏', '跳过预设', '指定宗室')
    assert.equal(member().profile, undefined)
    await press('方案乙')
    assert.equal(member().weapon.name, 'PolarStar')
    assert.equal(member().set, 'noblesseOblige')
    assert.deepEqual(member().items, [])
    assert.equal(document.querySelector('.controls .field span').textContent, '角色资料')
    await press('方案甲')
    assert.equal(member().character.level, 70)
    assert.equal(member().weapon.name, 'HuntersBow')
    assert.equal(member().set, 'noblesseOblige')
    assert.deepEqual(member().items, [])
    await press('预设')
    assert.equal(member().preset, '方案甲')
    assert.equal(document.querySelector('.controls .field span').textContent, '角色预设')
})

test('目标保留选定的自建资料，跳过时只读取当前 UID 游戏穿戴', async t => {
    const game = profile('导入', 70, 'HuntersBow')
    game.item.miyousheKey = 'test:Amber'
    const custom = profile('自建', 90, 'PolarStar')
    const items = [57, 12, 86, 26, 69].map(id => ({ id }))
    const { member, press } = setup(t, 0, [game, custom], [{ uid: 'test', presetName: '导入', items }])
    await press('选择角色', '选安柏', '自建', '跳过预设', '指定宗室')
    assert.equal(member().character.level, 90)
    assert.equal(member().weapon.name, 'PolarStar')
    assert.deepEqual(member().items, items)
    await press('预设')
    assert.equal(member().preset, '自建')
    assert.deepEqual(member().items.map(piece => piece.id), custom.item.artifactIds)
})

test('目标四件套必须能达到 +16，队友仍可模拟最高 +12 的套装', async t => {
    const { default: artifactsData } = await import('../src/assets/_gen_artifact.js')
    const Picker = loadSimpleComponent('SimpleSetPicker.vue', {
        vue, '@/assets/artifacts': { artifactsData }, '@util/utils': { getArtifactThumbnailURL: String },
        '@/i18n/i18n': { useI18n: () => ({ ta: String }) },
        '@/algorithms/artifact-substat-rolls.mjs': await import('../src/algorithms/artifact-substat-rolls.mjs'),
        '@/algorithms/simple-calculation.mjs': await import('../src/algorithms/simple-calculation.mjs'),
        '@/components/ui/UiButton.vue': { default: 'button' },
        '@/components/ui/UiDialog.vue': { default: ({ modelValue }, { slots }) => modelValue && slots.default() },
    })
    const root = document.querySelector('main')
    const target = ref(true)
    const app = vue.createApp({ render: () => h(Picker, { member: { set: 'any' }, target: target.value }) })
    app.component('i-ep-arrow-down', () => null)
    app.mount(root)
    t.after(() => app.unmount())
    root.querySelector('.set-trigger').click()
    await nextTick()
    const choices = () => [...root.querySelectorAll('.set-grid button')].map(el => el.textContent)
    const low = ['adventurer', 'luckyDog', 'travelingDoctor'].map(key => String(artifactsData[key].nameLocale))
    assert.ok(choices().includes(String(artifactsData.instructor.nameLocale)))
    assert.ok(low.every(label => !choices().includes(label)))
    target.value = false
    await nextTick()
    assert.ok(low.every(label => choices().includes(label)))
})
