export const ARTIFACT_SLOTS = ['Flower', 'Feather', 'Sand', 'Goblet', 'Head'];
const RESULT_SLOTS = ARTIFACT_SLOTS.map(slot => slot.toLowerCase());

export function compareArtifactBuildIds(first, second) {
    for (const slot of RESULT_SLOTS) {
        const difference = first[slot] - second[slot];
        if (difference) return difference;
    }
    return 0;
}
