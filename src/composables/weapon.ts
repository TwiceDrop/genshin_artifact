import type {WeaponName, WeaponType} from "@/types/weapon"
// @ts-ignore
import {weaponByType, weaponData} from "@weapon"
import {type Ref} from "vue"
import {useI18n} from "@/i18n/i18n";
import {isSignatureWeapon, normalizeSignatureWeapon} from '../../beta-data/weapon-effects.mjs'
import {isLimitedWeapon, normalizeLimitedWeapon} from '../../beta-data/limited-weapons.mjs'

export function useCharacterWeapon(characterName: Ref<string>, weaponType: Ref<WeaponType>) {
    const weapon = useWeapon(weaponType)
    watch(characterName, name => {
        if (name === 'Vodyanitsa') weapon.weaponName.value = 'HymnOfTheMaelstrom'
        else if (name === 'Anastasya') weapon.weaponName.value = 'Silverdawn'
        else if (name === 'Danica') weapon.weaponName.value = 'TorrentsOfSpring'
        else if (name === 'Vesna') weapon.weaponName.value = 'BeyondTheChrysalis'
    }, {flush: 'sync'})
    return weapon
}

export function useWeapon(weaponType: null | Ref<WeaponType>) {
    const weaponName = ref<WeaponName>("PolarStar")
    const weaponLevel = ref("90")
    const weaponRefine = ref(1)
    const weaponConfig = ref<any>({
        "PolarStar": {
            stack: 1
        }
    })

    const weaponLevelNumber = computed(() => {
        return parseInt(weaponLevel.value)
    })

    const weaponAscend = computed(() => {
        return weaponLevel.value.includes("+")
    })

    const weaponMaxRefine = computed(() => weaponData[weaponName.value]?.maxRefine ?? 5)
    watch([weaponRefine, weaponMaxRefine], ([refine, max]) => {
        if (refine > max) weaponRefine.value = max
    }, {flush: "sync"})

    const weaponSplash = computed(() => {
        const data = weaponData[weaponName.value]
        return data.gacha ?? data.url ?? data.tn
    })

    const weaponNeedConfig = computed(() => {
        return !!weaponData[weaponName.value].configs
    })

    const weaponConfigConfig = computed(() => {
        return weaponData[weaponName.value].configs
    })

    const weaponInterface = computed(() => {
        return {
            name: weaponName.value,
            level: weaponLevelNumber.value,
            ascend: weaponAscend.value,
            refine: weaponRefine.value,
            params: weaponConfig.value
        }
    })

    // Upgrade saved beta2 boolean switches without losing their enabled state.
    watch(weaponConfig, value => {
        if (!isSignatureWeapon({name: weaponName.value}) && !isLimitedWeapon({name: weaponName.value})) return
        const weapon = {name: weaponName.value, level: weaponLevelNumber.value, ascend: weaponAscend.value, refine: weaponRefine.value, params: value}
        try {
            const normalized = normalizeLimitedWeapon(normalizeSignatureWeapon(weapon)).params
            if (JSON.stringify(normalized) !== JSON.stringify(value)) weaponConfig.value = normalized
        } catch { /* Invalid values are reported by the calculation entry point. */ }
    }, {flush: 'sync', deep: true})

    // function changeWeapon(name: WeaponName) {
    //
    // }

    if (weaponType) {
        watch(() => weaponType.value, newWeaponType => {
            const defaultWeaponData = weaponByType[newWeaponType][0]
            weaponName.value = defaultWeaponData.name
        }, {
            flush: "sync"
        })
    }

    watch(() => weaponName.value, name => {
        weaponName.value = name

        // change config
        const hasConfig = !!weaponData[name]?.configs
        if (hasConfig) {
            const configs = weaponData[name].configs

            let defaultConfig: any = {}
            for (let config of configs) {
                defaultConfig[config.name] = config.default
            }

            weaponConfig.value = {
                [name]: defaultConfig
            }
        } else {
            weaponConfig.value = "NoConfig"
        }
    }, {
        flush: "sync", immediate: true
    })

    const { ta } = useI18n()

    const weaponLocale = computed(() => {
        return ta(weaponData[weaponName.value].nameLocale)
    })

    return {
        weaponName,
        weaponLevel,
        weaponRefine,
        weaponMaxRefine,
        weaponConfig,
        weaponLevelNumber,
        weaponAscend,
        weaponSplash,
        weaponNeedConfig,
        weaponConfigConfig,
        weaponInterface,
        weaponLocale

        // changeWeapon
    }
}
