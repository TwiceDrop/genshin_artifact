export async function useMona() {
    // Module loading is already memoized by the browser. The old replay
    // entry must not initialize merely because a native page imports a helper.
    return import("../../mona_wasm/pkg")
}
