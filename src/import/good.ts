import mainStats from './data/good-main-stat.json'
import { goodArtifactSlots, goodArtifactStats } from './data/good-artifact-keys.mjs'
import { artifactsData } from '@/assets/artifacts'
import { characterData } from '@/assets/character'
import { artifactTags, mainStatMap } from '@/constants/artifact'
import { hasSubstatConflict } from '@/algorithms/artifact-substat-rolls.mjs'
import { convertArtifactName, convertArtifactNameBack } from '@/utils/converter'
import { useI18n } from '@/i18n/i18n'
import type { ArtifactPosition, ArtifactStatName, IArtifact, IArtifactContentOnly, IArtifactTag } from '@/types/artifact'

const slots = goodArtifactSlots as Record<string, ArtifactPosition>
const stats = goodArtifactStats as Record<string, ArtifactStatName>
const slotKeys = Object.fromEntries(Object.entries(slots).map(([key, position]) => [position, key]))
const statKeys = Object.fromEntries(Object.entries(stats).map(([key, name]) => [name, key]))

const mainStatTable: Record<number, Record<string, number[]>> = mainStats

export function artifactMainValue(name: ArtifactStatName, star: number, level: number) {
    const key = statKeys[name]
    const value = mainStatTable[star]?.[key]?.[level]
    return value === undefined || key.endsWith('_') ? value : Math.round(value)
}

// Standard GOOD keys for sets whose Mona/WASM names differ.
const sets: Record<string, string> = {
    NightOfTheSkysUnveiling: 'RealmMirrorNight',
    SilkenMoonsSerenade: 'SpinMoonSerenade',
    CelestialGift: 'HeavensGift'
}
const setKeys = new Map(Object.entries(sets).map(([key, name]) => [name, key]))
const locations: Record<string, string> = { Traveler: '旅行者', Manekin: '奇偶·男性', Manekina: '奇偶·女性' }

class GoodArtifactError extends Error {}

function convertGoodArtifact(a: any, label: string, ta: ReturnType<typeof useI18n>['ta'], source: string): IArtifactContentOnly & { equip?: string } {
    const setKey = a?.setKey
    const setName = Object.prototype.hasOwnProperty.call(sets, setKey) ? sets[setKey] : convertArtifactNameBack(setKey)
    if (!Object.prototype.hasOwnProperty.call(artifactsData, setName))
        throw new GoodArtifactError(`${label}：未知套装 ${setKey}`)
    const position = slots[a.slotKey], name = stats[a.mainStatKey]
    if (!Object.prototype.hasOwnProperty.call(mainStatMap, position) || !mainStatMap[position].some(stat => stat === name))
        throw new GoodArtifactError(`${label}：部位或主词条无法识别 ${a.slotKey} / ${a.mainStatKey}`)
    const value = artifactMainValue(name, a.rarity, a.level)
    if (!Number.isInteger(a.rarity) || !Number.isInteger(a.level) || value === undefined)
        throw new GoodArtifactError(`${label}：不支持的星级或等级 ${a.rarity} / ${a.level}`)
    const initialValues: Record<string, number> = {}
    const convertSubstat = (s: any) => {
        const key = s?.key
        if (!['hp', 'hp_', 'atk', 'atk_', 'def', 'def_', 'eleMas', 'enerRech_', 'critRate_', 'critDMG_'].includes(key) || !Number.isFinite(s.value))
            throw new GoodArtifactError(`${label}：副词条无法识别 ${key}`)
        if (s.value <= 0)
            throw new GoodArtifactError(`${label}：副词条数值必须大于 0（${artifactTags[stats[key]].chs}）`)
        if (s.initialValue !== undefined) initialValues[key] = s.initialValue
        return { name: stats[key], value: key.endsWith('_') ? s.value / 100 : s.value }
    }
    // Only the explicit empty slot is padding. Unknown stats still report the piece number.
    const filled = (s: any) => !(source === 'Moongazer' && s?.key === '' && s.value === 0)
    if (!Array.isArray(a.substats)) throw new GoodArtifactError(`${label}：副词条无法识别 substats`)
    const normalTags: IArtifactTag[] = a.substats.filter(filled).map(convertSubstat)
    let unactivatedTags: IArtifactContentOnly['normalTags'] = []
    if ((a.level === 0 || (a.rarity === 5 && a.level < 4)) && normalTags.length === 3 && a.unactivatedSubstats?.length) {
        if (!Array.isArray(a.unactivatedSubstats)) throw new GoodArtifactError(`${label}：副词条无法识别 unactivatedSubstats`)
        const pending = a.unactivatedSubstats.filter(filled)
        if (pending.length === 1) unactivatedTags = pending.map(convertSubstat)
    }
    if (hasSubstatConflict(name, [...normalTags, ...unactivatedTags].map(tag => tag.name)))
        throw new GoodArtifactError(`${label}：副词条不能重复或与主词条相同`)
    let equip = a.location
    const character = characterData[a.location as keyof typeof characterData]
    if (character) equip = ta(character.nameLocale)
    else if (locations[equip]) equip = locations[equip]
    // GOOD stores the original wearer key and game lock independently of the
    // scanner, translated display name and local optimizer exclusion (omit).
    const { location, lock, totalRolls, astralMark, elixirCrafted } = a
    const hasMetadata = typeof location === 'string' || typeof lock === 'boolean' || source === 'Moongazer' ||
        (source === 'MonaArtifact' && (totalRolls !== undefined || astralMark !== undefined ||
            elixirCrafted !== undefined || Object.keys(initialValues).length > 0))
    return {
        setName, position, star: a.rarity, level: a.level,
        ...(hasMetadata ? { good: { location, lock, totalRolls, astralMark, elixirCrafted, initialValues } } : {}),
        mainTag: { name, value },
        normalTags, unactivatedTags, equip
    }
}

