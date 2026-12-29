import {parseTeamDpsConfiguration,validateTeamDpsConfiguration} from './team-dps-config.mjs';
export const teamDpsLibraryKey=accountId=>'mona_account_team_dps_configurations_'+accountId;
// Module lifetime keeps pending writes ordered across account changes/remounts.
const libraryWrites=new Map();
export function saveTeamDpsLibrary(backend,accountId,library){
 const key=teamDpsLibraryKey(accountId),snapshot=JSON.parse(JSON.stringify(library));
 const write=(libraryWrites.get(accountId)||Promise.resolve()).then(()=>backend.setItem(key,snapshot));
 // This is a settlement barrier only; callers receive the original rejection
 // and report it. A failed write must not prevent the next explicit retry.
 const settled=write.then(()=>undefined,()=>undefined);libraryWrites.set(accountId,settled);
 settled.then(()=>{if(libraryWrites.get(accountId)===settled)libraryWrites.delete(accountId);});
 return write;
}
export async function loadTeamDpsLibrary(backend,accountId){
 await libraryWrites.get(accountId);
 return backend.getItem(teamDpsLibraryKey(accountId));
}
export const emptyTeamDpsLibrary=()=>({entries:[],nextId:1,selectedId:null});
export function importTeamDpsConfiguration(library,text){
 const axis=parseTeamDpsConfiguration(text),entry={key:library.nextId++,axis};
 if(globalThis.crypto?.randomUUID)entry.shareSourceId=crypto.randomUUID();
 library.entries.push(entry);library.selectedId=entry.key;return entry;
}
function configurationIndex(library,key){
 const index=library.entries.findIndex(e=>e.key===key);
 if(index===-1)throw Error(`找不到本地计算配置（编号 ${key}）`);
 return index;
}
export function updateTeamDpsConfiguration(library,key,axis){
 const entry=library.entries[configurationIndex(library,key)];
 validateTeamDpsConfiguration(axis);
 entry.axis=JSON.parse(JSON.stringify(axis));
}
export function deleteTeamDpsConfiguration(library,key){
 library.entries.splice(configurationIndex(library,key),1);
 if(library.selectedId===key)library.selectedId=null;
}
export const exportTeamDpsConfiguration=axis=>JSON.stringify(validateTeamDpsConfiguration(axis),null,2)+'\n';

export const teamDpsTasksKey=accountId=>'mona_account_team_dps_tasks_'+accountId;
export const teamDpsTaskFieldsKey=accountId=>'mona_account_team_dps_task_fields_'+accountId;

export function mergeTeamDpsTaskFields(tasks,fields){
 if(!fields)return tasks;
 const merged={...tasks};
 for(const [key,users] of Object.entries(fields)){
  const group={...merged[key]};
  for(const [uid,value] of Object.entries(users))group[uid]={...group[uid],fields:value};
  merged[key]=group;
 }
 return merged;
}

export async function loadTeamDpsTasks(backend,accountId){
 await libraryWrites.get(accountId);
 const [tasks,fields]=await Promise.all([backend.getItem(teamDpsTasksKey(accountId)),backend.getItem(teamDpsTaskFieldsKey(accountId))]);
 return mergeTeamDpsTaskFields(tasks,fields);
}

export function createTeamDpsTaskWriter(backend,accountId){
 const fieldKey=teamDpsTaskFieldsKey(accountId);
 let needsSnapshot=false;
 return function saveTasks(tasks,fieldsOnly=false){
  const write=(libraryWrites.get(accountId)||Promise.resolve()).then(async()=>{
   if(fieldsOnly&&!needsSnapshot){
    const fields=Object.fromEntries(Object.entries(tasks).map(([key,users])=>[key,
     Object.fromEntries(Object.entries(users).filter(([,task])=>task.fields!==undefined).map(([uid,task])=>[uid,task.fields]))]));
    await backend.setItem(fieldKey,fields);
    return;
   }
   // Subsequent edits must retry a failed snapshot, including edits already queued.
   needsSnapshot=true;
   await backend.batch([[teamDpsTasksKey(accountId),tasks],[fieldKey,null]]);
   needsSnapshot=false;
  });
  const settled=write.then(()=>undefined,()=>undefined);libraryWrites.set(accountId,settled);
  settled.then(()=>{if(libraryWrites.get(accountId)===settled)libraryWrites.delete(accountId);});
  return write;
 };
}
export async function flushTeamDpsWrites(accountId){
 let pending;do{pending=libraryWrites.get(accountId);await pending;}while(pending!==libraryWrites.get(accountId)&&libraryWrites.has(accountId));
}
