import { computed, shallowRef, watch } from 'vue'
import { deepCopy } from '../../utils/common.js'

// Imported roll states already form a complete DSL objective. A hand-edited
// generator may sum unrelated hits and must not keep the average label.
export function useDslPreviewRequest(generator, mode, identity) {
    const rollCount = computed(() => mode.value === 'generator' && generator.value.simpleAverage
        ? generator.value.entries.length : 0)
    const request = shallowRef(0)
    watch([...identity, rollCount], () => {
        request.value = rollCount.value ? 1 : 0
    }, { immediate: true })
    function editGenerator({ simpleAverage, ...next }) {
        generator.value = next
    }
    return { rollCount, request, editGenerator }
}

// Keep the rendered hit across recalculations, without changing the equipment comparison.
export function useDamageBaseline(display, equipment, identity) {
    const snapshot = shallowRef(null)
    const pinned = computed(() => snapshot.value !== null)
    const baseline = computed(() => snapshot.value ?? equipment.value)
    watch(identity, () => { snapshot.value = null })
    function toggle() {
        snapshot.value = pinned.value ? null : deepCopy(display.value)
    }
    return { baseline, pinned, toggle }
}

// Keep only the rendered panel alive. Calculations still read the live result.
export function usePreviewDisplay(result, identity, team = null) {
    const displayed = shallowRef(null)
    watch(identity, () => { displayed.value = null })
    watch(result, state => {
        // While the team is loading the dependent preview resolves to null.
        if (!state.pending && !team?.value.pending) displayed.value = state.value
    }, { immediate: true })
    return displayed
}

// A fresh preview allocates a new panel even when all scoring inputs are identical.
export function useStableScoreContext(readContext) {
    const input = computed(readContext)
    const context = shallowRef(input.value)
    watch(() => JSON.stringify(input.value), () => { context.value = input.value })
    return context
}