export function convertGoodArtifacts(raw: any, failures?: string[], wearers?: Map<IArtifactContentOnly, string>) {
    if (![1, 2, 3].includes(raw.version)) throw new Error(`不支持 GOOD 版本：${raw.version}`)
    if (!Array.isArray(raw.artifacts)) throw new Error('GOOD 文件未包含圣遗物数组 artifacts')
    const result: Record<ArtifactPosition, ReturnType<typeof convertGoodArtifact>[]> = { flower: [], feather: [], sand: [], cup: [], head: [] }
    const { ta } = useI18n()
    raw.artifacts.forEach((a: any, index: number) => {
        const label = `GOOD 第 ${index + 1} 件圣遗物`
        try {
            const artifact = convertGoodArtifact(a, label, ta, raw.source)
            result[artifact.position].push(artifact)
            if (a.location) wearers?.set(artifact, a.location)
        } catch (error) {
            if (!failures || !(error instanceof GoodArtifactError)) throw error
            failures.push(error.message)
        }
    })
    return result
}

export function convertGoodWarehouse(raw: any) {
    const failures: string[] = []
    // Keep the original key for grouping, independent of the translated display name.
    const wearers = new Map<IArtifactContentOnly, string>()
    const artifacts = convertGoodArtifacts(raw, failures, wearers)
    if (Object.values(artifacts).every(group => group.length === 0)) {
        if (failures.length) throw new AggregateError(failures, failures[0])
        throw new Error('文件中没有可导入的圣遗物')
    }
    return { artifacts, failures, wearers }
}

function exportGoodSubstat(stat: IArtifactTag, good: IArtifact['good']) {
    const key = statKeys[stat.name]
    const initialValue = good?.initialValues[key]
    return { key, value: key.endsWith('_') ? stat.value * 100 : stat.value,
        ...(initialValue !== undefined ? { initialValue } : {}) }
}

export function exportGoodWarehouse(artifacts: readonly IArtifact[]) {
    return {
        format: 'GOOD',
        version: 3,
        source: 'MonaArtifact',
        artifacts: artifacts.map(item => ({
            setKey: setKeys.get(item.setName) ?? convertArtifactName(item.setName),
            slotKey: slotKeys[item.position],
            level: item.level,
            rarity: item.star,
            mainStatKey: statKeys[item.mainTag.name],
            location: item.good?.location ?? '',
            lock: item.good?.lock ?? Boolean(item.omit),
            ...(item.good && { totalRolls: item.good.totalRolls, astralMark: item.good.astralMark, elixirCrafted: item.good.elixirCrafted }),
            substats: item.normalTags.map(stat => exportGoodSubstat(stat, item.good)),
            ...(item.unactivatedTags?.length || item.good ? {
                unactivatedSubstats: (item.unactivatedTags ?? []).map(stat => exportGoodSubstat(stat, item.good))
            } : {}),
        })),
    }
}
