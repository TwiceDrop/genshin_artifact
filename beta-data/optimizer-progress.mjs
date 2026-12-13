// Read-only observations from search. Result counts are not work counts.
let active = null
function searchStages(mode, sets, mains) {
 const stage = (mask, name, groups) => ({mask,name,groups:groups*mains})
 if(mode?.Set4)return [stage(5,'set4',5)]
 if(mode?.Set22)return [stage(30,'set22',30)]
 if(mode?.Set2)return [stage(5,'set4',5),stage(30,'set22',30*sets),stage(10,'set2',10)]
 return [stage(5,'set4',5*sets),stage(30,'set22',15*sets*(sets+1)),stage(10,'set2',10*sets),stage(1,'any',1)]
}
function countSearchGroups(stages) {
 return stages.reduce((sum,stage)=>sum+stage.groups,0)
}
function candidateSearchShape(pools) {
 const sets=new Set(pools.flatMap(pool=>pool.map(a=>a.set_name))).size
 const mains=pools.reduce((product,pool)=>product*Math.max(1,new Set(pool.map(a=>a.main_stat[0])).size),1)
 return {sets,mains}
}
function naiveGroupLimit(mode,sets,mains) {
 return mode?.Set2?null:mains*(mode?.Set4?5:mode?.Set22?30:15*sets*sets+1)
}
export function progressImports(memory) {
 return {observe(kind,ptr,mask) {
  if (!active || active.enumerating) return
  const s=active
  if(kind===0){
   if(s.stages===null){
    const v=new DataView(memory().buffer),n=v.getUint32(ptr+152,true),m=v.getUint32(ptr+164,true)*v.getUint32(ptr+176,true)*v.getUint32(ptr+188,true)
    s.stages=searchStages(s.setMode,n,m)
    s.totalGroups=countSearchGroups(s.stages)
   }
   if(s.stage?.mask!==mask){
    s.stage=s.stages.find(stage=>stage.mask===mask)
    s.stageOffset=s.entered
    s.samples=[]
   }
  }else if(kind===1||kind===5)s.entered++
  else if(kind===2)s.evaluated++
  s.publish(false)
 }}
}
export function reportOptimizationEnumeration(candidateSpace, covered, evaluated) {
 if (!active) return
 const s=active, starting=!s.enumerating
 if(starting){
  s.enumerating=true;s.candidateSpace=candidateSpace;s.totalGroups=candidateSpace
  s.stage={name:'enumeration',groups:candidateSpace};s.stages=[s.stage];s.samples=[]
 }
 s.entered=covered;s.evaluated=evaluated
 s.publish(starting)
}
// Count the groups in future pools before the native optimizer applies its filters.
export function trackOptimizationBatches(searches) {
 if(!active||active.enumerating||!searches.length)return
 const s=active, naive=s.algorithm==='Naive'
 const budgets=searches.map(({setMode,pools})=>{
  const {sets,mains}=candidateSearchShape(pools)
  const nativeTotal=naive?naiveGroupLimit(setMode,sets,mains):null
  return {nativeTotal, estimate:nativeTotal??countSearchGroups(searchStages(setMode,sets,mains))}
 })
 const allGroups=budgets.reduce((sum,{estimate})=>sum+estimate,0)
 let pendingGroups=allGroups, visited=0
 return index=>{
  const {nativeTotal,estimate}=budgets[index]
  pendingGroups-=estimate
  visited+=s.entered
  s.batch={estimate,pendingGroups,allGroups,visited,last:index===budgets.length-1}
  s.setMode=searches[index].setMode
  s.totalGroups=nativeTotal
  s.entered=0
  s.stageOffset=0
  s.samples=[]
  s.stage=naive?{name:'enumeration',groups:nativeTotal}:null
  s.stages=naive?[s.stage]:null
  if(index===0||naive)s.publish(index===0)
 }
}

export function beginOptimizationProgress(input,artifacts,notify){
 const started=performance.now(),s={algorithm:input.algorithm,setMode:input.constraint?.set_mode,totalGroups:null,entered:0,evaluated:0,last:-Infinity,stages:null,stage:null,stageOffset:0,samples:[]}
 const slots=['Flower','Feather','Sand','Goblet','Head'],pools=slots.map(slot=>artifacts.filter(a=>a.slot===slot))
 if(input.algorithm==='Naive'){
  const {sets,mains}=candidateSearchShape(pools)
  s.totalGroups=naiveGroupLimit(s.setMode,sets,mains)
  s.stage={name:'enumeration',groups:s.totalGroups};s.stages=[s.stage]
 }
 // This is the candidate Cartesian space, before native set/attribute pruning.
 s.candidateSpace=pools.reduce((count,pool)=>count*Math.max(1,pool.length),1)
 s.publish=(force,done=false)=>{
  const now=performance.now()
  if(!force&&now-s.last<250)return
  s.last=now
  const currentCompleted=s.enumerating?s.entered:Math.max(0,s.entered-1)
  const totalGroups=s.batch?.allGroups??s.totalGroups
  let remainingGroups=done?0:s.totalGroups===null?null:Math.max(0,s.totalGroups-currentCompleted)
  if(s.batch&&!done){
   const {estimate,pendingGroups}=s.batch
   const currentTotal=s.totalGroups??estimate
   // A pool stays active until the optimizer returns, including its last group.
   remainingGroups=pendingGroups+Math.max(1,Math.min(estimate,currentTotal-currentCompleted))
  }
  const completedGroups=done?totalGroups:s.batch?totalGroups-remainingGroups:currentCompleted
  const stageCompleted=s.enumerating?currentCompleted:Math.max(0,s.entered-s.stageOffset-1)
  const stageRemaining=s.stage?.groups==null?null:Math.max(0,s.stage.groups-stageCompleted)
  s.samples.push({at:now,completed:stageCompleted})
  while(s.samples.length>2&&s.samples[1].at<=now-8000)s.samples.shift()
  const sample=s.samples[0],groups=stageCompleted-sample.completed,duration=now-sample.at
  // Do not extrapolate cheap earlier phases into costly later ones. A stalled
  // current group remains unfinished and slows the recent rate, then clears it.
  const etaMs=done?0:stageRemaining!==null&&groups>=3&&duration>=1000?stageRemaining*duration/groups:null
  const finalStage=(!s.batch||s.batch.last)&&s.stage&&s.stage===s.stages?.at(-1)
  notify({visitedGroups:(s.batch?.visited??0)+s.entered,phase:done?'complete':totalGroups===null?'preparing':'searching',
   candidateSpace:s.candidateSpace,evaluated:s.evaluated,totalGroups,completedGroups,remainingGroups,elapsedMs:now-started,
   searchStage:s.stage?.name||null,stageRemainingGroups:done?0:stageRemaining,etaScope:finalStage?'total':'stage',etaMs,
   percent:done?100:totalGroups?Math.min(99.9,completedGroups/totalGroups*100):null})
 }
 active=s;s.publish(true)
 return {complete(){s.publish(true,true)},dispose(){active=null}}
}
// The page clock advances even when a native branch emits no observations.
export function remainingOptimizationTime(progress,ageMs){
 return progress.etaMs==null||ageMs>=progress.etaMs?null:Math.max(0,progress.etaMs-ageMs)
}
