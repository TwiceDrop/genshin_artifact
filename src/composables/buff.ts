// @ts-ignore
import {buffData} from "@buff"
import {RandomIDProvider} from "@/utils/idProvider"
import type {IBuffWasm} from "@/types/preset"
import { isPrecisionInactive } from '@/algorithms/buff-groups/index.mjs'
import { polestarFieldState, updatePolestarField } from '@/algorithms/polestar-field.mjs'

export interface BuffEntry {
    id: number,
    name: string,
    config: any,
    lock: boolean,
    source_id?: string,
    source_character?: string,
    source_effect?: string,
}

export function useBuff() {
    const buffs = ref<BuffEntry[]>([])

    const idGenerator = new RandomIDProvider()
    const polestarState = computed(() => polestarFieldState(buffs.value))
    const polestarEnabled = computed({
        get: () => polestarState.value.enabled,
        set: (enabled: boolean) => { buffs.value = updatePolestarField(buffs.value, { enabled }, () => idGenerator.generateId()) },
    })
    const polestarStacks = computed({
        get: () => polestarState.value.stacks,
        set: (stacks: number) => { if (stacks !== undefined && stacks !== null) buffs.value = updatePolestarField(buffs.value, { stacks }, () => idGenerator.generateId()) },
    })

    const buffsUnlocked = computed((): BuffEntry[] => {
        return buffs.value.filter(e => !e.lock)
    })

    const buffsInterface = computed((): IBuffWasm[] => {
        let temp = []
        for (let buff of buffsUnlocked.value) {
            temp.push({
                name: buff.name,
                config: buff.config,
                ...(buff.source_id ? {source_id: buff.source_id} : {}),
                ...(buff.source_character ? {source_character: buff.source_character} : {}),
                ...(buff.source_effect ? {source_effect: buff.source_effect} : {}),
            })
        }
        return temp
    })

    function addBuff(name: string, configured?: any) {
        const data = buffData[name]
        if (!data) throw new Error(`此 BUFF 已移除或不存在：${name}`)
        let defaultConfig: any = {}
        for (let c of data.config) {
            defaultConfig[c.name] = c.default
        }

        let config
        if (data.config.length === 0) {
            config = "NoConfig"
        } else {
            config = {
                [name]: defaultConfig
            }
        }

        buffs.value.push({
            name,
            config: configured === undefined ? config : JSON.parse(JSON.stringify(configured)),
            id: idGenerator.generateId(),
            lock: false
        })
    }

    function deleteBuff(id: number) {
        const index = buffs.value.findIndex(e => e.id === id)
        buffs.value.splice(index, 1)
    }

    function toggleBuff(id: number) {
        const index = buffs.value.findIndex(e => e.id === id)
        const entry = buffs.value[index]
        // 旧预设可单独关闭猎者之准。只有用户重新开启时才更新这份配置。
        if (isPrecisionInactive(entry)) {
            entry.config = { [entry.name]: { ...entry.config[entry.name], effect_active: true } }
            entry.lock = false
        } else {
            entry.lock = !entry.lock
        }
    }

    return {
        buffs,

        buffsInterface,
        polestarEnabled,
        polestarStacks,

        addBuff,
        deleteBuff,
        toggleBuff,
    }
}
