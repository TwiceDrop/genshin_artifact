import { computed, shallowRef, watch } from 'vue'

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
