import { computed, ref, shallowRef, onBeforeUnmount, reactive } from 'vue'
import characters from '@/assets/_gen_character'
import { artifactsData } from '@/assets/artifacts'
import { weaponData } from '@/assets/weapon'
import { targetFunctionData } from '@/assets/target_function'
import locale from '@/i18n/generated/zh-cn.json'
import { useAccountStore } from '@/store/pinia/account'
import { usePresetStore } from '@/store/pinia/preset'
import { useMiyousheStore } from '@/store/pinia/miyoushe'
import { buildProfiles, characterRoster, coverage } from '@/algorithms/artifact-match-profiles.mjs'
import { createScoreWorkerClient } from '@/algorithms/artifact-score/worker-client.mjs'

export const roster = characterRoster(characters, locale)
export const matchRoleOptions = roster.map(({name,ids}) => {
    const { avatar, element, star } = characters[ids[0]]
    return { value:name, label:name, avatar, element, star }
})
const byId = new Map(roster.flatMap(r => r.ids.map(id => [id, r])))
export const names = roster.map(r => ({ label: r.name, value: r.name, icon: characters[r.ids[0]].avatar }))
    .sort((a,b) => a.label.localeCompare(b.label, 'zh-CN'))
export const setLabels = Object.fromEntries(Object.entries(artifactsData).map(([id,set]) => [id, locale[set.nameLocale]]))
export const setOptions = Object.entries(artifactsData).filter(([,set]) => set.maxStar === 5)
    .map(([id]) => ({ value: setLabels[id], label: setLabels[id] }))
export const slots = { sand: '时之沙', cup: '空之杯', head: '理之冠' }
export const labels = { atk: '攻击力', hp: '生命值', def: '防御力', mastery: '元素精通', recharge: '元素充能效率',
    cpct: '暴击率', cdmg: '暴击伤害', dmg: '元素伤害', phy: '物理伤害', heal: '治疗加成' }

function presetProfile({ name: preset, item }) {
    const role = byId.get(item.character.name)
    if (!role) return []
    const { character, weapon, filter, targetFunction, constraint } = item
    const weaponName = locale[weaponData[weapon?.name]?.nameLocale]
    const objective = locale[targetFunctionData[targetFunction?.name]?.nameLocale] || targetFunction?.name
    const options = { weaponName, weaponAffix: weapon?.refine, cons: character.constellation,
        scoreMode: character.params?.Vesna?.radiance ? 'stellar' : 'normal' }
    const requested = constraint?.setNames?.map(key => setLabels[key]).filter(Boolean)
    return [{ name: role.name, preset, options, objective, ...(requested?.length ? { best: requested } : {}),
        minRecharge: constraint?.minRecharge, minMastery: constraint?.minElementalMastery,
        panelBound: !!(constraint?.minHp || constraint?.minAttack || constraint?.minDefense || constraint?.minCritical ||
            constraint?.minCriticalDamage || Object.keys(constraint?.panelMax || {}).length ||
            Object.entries(item.panelSearch?.bounds || {}).some(([key,x]) => x.min > (key === 'recharge' ? 1 : 0) || x.max != null)),
        filter: { sand: filter?.sandMainStats, cup: filter?.gobletMainStats, head: filter?.headMainStats } }]
}

export function useMatchCatalog() {
    const accounts = useAccountStore(), presets = usePresetStore(), game = useMiyousheStore()
    const key = computed(() => 'mona_account_artifact_profiles_' + accounts.currentAccountId.value)
    // The app shell shares this catalog. Only read the current account when an analysis page needs it.
    const preferences = computed(() => {
        const saved = localStorage.getItem(key.value)
        return reactive(saved ? JSON.parse(saved) : { changes: {}, favorites: [] })
    })
    function save(patch) {
        const next = { ...preferences.value, ...patch }
        localStorage.setItem(key.value, JSON.stringify(next))
        Object.assign(preferences.value, patch)
    }
    const changes = computed(() => preferences.value.changes)
    const builds = computed(() => presets.allFlat.value.flatMap(presetProfile))
    const profiles = computed(() => buildProfiles(roster, builds.value, changes.value))
    const missing = computed(() => coverage(roster, profiles.value))
    const owned = computed(() => game.data.value.entries.filter(e => e.uid === game.selectedUid.value).map(e => {
        const id = presets.presets.value[e.presetName]?.item.character.name
        return byId.get(id)?.name || e.label
    }))
    const presetNames = computed(() => builds.value.map(p => p.name))
    return reactive({ profiles, missing, owned, presetNames, preferences, key, save })
}

export function makeMatchWorker() {
    return new Worker(new URL('../../workers/artifact_match.worker.js', import.meta.url))
}

export function useMatchWorker(cacheLimit = 3, workerFactory = makeMatchWorker) {
    return useWorkerJob(createScoreWorkerClient(workerFactory, cacheLimit))
}

export function useWorkerJob(client) {
    const result = shallowRef(null), progress = ref(null), error = ref('')
    let sequence = 0
    function cancel() {
        sequence++
        if (progress.value) client.cancel()
        progress.value = null
    }
    async function run(request) {
        const id = ++sequence
        result.value = null
        error.value = ''
        progress.value = { done: 0, total: request.items?.length ?? request.profiles.length }
        try {
            const response = await client.run(JSON.parse(JSON.stringify(request)), state => { progress.value = state })
            if (id === sequence) result.value = response
        } catch (cause) {
            if (id === sequence) {
                console.error('适配角色', cause)
                error.value = cause.message
            }
        } finally {
            if (id === sequence) progress.value = null
        }
    }
    onBeforeUnmount(() => { cancel(); client.clear() })
    return { result, progress, error, cancel, run }
}
