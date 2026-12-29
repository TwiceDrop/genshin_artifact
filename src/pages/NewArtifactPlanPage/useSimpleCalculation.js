import { computed, ref, shallowRef, watch, onBeforeUnmount, nextTick } from 'vue'
import characters from '@/assets/_gen_character'
import names from '../../../beta-data/dsl-skill-names.json'
import { buffData } from '@buff'
import { defaultCharacterSkill } from '@/composables/character'
import { newEnemyConfig } from '@/composables/enemy'
import { newDefaultArtifactConfigForWasm } from '@/utils/artifacts'
import { artifactSetNamesToConstraintSetMode, newArtifactSetTypes } from '@/utils/preset'
import { convertArtifact, convertArtifactName } from '@/utils/converter'
import { snapshotPreset } from '@/utils/preset-workflow.mjs'
import { usePresetStore } from '@/store/pinia/preset'
import { useMiyousheStore } from '@/store/pinia/miyoushe'
import { useArtifactStore } from '@/store/pinia/artifact'
import { useAccountStore } from '@/store/pinia/account'
import { calculationHistory } from '@/store/calculation-history'
import { historyMembers, buildIds } from '@/algorithms/calculation-history.mjs'
import { artifactExclusionGroups } from '@/import/role-presets'
import { singleSearchReservedIds } from '@/algorithms/artifact-ownership.mjs'
import { simpleScene, fourPiece, simpleMinArtifactLevel } from '@/algorithms/simple-calculation.mjs'
import { prepareCompanion, simpleInput } from '@/native/simple-calculation.mjs'
import { single } from '@/native/single.mjs'
import { nativeSingleOptimize } from '@/native/optimize.mjs'

const copy = value => JSON.parse(JSON.stringify(value))
const emptySlot = () => ({ name: '', preset: '', set: 'any' })

