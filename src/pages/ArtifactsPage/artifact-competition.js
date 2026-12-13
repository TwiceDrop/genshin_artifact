import { computed, inject } from 'vue'
import { selectUidInventory } from '@/import/uid-inventory.mjs'
import { useArtifactStore } from '@/store/pinia/artifact'
import { useKumiStore } from '@/store/pinia/kumi'
import { usePresetStore } from '@/store/pinia/preset'
import { useMiyousheStore } from '@/store/pinia/miyoushe'
import { selectProfiles } from '@/algorithms/artifact-match.mjs'
import { roster, setLabels } from './artifact-matching'

export const options = obj => Object.entries(obj).map(([value,label]) => ({ value,label }))
export const modes = { free:'自由换装', independent:'独立配装', hold:'保持当前装备', protect:'指定角色保护', team:'指定队伍' }
export const trainingRule = { level:80, pieces:4, enhancement:16 }
export const scopes = { all:'全部角色', owned:'已拥有角色', preset:'已有预设', focus:'重点培养', manual:'指定角色' }
export const pools = { auto:'按流派适配', set:'套装内', off:'全仓散件' }
export const positions = { flower:'生之花', feather:'死之羽', sand:'时之沙', cup:'空之杯', head:'理之冠' }
export const metrics = { rank:'当前排名',setRank:'套装内排名',offRank:'散件排名',expectedRank:'满级期望排名',
    bestRank:'理论最佳排名',chance:'动态达标概率',beatBest:'超越最佳概率',topN:'前 N 概率',
    dominant:'全面更优件数', freeDominant:'全面更优空闲件数', freeReplacements:'空闲替代件数' }
export const probabilities = ['chance','beatBest','topN']
export const num = n => n == null ? '—' : n.toFixed(1)
const byId = new Map(roster.flatMap(role => role.ids.map(id => [id,role.name])))
const defaults = { keep:5, minimum:null, mode:'free', pool:'auto', mixed:false, scope:'all', people:[],
    team:[], protected:[], priority:[], rules:[], joint:[], style:'' }

export function useCompetition(appraisal = false) {
    const desk = inject('appraisalCompetition',null)
    if (desk) return desk
    const catalog = inject('artifactMatch')
    const imports = useKumiStore()
    const inventory = useArtifactStore(), game = useMiyousheStore(), presets = usePresetStore()
    const shared = computed(() => ({ ...defaults, ...catalog.preferences.competition }))
    const account = computed(() => catalog.key + '/' + game.selectedUid.value)
    // Keep local training choices separate from ordinary warehouse filters.
    const selectionKey = computed(()=>'appraisalPeople/'+account.value)
    const selection = computed(()=>appraisal && catalog.preferences[selectionKey.value])
    const people = computed(()=>selection.value?.people || [])
    const settings = computed(()=>people.value.length
        ? {...shared.value,scope:'manual',people:people.value,style:selection.value.style}
        : shared.value)
    function selectPeople(next) {
        const previous=new Set(people.value)
        const unchanged=next.length===previous.size && next.every(name=>previous.has(name))
        catalog.save({[selectionKey.value]:{people:next,style:unchanged ? selection.value.style : ''}})
    }
    const currentEntries = computed(() => game.data.value.entries.filter(entry => entry.uid === game.selectedUid.value))
    const ownerName = entry => entry.label || byId.get(presets.presets.value[entry.presetName]?.item.character.name)
    const owners = computed(() => {
        const records = {}
        for (const entry of currentEntries.value) {
            const name = ownerName(entry)
            for (const id of entry.artifactIds || []) if (Number.isSafeInteger(id) && id >= 0 && inventory.artifacts.value.has(id)) records[id] = name
        }
        // GOOD may contain worn gear even when the game roster is empty.
        const prefix='good:'+game.selectedUid.value+':'
        const known=new Set(Object.values(records))
        for (const group of imports.kumisByDirId.value[1] || []) {
            if (!group.importKey?.startsWith(prefix)) continue
            const name=byId.get(group.importKey.slice(prefix.length)) || group.title
            if (known.has(name)) continue
            for (const id of group.artifactIds || []) if (inventory.artifacts.value.has(id) && !records[id]) records[id]=name
        }
        return records
    })
    function suggestPeople() {
        // Use imported levels and actual wear, including GOOD groups. Preset levels can be hypothetical.
        const slots = new Map()
        for (const entry of currentEntries.value) {
            if (entry.level >= trainingRule.level) slots.set(ownerName(entry), new Set())
        }
        for (const [id, name] of Object.entries(owners.value)) {
            const item = inventory.artifacts.value.get(Number(id))
            if (item.level >= trainingRule.enhancement) slots.get(name)?.add(item.position)
        }
        return roster.filter(({name}) => slots.get(name)?.size >= trainingRule.pieces).map(role => role.name)
    }
    const inventoryItems = computed(() => selectUidInventory(game.selectedUid.value, game.data.value, presets.presets.value,
        inventory.artifacts.value).filter(item => item.star === 5))
    const items = computed(() => inventoryItems.value.map(item => {
        const { id, setName, position, level, star, mainTag, normalTags, unactivatedTags } = item
        return { id, setName, position, level, star, mainTag, normalTags, unactivatedTags }
    }))
    function profilesFor(s) {
        const names = { owned:catalog.owned, focus:catalog.preferences.favorites, manual:s.people }[s.scope] || []
        return selectProfiles(catalog.profiles,s.scope,names).filter(p => (!s.style || p.id === s.style)
            && (s.mode !== 'team' || s.team.includes(p.name)))
    }
    const input = computed(() => {
        return { competition:true, account:account.value, profiles:profilesFor(settings.value), sets:setLabels, owners:owners.value,
            items:items.value, settings:settings.value }
    })
    function save(value) {
        const draft = JSON.parse(JSON.stringify(value))
        draft.rules = draft.rules.filter(rule => rule.reserve != null)
        if (people.value.length) {
            const {scope,people,style}=shared.value
            catalog.save({
                competition:{...draft,scope,people,style},
                [selectionKey.value]:{people:selection.value.people,style:draft.style},
            })
        } else catalog.save({ competition:draft })
    }
    return { account, input, inventoryItems, items, settings, profilesFor, save, people, selectPeople, suggestPeople }
}
