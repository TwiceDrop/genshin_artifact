import { computed, ref } from 'vue'
import { characterData } from '@/assets/character'
import { weaponData } from '@/assets/weapon'
import { buffData } from '@/assets/buff'
import { useI18n } from '@/i18n/i18n'
import { isPickerCharacter } from '@/import/character-summary.mjs'
import { dslDocumentDigest, validateDslDocument } from '@/algorithms/dsl-library.mjs'
import { cloudApi } from '@/platform/cloud.mjs'
import { accountReady, useAccountStore } from '@/store/pinia/account'
import { showCalculationNotice, showProgressNotice } from '@/store/calculation-history'
import { distributedDslRevision, listDslEntries, updateDistributedDslEntries } from '@/store/dsl-library'
import type { DslLibraryDocument, DslLibraryEntry } from '@/types/dsl-library'
import skillNames from '../../beta-data/dsl-skill-names.json'
import { withDslService, type DslOperationContext } from './dsl-service'

export const dslCatalog = computed(() => {
    const { ta } = useI18n()
    const roles = characterData as Record<string, { nameLocale: number }>
    const characters = Object.fromEntries(Object.entries(roles).filter(([name, role]) =>
        Object.prototype.hasOwnProperty.call(skillNames, name) && isPickerCharacter(name, ta(role.nameLocale))))
    return { characters, weapons: weaponData, buffs: buffData, skillNames }
})

type Item = { id: string; digest: string }
type Role = { character: string; revision: number; entries: Item[] }
type Download = { id: string; revision: number; document: DslLibraryDocument }
const catalogPath = 'v1/dsl-catalog/'
const batchSize = 50

function readManifest(data: { roles: Role[] }) {
    if (!Array.isArray(data?.roles)) throw new Error('kuutar_dsl 云端清单格式无效')
    const roles = new Map<string, Role>()
    const ids = new Set<string>()
    for (const role of data.roles) {
        if (typeof role?.character !== 'string' || !Object.prototype.hasOwnProperty.call(dslCatalog.value.characters, role.character)
            || roles.has(role.character) || !Number.isSafeInteger(role.revision) || role.revision < 1 || !Array.isArray(role.entries)) {
            throw new Error('kuutar_dsl 清单角色或发布版本无效')
        }
        for (const item of role.entries) {
            if (typeof item?.id !== 'string' || !/^[0-9a-f]{8}-(?:[0-9a-f]{4}-){3}[0-9a-f]{12}$/.test(item.id)
                || ids.has(item.id) || typeof item.digest !== 'string' || !/^[0-9a-f]{64}$/.test(item.digest)) {
                throw new Error('kuutar_dsl 清单条目标识、内容版本或重复项无效')
            }
            ids.add(item.id)
        }
        roles.set(role.character, role)
    }
    return roles
}

