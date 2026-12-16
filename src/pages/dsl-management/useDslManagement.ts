import { computed, onActivated, onScopeDispose, reactive, shallowRef, watch } from 'vue'
import { useMediaQuery } from '@vueuse/core'
import { characterData } from '@/assets/character'
import { weaponByType, weaponData } from '@/assets/weapon'
import { buffData, buffFlat } from '@/assets/buff'
import { targetFunctionByCharacterName } from '@/assets/target_function'
import { useI18n } from '@/i18n/i18n'
import { useCharacter } from '@/composables/character'
import { newEnemyConfig } from '@/composables/enemy'
import { getWeaponDefaultConfigWasmInterface } from '@/utils/weapon'
import { deepCopy, downloadString } from '@/utils/common'
import { isPickerCharacter } from '@/import/character-summary.mjs'
import { nativeRequest } from '@/native/client.mjs'
import { useAccountStore } from '@/store/pinia/account'
import { cloudApi, cloudContextRevision } from '@/platform/cloud.mjs'
import { openContentShare } from '@/components/share/content-share.mjs'
import { listDslEntries, removeDslEntry, saveDslEntry, updateDistributedDslEntries } from '@/store/dsl-library'
import { generateDsl } from '@/algorithms/dsl-generator.mjs'
import { dslShareId, exportDslDocument, importDslDocument, validateDslDocument } from '@/algorithms/dsl-library.mjs'
import { defaultTargetPreview } from './default-target-preview'
import type { DslLibraryDocument, DslLibraryEntry, DslNamedBuff } from '@/types/dsl-library'
import type { IDslGeneratorState } from '@/types/preset'
import type { IWeapon, WeaponType } from '@/types/weapon'
import skillNames from '../../../beta-data/dsl-skill-names.json'

interface Editor {
    id: string
    existing: boolean
    name: string
    description: string
    source: string
    mode: 'source' | 'generator'
    generator: IDslGeneratorState
    weapon: string
    buffs: DslNamedBuff[]
}

interface DslServiceContext {
    url: string
    userId?: string
}

interface DslOperationContext {
    service: DslServiceContext
    isCurrent: () => boolean
    checkService: () => Promise<boolean>
}

interface ConfigField {
    name: string
    default: unknown
}

interface CatalogLabel {
    name: string
    nameLocale: number
}

type CharacterCatalogEntry = CatalogLabel & { avatar: string; element: string; star: number; weapon: WeaponType; config: ConfigField[] }
type WeaponCatalogEntry = CatalogLabel
type BuffCatalogEntry = CatalogLabel & { config: ConfigField[] }
type TargetCatalogEntry = CatalogLabel & { description: number | null }

const roles = characterData as Record<string, CharacterCatalogEntry>
const weaponsByType = weaponByType as Record<WeaponType, WeaponCatalogEntry[]>
const buffsByName = buffData as Record<string, BuffCatalogEntry>
const targetFunctions = targetFunctionByCharacterName as Record<string, TargetCatalogEntry[]>
const skillTokensByRole = skillNames as Record<string, Record<string, string>>

const defaultWeapon = (name: string): IWeapon => ({
    name, level: 90, ascend: false, refine: 1, params: getWeaponDefaultConfigWasmInterface(name),
})
const newEntryId = () => Array.from(crypto.getRandomValues(new Uint8Array(16)), byte => byte.toString(16).padStart(2, '0')).join('')
const hasWeaponOverrides = (generator: IDslGeneratorState | null) => generator?.states?.some(state => state.weapon) === true
function generatorBuffs(generator: IDslGeneratorState | null): DslNamedBuff[] {
    const buffs = generator?.states?.flatMap(state => state.buffs) ?? []
    // Identical configurations can share a template in the available BUFF list.
    return [...new Map(buffs.map(buff => [JSON.stringify([buff.name, buff.config]), buff])).values()]
}

