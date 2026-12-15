export function optimizationTrace(onDebug) {
    return event => { try { onDebug?.(event) } catch { /* Diagnostics must not interrupt calculation. */ } }
}

export const optimizationAbortError = () => new DOMException('计算已取消', 'AbortError')
export const invalidOptimizationResult = '计算线程返回了无法识别的结果，请刷新页面后重试。'
export const optimizationErrorMessage = (phase, message) =>
    (phase === 'initialization' ? '计算内核加载失败：' : '配装计算失败：') + message