async function syncCatalog(accountId: number, guard: DslOperationContext, updating: () => void) {
    const { service, isCurrent } = guard
    if (!service.url) throw new Error('请先设置在线服务地址')
    const roles = readManifest(await cloudApi(catalogPath + 'manifest', 'GET', undefined, service))
    if (!isCurrent()) return
    const local = await listDslEntries(accountId)
    const saved = new Map<string, DslLibraryEntry[]>()
    for (const entry of local) {
        if (entry.distribution?.service !== service.url) continue
        if (!saved.has(entry.character)) saved.set(entry.character, [])
        saved.get(entry.character)!.push(entry)
    }
    const revisions = new Map<string, number>()
    const documents = new Map<string, DslLibraryDocument>()
    const missing: (Item & { character: string; revision: number })[] = []
    const onlineId = (id: string) => 'online:' + service.url + ':' + id
    for (const { character, revision, entries } of roles.values()) {
        const current = saved.get(character) ?? []
        if (current.some(entry => entry.distribution!.revision > revision)) continue
        if (current.length === entries.length && entries.every((item, i) =>
            current[i].id === onlineId(item.id) && current[i].distribution!.revision === revision)) continue
        revisions.set(character, revision)
        const byId = new Map(current.map(entry => [entry.id, entry]))
        for (const item of entries) {
            const previous = byId.get(onlineId(item.id))
            if (previous && await dslDocumentDigest(previous) === item.digest) {
                documents.set(item.id, previous)
            } else {
                missing.push({ ...item, character, revision })
            }
        }
    }
    if (!isCurrent()) return
    if (!revisions.size) return false
    updating()
    for (let start = 0; start < missing.length; start += batchSize) {
        if (!isCurrent()) return
        const batch = missing.slice(start, start + batchSize)
        const path = catalogPath + 'batch?ids=' + batch.map(item => item.id).join(',')
        const result: { entries: Download[] } = await cloudApi(path, 'GET', undefined, service)
        if (!isCurrent()) return
        if (!Array.isArray(result?.entries) || result.entries.length !== batch.length) {
            throw new Error('kuutar_dsl 下载条目数量与清单不一致')
        }
        for (const [index, item] of batch.entries()) {
            const entry = result.entries[index]
            if (entry?.id !== item.id || entry.revision !== item.revision || entry.document?.character !== item.character
                || await dslDocumentDigest(entry.document) !== item.digest) {
                throw new Error('kuutar_dsl 下载内容与清单不一致 · ' + item.character + ' / ' + item.id)
            }
            documents.set(item.id, validateDslDocument(entry.document, dslCatalog.value))
        }
    }
    if (!isCurrent()) return
    const incoming: DslLibraryEntry[] = []
    for (const [character, revision] of revisions) {
        for (const { id } of roles.get(character)!.entries) {
            incoming.push({ ...documents.get(id)!, id: onlineId(id), distribution: { service: service.url, revision } })
        }
    }
    const savedResult = await updateDistributedDslEntries(accountId, service.url, revisions, incoming, guard)
    if (!isCurrent()) return
    if (!savedResult.entries) throw new Error('kuutar_dsl 本地账户或手法版本已变更')
    distributedDslRevision.value++
    if (savedResult.mirrorError) throw new Error('kuutar_dsl 已写入本机，目录镜像写入失败：' + String(savedResult.mirrorError))
    return true
}

export const dslUpdating = ref(false)
let pending: Promise<boolean | undefined> | undefined

// CapacitorHttp reports the Java exception class in code, independently of the device language.
const networkErrors = new Set(['UnknownHostException', 'ConnectException', 'NoRouteToHostException',
    'SocketException', 'SocketTimeoutException'])

async function checkCatalog(automatic: boolean) {
    const notice = showProgressNotice('正在检查云端手法更新')
    try {
        await accountReady
        const id = useAccountStore().currentAccountId.value
        const changed = await withDslService(id, guard =>
            syncCatalog(id, guard, () => notice.update('正在更新云端手法数据库')))
        if (changed !== undefined) showCalculationNotice('success', changed ? '云端手法数据库已更新' : '云端手法数据库已是最新')
        return changed
    } catch (error) {
        if (networkErrors.has((error as { code?: string })?.code ?? '')) {
            const message = '手法更新失败，请检查网络连接后重试。'
            if (!automatic) {
                console.error('云端手法更新失败', error)
                showCalculationNotice('error', message)
            }
            throw Object.assign(new Error(message), { cause: error })
        }
        showCalculationNotice('error', '云端手法更新失败：' + (error instanceof Error ? error.message : String(error)))
        throw error
    } finally {
        notice.close()
    }
}

export function updateOnlineDsl({ automatic = false } = {}) {
    if (automatic && globalThis.navigator?.onLine === false) return Promise.resolve(undefined)
    if (!pending) {
        dslUpdating.value = true
        pending = checkCatalog(automatic).finally(() => {
            pending = undefined
            dslUpdating.value = false
        })
    }
    return pending
}
