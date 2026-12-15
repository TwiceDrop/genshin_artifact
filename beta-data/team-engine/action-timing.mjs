// Editor precision: convert the measured 60fps clock to tenths of a second.
export const castDurationMs=frames=>Math.round(frames/6)*100;
export function usesPrimaryTime(axis,row,profiles){
 if(!row.when)return true;
 const role=axis.members.findIndex(m=>m.slot===(row.when.slot??row.actor));
 return (profiles?.[role].character.constellation??0)>=row.when.constellationAtLeast;
}
export function actionAxisTimeline(c,profiles){
 return c.timeline.flatMap((a,order)=>{
  if(!a.when)return [{...a,order}];
  const timeMs=usesPrimaryTime(c,a,profiles)?a.timeMs:a.when.otherwiseTimeMs;
  return timeMs===undefined?[]:[{...a,timeMs,order}];
 }).sort((a,b)=>a.timeMs-b.timeMs||a.order-b.order);
}