export function useDslManagement() {
    const { ta } = useI18n()
    const account = useAccountStore()
    const roleDefaults = useCharacter()
    const previewRole = useCharacter()
    const eligibleRoles = computed(() => Object.values(roles).filter(role =>
        Object.prototype.hasOwnProperty.call(skillNames, role.name) && isPickerCharacter(role.name, ta(role.nameLocale))))
    const catalog = computed(() => ({ characters: Object.fromEntries(eligibleRoles.value.map(role => [role.name, role])),
        weapons: weaponData, buffs: buffData, skillNames }))
    const previewEnemy = newEnemyConfig()
    const wide = useMediaQuery('(min-width: 1100px)')
    const list = shallowRef<DslLibraryEntry[]>([])
    let loadRevision = 0
    let contextAccount = account.currentAccountId.value
    let generatorOnEntry: { source: string; fromSource: boolean }

    const vm = reactive({
        character: roleDefaults.characterName.value,
        characterOptions: computed(() => eligibleRoles.value
            .map(role => ({ value: role.name, label: ta(role.nameLocale), avatar: role.avatar, element: role.element, star: role.star }))
            .sort((a, b) => a.label.localeCompare(b.label, 'zh-CN'))),
        defaultFunction: computed(() => {
            const name = selectedRole()
            const target = targetFunctions[name]?.[0] ?? targetFunctions.common[0]
            return { name: target.name, title: ta(target.nameLocale), description: ta(target.description),
                ...defaultTargetPreview(target, roles[name], skillTokensByRole[name]) }
        }),
        entries: computed(() => list.value.filter(entry => entry.character === selectedRole())),
        draft: null as Editor | null,
        deleteTarget: null as DslLibraryEntry | null,
        linkImportOpen: false,
        shareLink: '',
        loading: true,
        busy: false,
        error: '',
        onlineStatus: '',
        wide,
        canSave: computed((): boolean => {
            const current = vm.draft
            return Boolean(current?.name.trim() && (current.mode === 'generator' || current.source.trim()))
        }),
        weaponOptions: computed(() => weaponsByType[roles[draft().generator.character].weapon]
            .map(weapon => ({ value: weapon.name, label: ta(weapon.nameLocale) }))),
        buffOptions: computed(() => (buffFlat as BuffCatalogEntry[]).map(buff => ({ value: buff.name, label: ta(buff.nameLocale) }))
            .sort((a, b) => a.label.localeCompare(b.label, 'zh-CN'))),
        availableBuffs: computed(() => draft().buffs),
        generatorInput: computed(() => ({
            character: roleDefaults.characterInterface.value, weapon: defaultWeapon(draft().weapon),
            enemy: previewEnemy, buffs: [], artifacts: [], artifact_config: null,
        })),
        async defaultSource(signal: AbortSignal) {
            const name = selectedRole()
            previewRole.characterName.value = name
            const input = {
                character: previewRole.characterInterface.value,
                weapon: defaultWeapon(weaponsByType[roles[name].weapon][0].name),
                enemy: previewEnemy, buffs: [], artifacts: [],
            }
            return nativeRequest(JSON.parse(JSON.stringify({operation:'target_source', input, goal:vm.defaultFunction.goal})), {signal})
        },
        selectCharacter,
        openNew,
        openEdit,
        closeEditor,
        setEditorMode,
        save,
        askDelete,
        closeDelete,
        confirmDelete,
        importFile,
        openLinkImport,
        closeLinkImport,
        importLink,
        exportEntry,
        shareEntry,
        updateOnline,
        selectWeapon,
        addBuff,
        removeBuff,
        updateBuff,
        buffLabel,
        buffConfigs,
    })

    function selectedRole(): string { return vm.character }
    function draft(): Editor { return vm.draft! }

    function showError(error: unknown) {
        vm.error = error instanceof Error ? error.message : String(error)
    }

    async function refresh(accountId: number) {
        const revision = ++loadRevision
        vm.loading = true
        try {
            const entries = await listDslEntries(accountId)
            if (revision === loadRevision) list.value = entries
        } catch (error) {
            if (revision === loadRevision) showError(error)
        } finally {
            if (revision === loadRevision) vm.loading = false
        }
    }

    watch([account.currentAccountId, account.reloadGeneration], ([id]) => {
        if (contextAccount !== id) {
            vm.draft = vm.deleteTarget = null
            vm.linkImportOpen = false
            vm.shareLink = ''
            vm.error = vm.onlineStatus = ''
            list.value = []
            contextAccount = id
        }
        void refresh(id)
    }, { immediate: true })

    onActivated(() => { if (!vm.loading && !vm.busy) void refresh(contextAccount) })
    let fileCheck: AbortController | undefined
    const cancelFileCheck = () => fileCheck?.abort()
    onScopeDispose(cancelFileCheck)
    watch([account.currentAccountId, account.reloadGeneration, account.applyingCloud], cancelFileCheck, {flush: 'sync'})

    function selectCharacter(name: string) {
        vm.character = name
        vm.error = vm.onlineStatus = ''
    }

    function openNew() {
        const character = selectedRole()
        roleDefaults.characterName.value = character
        const weapon = weaponsByType[roles[character].weapon][0]
        vm.error = ''
        vm.draft = {
            id: newEntryId(), existing: false, name: '', description: '', mode: 'generator', source: '',
            generator: { character, entries: [] },
            weapon: weapon.name, buffs: [],
        }
        rememberGenerator(false)
    }

    function openEdit(entry: DslLibraryEntry) {
        vm.error = ''
        roleDefaults.characterName.value = entry.character
        vm.draft = {
            id: entry.id, existing: true, name: entry.name, description: entry.description ?? '',
            source: entry.source, mode: entry.generator ? 'generator' : 'source',
            generator: entry.generator ? deepCopy(entry.generator) : { character: entry.character, entries: [] },
            weapon: editingWeapon(entry) ?? weaponsByType[roles[entry.character].weapon][0].name,
            buffs: deepCopy(generatorBuffs(entry.generator)),
        }
        rememberGenerator(false)
    }

    function editingWeapon(entry: DslLibraryEntry): string | null {
        if (!hasWeaponOverrides(entry.generator)) return null
        // Development previews saved the weapon used by the editor in the conditions object.
        const previewRecord = entry as DslLibraryEntry & { conditions?: { weapon: IWeapon } }
        return entry.weapon ?? previewRecord.conditions?.weapon.name ?? null
    }

    function closeEditor() {
        if (vm.busy) return
        vm.draft = null
        vm.error = ''
    }

    function rememberGenerator(fromSource: boolean) {
        generatorOnEntry = { source: generateDsl(draft().generator), fromSource }
    }

    function generatorWasEdited(current: Editor, source: string) {
        return current.generator.entries.length > 0 && source !== generatorOnEntry.source
    }

    function setEditorMode(mode: Editor['mode']) {
        const current = draft()
        if (current.mode === mode) return
        if (mode === 'generator') rememberGenerator(true)
        else {
            const source = generateDsl(current.generator)
            if (generatorWasEdited(current, source)) current.source = source
        }
        current.mode = mode
    }

    function askDelete(entry: DslLibraryEntry) {
        vm.error = ''
        vm.deleteTarget = entry
    }

    function closeDelete() {
        if (vm.busy) return
        vm.deleteTarget = null
        vm.error = ''
    }

    async function run(action: (accountId: number) => Promise<void>) {
        if (vm.busy) return
        const id = contextAccount
        vm.busy = true
        vm.error = ''
        try {
            await action(id)
        } catch (error) {
            if (contextAccount === id) showError(error)
        } finally {
            vm.busy = false
        }
    }

    function acceptEntries(id: number, result: { entries?: DslLibraryEntry[]; mirrorError?: unknown }) {
        if (contextAccount !== id) return false
        if (!result.entries) throw new Error('kuutar_dsl 条目或所属本地账户已删除')
        loadRevision++
        vm.loading = false
        list.value = result.entries
        if (result.mirrorError) {
            console.error(result.mirrorError)
            showError(new Error('kuutar_dsl 已写入本机，目录镜像写入失败：' + String(result.mirrorError)))
        }
        return true
    }

    function save() {
        const current = draft()
        return run(async id => {
            let generatedSource: string | null = null
            if (current.mode === 'generator') {
                const source = generateDsl(current.generator)
                if (!generatorOnEntry.fromSource || source === current.source || generatorWasEdited(current, source)) {
                    generatedSource = source
                }
            }
            const generator = generatedSource === null ? null : deepCopy(current.generator)
            const description = current.description.trim()
            const document: DslLibraryDocument = {
                name: current.name.trim(),
                ...(description ? { description } : {}),
                character: current.generator.character,
                source: generatedSource ?? current.source,
                generator,
                weapon: hasWeaponOverrides(generator) ? current.weapon : null,
            }
            validateDslDocument(document, catalog.value)
            const next = await saveDslEntry(id, { ...document, id: current.id }, current.existing)
            if (acceptEntries(id, next)) vm.draft = null
        })
    }

    function confirmDelete() {
        const { id: entryId } = vm.deleteTarget!
        return run(async id => {
            const next = await removeDslEntry(id, entryId)
            if (acceptEntries(id, next)) vm.deleteTarget = null
        })
    }

    function importFile(file: File) {
        return run(async id => {
            const generation = account.reloadGeneration.value
            const job = new AbortController()
            fileCheck = job
            const isCurrent = () => !job?.signal.aborted && !account.applyingCloud.value && account.currentAccountId.value === id
                && account.reloadGeneration.value === generation
            try {
                const raw = await file.text()
                if (!isCurrent()) return
                const document: DslLibraryDocument = importDslDocument(raw, catalog.value)
                await nativeRequest({operation: 'validate_dsl', source: document.source}, {signal: job.signal})
                if (isCurrent()) await addImportedDocument(id, document, isCurrent)
            } catch (error) {
                if (isCurrent()) throw error
            } finally {
                fileCheck = undefined
            }
        })
    }

    async function addImportedDocument(id: number, document: DslLibraryDocument, isCurrent?: () => boolean) {
        const next = await saveDslEntry(id, { ...document, id: newEntryId() }, false, isCurrent)
        if (isCurrent && !isCurrent()) return false
        if (!acceptEntries(id, next)) return false
        vm.character = document.character
        return true
    }

    function openLinkImport() {
        vm.shareLink = vm.error = ''
        vm.linkImportOpen = true
    }

    function closeLinkImport() {
        if (vm.busy) return
        vm.linkImportOpen = false
        vm.shareLink = vm.error = ''
    }

    function withDslService(action: (accountId: number, context: DslOperationContext) => Promise<void>) {
        return run(async id => {
            const revision = cloudContextRevision()
            let invalidated = false
            const invalidate = () => { invalidated = true }
            const isCurrent = () => {
                if (account.applyingCloud.value || account.currentAccountId.value !== id
                    || cloudContextRevision() !== revision) invalidate()
                return !invalidated
            }

            const stop = watch([account.currentAccountId, account.reloadGeneration, account.applyingCloud], invalidate, { flush: 'sync' })
            window.addEventListener('mona-cloud-context-change', invalidate)
            try {
                if (!isCurrent()) return
                const config = await cloudApi('config')
                if (!isCurrent()) return
                const service = { url: config.url, userId: config.user?.id }
                const checkService = async () => {
                    if (!isCurrent()) return false
                    const latest = await cloudApi('config')
                    if (latest.url !== service.url || latest.user?.id !== service.userId) invalidate()
                    return isCurrent()
                }
                await action(id, { service, isCurrent, checkService })
            } catch (error) {
                if (isCurrent()) throw error
            } finally {
                stop()
                window.removeEventListener('mona-cloud-context-change', invalidate)
            }
        })
    }

    function importLink() {
        const link = vm.shareLink.trim()
        return withDslService(async (accountId, { service, isCurrent, checkService }) => {
            const id = dslShareId(link, service.url)
            const result = await cloudApi('v1/dsl-shares/' + id, 'GET', undefined, service)
            if (!await checkService()) return
            const document: DslLibraryDocument = validateDslDocument(result.document, catalog.value)
            if (await addImportedDocument(accountId, document, isCurrent)) {
                vm.linkImportOpen = false
                vm.shareLink = ''
            }
        })
    }

    function shareEntry(entry: DslLibraryEntry) {
        openContentShare('dsl', {
            title: entry.name, character: entry.character, source: entry.source, description: entry.description,
        })
    }

    function updateOnline() {
        const character = selectedRole()
        vm.onlineStatus = ''
        return withDslService(async (id, guard) => {
            const { service, isCurrent } = guard
            const result = await cloudApi('v1/dsl-catalog/' + character, 'GET', undefined, service)
            if (!isCurrent()) return
            if (result.character !== character || !Number.isInteger(result.revision) || result.revision < 0 || !Array.isArray(result.entries)) {
                throw new Error('kuutar_dsl 发布版本或条目列表无效')
            }
            const ids = new Set<string>()
            const entries = result.entries.map((entry: { id: string; document: DslLibraryDocument }) => {
                const document = validateDslDocument(entry.document, catalog.value)
                if (document.character !== character || !/^[0-9a-f-]{36}$/.test(entry.id) || ids.has(entry.id)) {
                    throw new Error('kuutar_dsl 条目标识、角色或重复项无效')
                }
                ids.add(entry.id)
                return { ...document, id: 'online:' + service.url + ':' + entry.id, distribution: { service: service.url, revision: result.revision } }
            })
            const saved = await updateDistributedDslEntries(id, character, service.url, result.revision, entries, guard)
            if (isCurrent() && acceptEntries(id, saved) && selectedRole() === character) vm.onlineStatus = '已更新'
        })
    }

    function exportEntry(entry: DslLibraryEntry) {
        return run(async () => {
            const filename = entry.name.replace(/[\\/:*?"<>|]/g, '_') + '.mona-dsl.json'
            await downloadString(exportDslDocument({ ...entry, weapon: editingWeapon(entry) }), 'application/json', filename)
        })
    }

    function selectWeapon(name: string) {
        const current = draft()
        if (name === current.weapon) return
        current.weapon = name
        for (const state of current.generator.states ?? []) delete state.weapon
    }

    function buffLabel(name: string): string { return ta(buffsByName[name].nameLocale) }
    function buffConfigs(name: string) { return buffsByName[name].config }

    function addBuff(name: string) {
        const configs = buffConfigs(name)
        const config = configs.length === 0 ? 'NoConfig'
            : { [name]: Object.fromEntries(configs.map(item => [item.name, deepCopy(item.default)])) }
        draft().buffs.push({ name, config })
    }

    function removeBuff(index: number) {
        draft().buffs.splice(index, 1)
    }

    function updateBuff(index: number, config: Record<string, unknown>) {
        const current = draft()
        const buff = current.buffs[index]
        current.buffs[index] = { name: buff.name, config: { [buff.name]: config } }
    }

    return vm
}
