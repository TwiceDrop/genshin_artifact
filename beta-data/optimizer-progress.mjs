// The page clock advances even when a native branch emits no observations.
export function remainingOptimizationTime(progress,ageMs){
 return progress.etaMs==null||ageMs>=progress.etaMs?null:Math.max(0,progress.etaMs-ageMs)
}
