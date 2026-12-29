import {RandomIDProvider} from "@/utils/idProvider"
import { KumiItem } from "@/types/kumi"
import {useArtifactStore} from "@/store/pinia/artifact"
import {positionToIndex} from "@/utils/artifacts"

import { type Ref } from "vue"


const artifactStore = useArtifactStore()

export function loadKumiOrDefault(payload: any): KumiItem[] {
    let kumi = {
        0: {
            id: 0,
            title: "默认收藏夹",
            dir: true,
            children: []
        },
        1: {
            id: 1,
            title: "游戏中导入",
            dir: true,
            children: []
        }
    }
    if (payload) {
        try {
            if (typeof payload === "object") {
                if (payload.kumi) {
                    kumi = payload.kumi
                } else {
                    kumi = payload
                }
            } else {
                return payload
            }
        } catch (e) {
            console.error(e)
        }
    }

    let result: KumiItem[] = [...Object.values(kumi)]
    result.sort((a, b) => a.id - b.id)

    return result
}

export function createKumiStore() {
    const kumi = ref(loadKumiOrDefault(null))
    const kumiById: Ref<Map<number, KumiItem>> = ref(new Map())

    const idGenerator = new RandomIDProvider()

    function init(payload: any) {
        const initDir = (id: number) => {
            const names = ["默认收藏夹", "游戏中导入"]
            let item: KumiItem = {
                id,
                title: names[id],
                dir: true,
                children: [],
            }

            kumi.value.push(item)
            kumiById.value.set(item.id, item)
        }
        const initDirIds = [0, 1]
        kumi.value = loadKumiOrDefault(payload)
        kumiById.value.clear()
        for (let item of kumi.value) {
            kumiById.value.set(item.id, item)
        }
        for (let id of initDirIds) {
            if(kumiById.value.get(id)?.dir) continue
            initDir(id)
        }
    }

    const dirs = computed((): KumiItem[] => {
        const result = []
        for (let item of kumi.value) {
            if (item.dir) {
                result.push(item)
            }
        }
        return result
    })

    function createDir(name: string) {
        let item: KumiItem = {
            id: idGenerator.generateId(),
            title: name,
            dir: true,
            children: [],
        }

        kumi.value.push(item)
        kumiById.value.set(item.id, item)
    }

    function deleteDir(id: number) {
        const item = kumiById.value.get(id)

        if (item && item.dir) {
            let children = item.children ?? []
            let deleteSet = new Set(children)
            deleteSet.add(id)

            // delete children and self
            let i = 0
            while (i < kumi.value.length) {
                const temp: KumiItem = kumi.value[i]
                if (deleteSet.has(temp.id)) {
                    kumi.value.splice(i, 1)
                    kumiById.value.delete(temp.id)
                } else {
                    i += 1
                }
            }
        }
    }

    function clearDir(id: number) {
        const item = kumiById.value.get(id)

        if (item && item.dir) {
            let children = item.children
            if(!children?.length) return
            item.children = []
            let deleteSet = new Set(children)
            
            let i = 0
            while (i < kumi.value.length) {
                const temp: KumiItem = kumi.value[i]
                if (deleteSet.has(temp.id)) {
                    kumi.value.splice(i, 1)
                    kumiById.value.delete(temp.id)
                } else {
                    i += 1
                }
            }
        }
    }

    function backupImportDir() {
        const item = kumiById.value.get(1)
        const newItem: KumiItem = {
            id: 1,
            title: "游戏中导入",
            dir: true,
            children: []
        }
        if(!item?.dir || !item?.children?.length) return
        item.id = idGenerator.generateId()
        item.title = `游戏中导入-${Date.now()}`
        kumiById.value.set(item.id, item)
        kumiById.value.set(1, newItem)
        kumi.value.push(newItem)
    }

    function rename(id: number, name: string) {
        const item = kumiById.value.get(id)
        if (item) {
            item.title = name
        }
    }


    const kumisByDirId = computed((): Record<number, KumiItem[]> => {
        let result: Record<number, KumiItem[]> = {}

        for (let item of kumi.value) {
            if (item.dir) {
                result[item.id] = result[item.id] ?? []

                if (item.children) {
                    for (let childId of item.children) {
                        result[item.id].push(kumiById.value.get(childId) as KumiItem)
                    }
                }
            }
        }

        return result
    })

    function addKumi(dirId: number, name: string, artifactIds: (number | null)[]): number | null {
        let dir = kumiById.value.get(dirId)
        if (dir) {
            let item: KumiItem = {
                id: idGenerator.generateId(),
                title: name,
                dir: false,
                artifactIds: artifactIds as any,
            }

            kumi.value.push(item)
            kumiById.value.set(item.id, item)

            if (dir.children) {
                dir.children.push(item.id)
            }

            return item.id
        } else {
            return null
        }
    }

    // Titles are editable and may also belong to a manually created favorite.
    function syncImportSets(source: string, equipped: Map<string, { title: string, ids: (number | null)[] }>,
        { partial, backup, unseen }: { partial: boolean, backup: boolean, unseen?: ReadonlySet<number> }) {
        const existing = new Map(kumisByDirId.value[1].map(item => [item.importKey, item] as const))
        // A full warehouse scan may omit a wearer entirely. Release only missing
        // pieces in this source's automatic sets before checking saved references.
        if (unseen?.size) {
            const prefix = source + ':'
            for (const [key, item] of existing) {
                if (!key?.startsWith(prefix)) continue
                const wearer = key.slice(prefix.length)
                if (equipped.has(wearer) || !item.artifactIds?.some(id => id !== null && unseen.has(id))) continue
                const ids = item.artifactIds.map(id => id !== null && unseen.has(id) ? null : id)
                equipped.set(wearer, { title: item.title, ids })
            }
            if (!equipped.size) return
        }
        if (backup) backupImportDir()
        for (const [wearer, { title, ids: incoming }] of equipped) {
            const key = source + ':' + wearer
            const item = existing.get(key)
            const ids = partial && item ? item.artifactIds!.map((old, i) => incoming[i] ?? old) : incoming
            if (item && !backup) item.artifactIds = ids as KumiItem['artifactIds']
            else if (ids.some(id => id !== null)) {
                const id = addKumi(1, title, ids)!
                kumiById.value.get(id)!.importKey = key
            }
        }
    }

    function createKumi(dirId: number, name: string, sourceCharacter?: KumiItem["sourceCharacter"]): number | null {
        let dir = kumiById.value.get(dirId)
        if (dir) {
            let item: KumiItem = {
                id: idGenerator.generateId(),
                title: name,
                dir: false,
                artifactIds: [null, null, null, null, null],
                sourceCharacter,
            }

            kumi.value.push(item)
            kumiById.value.set(item.id, item)

            if (dir.children) {
                dir.children.push(item.id)
            }

            return item.id
        } else {
            return null
        }
    }

    function deleteKumi(id: number) {
        // delete kumi
        kumiById.value.delete(id)
        const index = kumi.value.findIndex(x => x.id === id)
        if (index > 0) {
            kumi.value.splice(index, 1)
        }

        // remove from parent's children
        for (const item of kumi.value) {
            if (item.dir && item.children) {
                const index = item.children.indexOf(id)
                if (index !== -1) {
                    item.children.splice(index, 1)
                    break
                }
            }
        }
    }

    function addArtifact(kumiId: number, artifactId: number) {
        let item = kumiById.value.get(kumiId)
        if (item) {
            item.artifactIds = item.artifactIds ?? [null, null, null, null, null]
            let artifact = artifactStore.artifacts.value.get(artifactId)
            if (artifact) {
                const position = artifact.position
                const index = positionToIndex(position)
                item.artifactIds[index] = artifactId
            }
        }
    }

    function deleteArtifact(kumiId: number, artifactId: number) {
        let item = kumiById.value.get(kumiId)
        if (item) {
            item.artifactIds = item.artifactIds ?? [null, null, null, null, null]

            let artifact = artifactStore.artifacts.value.get(artifactId)
            if (artifact) {
                const position = artifact.position
                const index = positionToIndex(position)
                item.artifactIds[index] = null
            }
        }
    }

    function itemById(id: number): KumiItem | undefined {
        return kumiById.value.get(id)
    }

    return {
        kumi,
        kumiById,
        dirs,
        kumisByDirId,

        itemById,

        init,

        createDir,
        deleteDir,
        clearDir,
        rename,
        backupImportDir,
        syncImportSets,

        createKumi,
        deleteKumi,
        addKumi,

        addArtifact,
        deleteArtifact,
    }
}

const s = createKumiStore()

export function watchContent() {
    return s.kumi.value
}

// watch(() => s.kumi.value, newValue => {
//     localStorage.setItem("kumi2", JSON.stringify(newValue))
// }, {
//     deep: true
// })

export function useKumiStore(): ReturnType<typeof createKumiStore> {
    return s
}
