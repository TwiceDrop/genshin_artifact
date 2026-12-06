const labels={initialize:'正在初始化计算',compile:'正在构建整队计算图',baseline:'正在计算当前配装明细',detail:'正在计算配装明细',search:'正在联合搜索',bounds:'正在建立属性上界',finalize:'正在计算最佳配装明细',complete:'计算完成'};
export const teamDpsSearchActive=progress=>['search','bounds'].includes(progress?.phase);
export const teamDpsCanStop=progress=>teamDpsSearchActive(progress)&&progress.best_dps!=null;
export function teamDpsProgressIndeterminate(progress){
 if(progress?.search_duration_ms===undefined)return !['search','complete'].includes(progress?.phase);
 if(['finalize','complete'].includes(progress.phase))return false;
 return !teamDpsSearchActive(progress)||progress.search_duration_ms===null;
}
export function teamDpsSearchRemaining(progress,now){
 return Math.max(0,Math.min(progress.search_duration_ms,progress.search_deadline_ms-now));
}
export function teamDpsDisplayProgress(progress,now,stopping){
 if(stopping||teamDpsSearchActive(progress)&&progress.search_deadline_ms!=null&&progress.search_deadline_ms<=now){
  return {...progress,phase:'finalize'};
 }
 return progress;
}
export function teamDpsProgressValue(progress,now){
 if(teamDpsProgressIndeterminate(progress))return null;
 if(['finalize','complete'].includes(progress.phase))return 100;
 if(progress.search_duration_ms!==undefined)return 100*(1-teamDpsSearchRemaining(progress,now)/progress.search_duration_ms);
 return progress.total_teams?100*progress.evaluated_teams/progress.total_teams:0;
}
export function teamDpsProgressText(progress){
 const title=labels[progress?.phase]||labels.initialize;
 const scoring=['baseline','detail','search','finalize'].includes(progress?.phase);
 const executor=progress?.scoring_workers&&progress.compute_backend?
  progress.compute_backend==='gpu'?(scoring?' · GPU 批量评分':' · CPU＋GPU'):
  (scoring?` · CPU 多线程评分 ×${progress.scoring_workers}`:' · CPU 多线程'):'';
 const backend=progress?.backendStage==='gpu-compile'?' · 正在准备GPU计算':'';
 const segment=progress?.segments?` · 计算段 ${progress.segment}/${progress.segments}`:'';
 return title+executor+backend+segment;
}
