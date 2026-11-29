import { artifactTags } from '@/constants/artifact'
import type { ArtifactSubStatName } from '@/types/artifact'
import { convertArtifactStatName } from '@/utils/converter'
import { convertDisplayTagValue } from '@/utils/utils'

export interface SubstatDraft {
    name: ArtifactSubStatName
    value: string
    enteredValue?: string
    histories?: number[][]
    baseTier?: number
}

export function readSubstatDraft(row: SubstatDraft) {
    const scale = artifactTags[row.name].percentage ? 100 : 1
    return { key: convertArtifactStatName(row.name), value: Number(row.enteredValue ?? row.value) / scale, histories: row.histories }
}

export function substatDraft(name: ArtifactSubStatName, value: number, histories: number[][], baseTier?: number): SubstatDraft {
    return { name, value: String(convertDisplayTagValue(name, value)), histories, baseTier }
}

export function knownBaseTier(histories: number[][]) {
    const first = histories[0]
    if (first?.length === 1 && histories.every(history => history.length === 1 && history[0] === first[0])) return first[0]
}