export function useSimpleCalculation(props, emit, ta) {
    const presets = usePresetStore()
    const roster = useMiyousheStore()
    const inventory = useArtifactStore()
    const account = useAccountStore()
    const slots = ref(Array.from({ length: 4 }, emptySlot))
    const team = ref([])
    const scene = shallowRef(null)
    const error = ref('')
    const busy = ref(false)
    const progress = ref(null)
    const result = shallowRef(null)
    const questions = ref(null)
    const answersOpen = ref(false)
    const output = ref(null)
    const config = newDefaultArtifactConfigForWasm()
    const members = computed(() => slots.value.map((slot, index) => {
        if (!slot.name) return slot
        const entry = roster.data.value.entries.find(row => row.uid === roster.selectedUid.value &&
            presets.getPreset(row.presetName)?.item.character.name === slot.name)
        // Skipping the preset changes only the equipment source. Keep the
        // selected build's talents, constellation and weapon, even without a UID.
        const profileName = slot.preset || entry?.presetName
        const profile = presets.getPreset(profileName)?.item
        const preset = slot.skipPreset ? '' : slot.preset
        const game = !preset && index === 0 ? props.gameEquipment(entry) : null
        const items = preset
            ? (profile?.artifactIds || []).map(id => inventory.getArtifact(id))
            : game?.items || []
        return { ...slot, entry, profileName, profile, preset, items, game, character: profile?.character, weapon: profile?.weapon }
    }))
    const missing = computed(() => team.value.some(member => member.fields.some(field => member.values[field] == null)))
    const hasFields = computed(() => team.value.some(member => member.fields.length))
    const teamArtifactIds = computed(() => new Set(members.value.slice(1).flatMap(member =>
        member.preset ? member.items.filter(Boolean).map(item => item.id) : [])))
    const reservations = computed(() => {
        const target = members.value[0]
        const data = roster.data.value
        const stock = inventory.artifacts.value
        const choices = artifactExclusionGroups(data, presets.presets.value, roster.selectedUid.value)
        const ids = singleSearchReservedIds(choices, data.excludedArtifactPresets, target.entry, stock)
        return props.reservedPieces(target.name, target.items?.filter(Boolean).map(item => item.id) || [], ids, teamArtifactIds.value)
    })
    let controller = null
    function cancel() { controller?.abort() }
    onBeforeUnmount(cancel)
    function clearSearch() {
        cancel()
        result.value = null
        error.value = ''
    }
    // A target set only constrains the search. Keep edits for unaffected
    // teammates even if another slot changes before the next calculation.
    const edits = new Map()
    watch(() => JSON.stringify(members.value.map((m, index) => [m.name, m.profileName, m.preset, index ? m.set : null,
        m.character, m.weapon, m.items])), () => {
        clearSearch()
        for (const member of team.value) {
            const manual = member.fields.filter(key => member.initial[key] !== member.values[key])
            if (manual.length) edits.set(member.name, { profileName: member.profileName, preset: member.preset, set: member.set,
                values: Object.fromEntries(manual.map(key => [key, member.values[key]])) })
        }
        for (const name of edits.keys()) {
            if (!members.value.slice(1).some(member => member.name === name)) edits.delete(name)
        }
        scene.value = null
        team.value = []
        answersOpen.value = false
    })
    watch(() => slots.value[0].set, clearSearch)
    watch(() => team.value.map(member => member.values), () => {
        result.value = null
        error.value = ''
    }, { deep: true, flush: 'sync' })
    // Locking a piece and editing its stats both update the existing map entry in place.
    watch([reservations, () => Array.from(inventory.artifacts.value.values(),
        item => [item.omit, item.contentHash])], clearSearch)

    async function prepare(signal) {
        const [target, ...others] = members.value
        if (!target.name) throw new Error('请先选择角色')
        const selected = others.filter(slot => slot.name)
        for (const slot of [target, ...selected]) {
            if (!slot.character || !slot.weapon) throw new Error(ta(characters[slot.name].nameLocale) + ' · 请先添加角色资料')
        }
        if (target.game && !target.game.items) throw new Error(target.game.description)
        if (target.items.length !== 5 || !target.items.every(Boolean)) throw new Error('当前穿戴不完整')
        const plan = simpleScene(target.character, selected, characters, names, defaultCharacterSkill(target.name))
        plan.weapon = copy(target.weapon)
        plan.sources = selected.map(slot => {
            const gear = slot.preset ? slot.items.filter(Boolean).map(convertArtifact) : []
            const override = slot.set === 'any' ? null : convertArtifactName(slot.set)
            if (!slot.preset && !override) throw new Error(ta(characters[slot.name].nameLocale) + ' · 选择套装')
            if (slot.preset && !override && gear.length !== 5) throw new Error(ta(characters[slot.name].nameLocale) + ' · 当前穿戴不完整')
            return { name: slot.name, character: slot.character, weapon: slot.weapon, profileName: slot.profileName, preset: slot.preset,
                set: override || fourPiece(gear), override, gear }
        })
        const prepared = []
        for (const slot of plan.sources) {
            const source = await prepareCompanion(slot, plan, config, signal)
            const previous = edits.get(slot.name)
            if (previous && previous.preset === slot.preset && previous.profileName === slot.profileName) {
                for (const field of source.fields) {
                    if (field in previous.values) {
                        source.values[field] = previous.set === source.set ? previous.values[field] : null
                    }
                }
            }
            prepared.push(source)
        }
        if (signal.aborted) return
        edits.clear()
        scene.value = plan
        team.value = prepared
        answersOpen.value = missing.value
        if (missing.value) {
            await nextTick()
            questions.value?.querySelector('input:placeholder-shown, input[aria-invalid="true"]')?.focus()
            questions.value?.scrollIntoView({ block: 'center' })
        }
    }

    async function search(signal) {
        const target = members.value[0]
        const plan = scene.value
        const setNames = target.set === 'any' ? [] : [target.set]
        const setTypes = setNames.length ? { four: true, pairs: false, loose: false } : newArtifactSetTypes()
        const enemy = newEnemyConfig()
        const input = await simpleInput(plan, team.value, buffData, enemy, config,
            artifactSetNamesToConstraintSetMode(setNames, setTypes), signal)
        const equipment = copy(target.items)
        const originalIds = equipment.map(item => item.id)
        const gear = equipment.map(convertArtifact)
        const preset = snapshotPreset({ name: '', character: input.character, weapon: input.weapon,
            enemy, infusion: 'None', artifactIds: originalIds, skill: plan.skill, buffs: input.buffs,
            targetFunction: input.target_function, targetMode: 'generator', dslGenerator: input.simpleGenerator ?? plan.generator,
            dslSource: input.target_function.dsl_source, useDSL: true, artifactEffectMode: 'custom', artifactConfig: input.artifact_config,
            filter: { sandMainStats: [], gobletMainStats: [], headMainStats: [] },
            constraint: { setNames, setTypes, minRecharge: 1 }, algorithm: input.algorithm })
        const before = await single.targetScore(input, gear, signal)
        if (signal.aborted) return
        const simpleTeamArtifactIds = [...teamArtifactIds.value]
        const initial = { before, preset, equipment, simpleTeamArtifactIds, input: { ...input, skill: plan.skill }, results: [] }
        result.value = initial
        await nextTick()
        output.value?.scrollIntoView({ block: 'nearest' })
        const reserved = reservations.value
        const stock = [...inventory.artifacts.value.values()]
        const artifacts = stock.filter(item =>
            item.level >= simpleMinArtifactLevel && !item.omit && !reserved.has(item.id)).map(convertArtifact)
        const items = Object.fromEntries(stock.map(item => [item.id, copy(item)]))
        const view = { preset, enemy, skill: plan.skill, infusion: 'None', singleConfig: input.artifact_config, simpleTeamArtifactIds }
        const detail = { input, items, artifacts, view, originalItems: Object.fromEntries(equipment.map(a => [a.id, a])) }
        const label = ta(characters[target.name].nameLocale)
        if (signal.aborted) return
        const job = calculationHistory.start({ accountId: account.currentAccountId.value, kind: 'single', label,
            members: historyMembers([input], detail.originalItems, [originalIds]) }, detail, async context => {
            // The worn snapshot is the comparison baseline. Eligible pieces already
            // compete in the search, so only its ranked candidates can be recommended.
            const results = await nativeSingleOptimize(input, artifacts, {
                signal: context.signal,
                onProgress(value) { progress.value = value.percent; context.onProgress(value) },
            })
            const best = results.length ? buildIds(results[0]) : []
            return { detail: { ...detail, results },
                summary: { members: historyMembers([input], items, [best]) } }
        })
        const stop = () => job.controller.abort()
        signal.addEventListener('abort', stop, { once: true })
        try {
            const { detail: { results } } = await job.promise
            if (signal.aborted) return
            if (!results.length) throw new Error('未找到符合条件的配装')
            result.value = { ...initial, results, items, best: results[0].value,
                pieces: buildIds(results[0]).map(id => items[id]) }
        } finally {
            signal.removeEventListener('abort', stop)
        }
    }

    async function run() {
        if (busy.value) return
        controller = new AbortController()
        const { signal } = controller
        error.value = ''
        result.value = null
        progress.value = null
        busy.value = true
        emit('running', true)
        try {
            if (!scene.value) await prepare(signal)
            if (!signal.aborted && !missing.value) await search(signal)
        } catch (failure) {
            if (!signal.aborted && failure.name !== 'AbortError') error.value = failure.message || String(failure)
        } finally {
            busy.value = false
            emit('running', false)
            controller = null
        }
    }
    return { slots, members, scene, team, busy, progress, result, error, run, cancel,
        missing, hasFields, questions, answersOpen, output }
}
