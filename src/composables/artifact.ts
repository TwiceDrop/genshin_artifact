import {useArtifactStore} from "@/store/pinia/artifact"
import {editedPresetSnapshot} from "@/utils/preset-workflow.mjs"
import type {ArtifactSetName, IArtifact, IArtifactWasm} from "@/types/artifact"
// @ts-ignore
import {artifactsData, artifactEffectFields} from "@artifact"
import {convertArtifact, convertArtifactName} from "@/utils/converter"
import {toSnakeCase} from "@/utils/common"
import {newDefaultArtifactConfigForWasm} from "@/utils/artifacts"
import {useI18n} from "@/i18n/i18n"

export function use5Artifacts(equippedItems?: () => (IArtifact | null)[] | undefined) {
    const { t, ta } = useI18n()
    const artifactStore = useArtifactStore()

    const artifactIds = ref([-1, -1, -1, -1, -1])
    const artifactSnapshot = ref<Record<number,IArtifact>|null>(null)
    const readArtifact = (id:number) => artifactSnapshot.value ? artifactSnapshot.value[id] : artifactStore.artifacts.value.get(id)
    // artifact set 2/4 config
    // Keep each set's controls independently. Clearing the two-piece selection
    // must not erase the new four-piece set's configuration during a gear swap.
    const artifactConfigValues = ref<any>(newDefaultArtifactConfigForWasm())
    const artifactSingleConfig = computed({
        get: () => artifactConfigValues.value,
        // ItemConfig emits only the edited set; retain the other sets' controls.
        set: value => { artifactConfigValues.value = { ...artifactConfigValues.value, ...value } }
    })

    const actualArtifactItems = computed(() => {
        const equipped = equippedItems?.()
        if (equipped) return equipped
        let temp: (IArtifact | null)[] = []
        for (let id of artifactIds.value) {
            if (id >= 0) {
                const a = readArtifact(id)
                if (a) {
                    temp.push(a)
                } else {
                    temp.push(null)
                }
            } else {
                temp.push(null)
            }
        }
        return temp
    })

    // Keep the inventory and any historical snapshot intact. Only the displayed
    // pieces and the calculator see the substituted sets.
    const previewSets = ref<(ArtifactSetName | null)[]>([])
    function previewArtifactSets(sets: (ArtifactSetName | null)[]) {
        previewSets.value = sets.slice()
    }
    function restoreArtifactSets() {
        previewSets.value = []
    }
    watch(artifactIds, restoreArtifactSets, {flush: 'sync'})
    const artifactItems = computed(() => actualArtifactItems.value.map((piece, index) => {
        const setName = previewSets.value[index]
        return piece && setName && setName !== piece.setName ? {...piece, setName} : piece
    }))
    const simulatingSets = computed(() => artifactItems.value.some((piece, i) => piece !== actualArtifactItems.value[i]))

    const artifactSetCount = computed(() => {
        let temp: Record<ArtifactSetName, number> = {}
        for (let artifact of artifactItems.value) {
            if (!artifact) {
                continue
            }
            const setName = artifact.setName
            if (!Object.prototype.hasOwnProperty.call(temp, setName)) {
                temp[setName] = 0
            }
            temp[setName] += 1
        }
        return temp
    })

    const artifactNeedConfig4 = computed((): ArtifactSetName | null => {
        for (let setName in artifactSetCount.value) {
            const count = artifactSetCount.value[setName]
            if (count >= 4) {
                const data = artifactsData[setName]
                if (data.config4 && data.config4.length > 0) {
                    return setName
                }
            }
        }

        return null
    })

    const artifactNeedConfig2 = computed((): ArtifactSetName | null => {
        for (let setName in artifactSetCount.value) {
            const count = artifactSetCount.value[setName]
            if (count >= 2) {
                const data = artifactsData[setName]
                if (data.config2 && data.config2.length > 0) {
                    return setName
                }
            }
        }

        return null
    })

    const artifactConfigItemName = computed((): string | null => {
        if (artifactNeedConfig4.value || artifactNeedConfig2.value) {
            let setNameWasm;
            if (artifactNeedConfig4.value) {
                setNameWasm = convertArtifactName(artifactNeedConfig4.value)
            } else if (artifactNeedConfig2.value) {
                setNameWasm = convertArtifactName(artifactNeedConfig2.value);
            }
            return `config_${toSnakeCase(setNameWasm)}`
        }
        return null
    })

    const artifactEffect4Text = computed((): string => {
        if (!artifactNeedConfig4.value) {
            return ""
        }
        const data = artifactsData[artifactNeedConfig4.value]
        return ta(data.effect4)
    })

    const artifactEffect2Text = computed((): string => {
        if (!artifactNeedConfig2.value) {
            return ""
        }
        const data = artifactsData[artifactNeedConfig2.value]
        return ta(data.effect2)
    })

    const artifactConfig4Configs = computed(() => {
        if (artifactNeedConfig4.value) {
            const data = artifactsData[artifactNeedConfig4.value]
            return artifactEffectFields(data.config4)
        }
        return []
    })

    const artifactConfig2Configs = computed(() => {
        if (artifactNeedConfig2.value) {
            const data = artifactsData[artifactNeedConfig2.value]
            return data.config2
        }
        return []
    })

    const artifactWasmFormat = computed((): IArtifactWasm[] =>
        artifactItems.value.flatMap(piece => piece ? [convertArtifact(piece)] : []))

    const artifactConfigForCalculator = computed(() => {
        let base = newDefaultArtifactConfigForWasm()

        for (const set of new Set([artifactNeedConfig2.value, artifactNeedConfig4.value])) {
            if (!set) continue
            const name = `config_${toSnakeCase(convertArtifactName(set))}`
            base[name] = { ...base[name], ...artifactSingleConfig.value?.[name] }
        }

        return base
    })

    const artifactCount = computed(() => {
        let count = 0
        for (const id of artifactIds.value) {
            if (id !== -1) {
                count += 1
            }
        }
        return count
    })

    function setArtifact(index: number, id: number) {
        previewSets.value[index] = null
        artifactIds.value[index] = id
        artifactSnapshot.value = editedPresetSnapshot(artifactIds.value, artifactSnapshot.value, artifactStore.artifacts.value)
    }

    function removeArtifact(index: number) {
        setArtifact(index, -1)
    }

    function clearArtifacts() {
        artifactSnapshot.value = null
        artifactIds.value = [-1, -1, -1, -1, -1]
    }

    function toggleArtifact(index: number) {
        const a = artifactItems.value[index]
        if (a) {
            const id = a.id
            artifactStore.toggleArtifact(id)
        }
    }

    return {
        artifactIds,
        artifactSnapshot,
        artifactCount,
        artifactSingleConfig,
        artifactWasmFormat,

        artifactItems,
        actualArtifactItems,
        previewSets,
        simulatingSets,
        previewArtifactSets,
        restoreArtifactSets,
        artifactSetCount,
        artifactNeedConfig4,
        artifactNeedConfig2,
        artifactConfigItemName,
        artifactEffect4Text,
        artifactEffect2Text,
        artifactConfig4Configs,
        artifactConfig2Configs,
        artifactConfigForCalculator,

        setArtifact,
        removeArtifact,
        clearArtifacts,
        toggleArtifact,
    }
}
