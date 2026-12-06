import {teamEditorEnvironment} from './helpers/team-editor-environment.mjs';
import test from 'node:test';
import assert from 'node:assert/strict';
import fs from 'node:fs';
import vm from 'node:vm';
import ts from 'typescript';
import {ref,computed,watch,nextTick,effectScope,reactive} from 'vue';
import {chars} from '../beta-tools/interface-audit-7108.mjs';
import {importedAxis} from './helpers/team-dps-configuration.mjs';
import * as libraryApi from '../beta-data/team-dps-library.mjs';
test('manager imports, edits, exports, deletes, persists and isolates account changes',async()=>{
 let script=fs.readFileSync(new URL('../src/pages/TeamOptimizationPage/TeamOptimizationWrapper.vue',import.meta.url),'utf8').match(/<script setup lang="ts">([\s\S]*?)<\/script>/)[1].replace(/^import .*$/mg,'');
 script+='\nglobalThis.ui={library,selected,managing,draft,loading,openManager,importFile,saveDraft,exportDraft,removeDraft,timelineText,coverageText,tasks,saveTask,flushTasks:()=>taskWrites};';
 const account={currentAccountId:ref(1),reloadGeneration:ref(0),applyingCloud:ref(false)},data=new Map([['mona_account_presets_1',{existing:'untouched'}]]),saved=JSON.stringify(data.get('mona_account_presets_1')),downloads=[],unmount=[],scope=effectScope();
 const writes=[];
 let failNextSnapshot=false;
 let taskReadGate;
 const backend={getItem:async key=>{
   if(key===libraryApi.teamDpsTasksKey(1)&&taskReadGate)await taskReadGate;
   return structuredClone(data.get(key)??null);
  },
  setItem:async(key,value)=>{writes.push([key]);data.set(key,structuredClone(value))},
  batch:async entries=>{
   if(failNextSnapshot){failNextSnapshot=false;throw new Error('合成快照写入失败')}
   writes.push(entries.map(([key])=>key));for(const [key,value] of entries)data.set(key,structuredClone(value))
  }};

 const route=reactive({path:'/team-optimization',fullPath:'/team-optimization',query:{}});
 const shareLoginReturn={draft:null},returned=[];
 const env={...teamEditorEnvironment,...libraryApi,ref,computed,watch,onBeforeUnmount:fn=>unmount.push(fn),useAccountStore:()=>account,backend,downloadString:async(text,type,name)=>downloads.push({text,type,name}),characterData:chars,locale:[],console,
  useRoute:()=>route,shareLoginReturn,useAxisSharing:()=>({...teamEditorEnvironment.useAxisSharing(),show:({returning})=>returned.push(returning)})};
 vm.createContext(env);scope.run(()=>vm.runInContext(ts.transpileModule(script,{compilerOptions:{target:ts.ScriptTarget.ESNext,module:ts.ModuleKind.None}}).outputText,env));
 const ui=env.ui;await nextTick();await new Promise(resolve=>setImmediate(resolve));assert.equal(ui.library.value.entries.length,0);
 const text=JSON.stringify(importedAxis()),event={target:{files:[{text:async()=>text}],value:'selected'}};
 await ui.importFile(event);assert.equal(event.target.value,'');assert.equal(ui.selected.value.axis.id,importedAxis().id);assert.equal(data.get(libraryApi.teamDpsLibraryKey(1)).entries.length,1);
 ui.openManager();ui.draft.value.title='编辑后的合成轴';ui.draft.value.durationMs=21000;await ui.saveDraft(true);assert.equal(ui.managing.value,false);assert.equal(ui.selected.value.axis.durationMs,21000);
 await ui.exportDraft();assert.equal(JSON.parse(downloads[0].text).title,'编辑后的合成轴');
 const savedAxis=JSON.parse(JSON.stringify(ui.selected.value.axis));
 shareLoginReturn.draft={accountId:1,key:ui.selected.value.key,axis:{...savedAxis,title:'待分享的合成草稿'},
  timeline:JSON.stringify(savedAxis.timeline),coverage:JSON.stringify(savedAxis.coverage),savedDraft:JSON.stringify(savedAxis)};
 Object.assign(route,{path:'/intro',fullPath:'/intro'});await nextTick();
 assert.ok(shareLoginReturn.draft);assert.deepEqual(returned,[]);
 Object.assign(route,{path:'/team-optimization',fullPath:'/team-optimization'});await nextTick();
 assert.equal(ui.draft.value.title,'待分享的合成草稿');assert.equal(shareLoginReturn.draft,null);assert.deepEqual(returned,[true]);
 ui.saveTask({key:1,accountId:1,uid:'synthetic-a',state:{budget:123}});ui.saveTask({key:1,accountId:1,uid:'synthetic-b',state:{budget:456}});ui.saveTask({key:1,accountId:1,uid:'synthetic-a',state:{budget:789}});await ui.flushTasks();
 assert.equal(data.get('mona_account_team_dps_tasks_1')[1]['synthetic-a'].budget,789);assert.equal(data.get('mona_account_team_dps_tasks_1')[1]['synthetic-b'].budget,456);
 writes.length=0;
 const result={fields:{budget:789,editingRole:0},output:{syntheticSnapshot:true}};
 ui.saveTask({key:1,accountId:1,uid:'fields-case',state:result});await ui.flushTasks();
 const storedTasks=data.get('mona_account_team_dps_tasks_1');
 writes.length=0;
 ui.saveTask({key:1,accountId:1,uid:'fields-case',state:{fields:{budget:789,editingRole:2}},fieldsOnly:true});await ui.flushTasks();
 assert.deepEqual(JSON.parse(JSON.stringify(writes)),[['mona_account_team_dps_task_fields_1']]);
 assert.strictEqual(data.get('mona_account_team_dps_tasks_1'),storedTasks);

 failNextSnapshot=true;
 const nextResult={fields:{budget:789,editingRole:2},output:{syntheticSnapshot:true,updated:true}};
 ui.saveTask({key:1,accountId:1,uid:'fields-case',state:nextResult});
 // The form edit may be queued before the result write has failed.
 ui.saveTask({key:1,accountId:1,uid:'fields-case',state:{fields:{budget:789,editingRole:3}},fieldsOnly:true});
 await ui.flushTasks();
 const retried=await libraryApi.loadTeamDpsTasks(backend,1);
 assert.equal(retried[1]['fields-case'].fields.editingRole,3);
 assert.equal(retried[1]['fields-case'].output.updated,true);
 assert.equal(data.get(libraryApi.teamDpsTaskFieldsKey(1)),null);

 account.currentAccountId.value=2;await nextTick();await new Promise(resolve=>setImmediate(resolve));assert.equal(ui.library.value.entries.length,0);
 let finishRead;const slow={target:{files:[{text:()=>new Promise(resolve=>finishRead=resolve)}],value:'selected'}};const pending=ui.importFile(slow);
 account.currentAccountId.value=1;await nextTick();await new Promise(resolve=>setImmediate(resolve));finishRead(text);await pending;assert.equal(ui.library.value.entries.length,1);assert.equal(ui.selected.value.axis.title,'编辑后的合成轴');
 assert.equal(ui.tasks.value[1]['synthetic-a'].budget,789);
 assert.equal(ui.tasks.value[1]['fields-case'].fields.editingRole,3);
 assert.equal(ui.tasks.value[1]['fields-case'].output.syntheticSnapshot,true);

 ui.saveTask({key:2,accountId:1,uid:'other-axis',state:{fields:{budget:35},output:{syntheticSnapshot:true}}});
 await ui.flushTasks();
 const beforeReload=structuredClone(data.get(libraryApi.teamDpsTasksKey(1)));
 let finishTaskRead;
 taskReadGate=new Promise(resolve=>{finishTaskRead=resolve});
 const stopLeaving=watch(ui.selected,(entry,previous)=>{
  if(!entry&&previous)ui.saveTask({key:previous.key,accountId:1,uid:'unsaved-uid',state:{fields:{budget:111}}});
 });
 try{
  account.reloadGeneration.value++;
  await nextTick();
  assert.equal(ui.loading.value,true);
  assert.equal(ui.selected.value,undefined);
  await ui.flushTasks();
  assert.deepEqual(data.get(libraryApi.teamDpsTasksKey(1)),beforeReload);
 }finally{stopLeaving();finishTaskRead();taskReadGate=undefined;}
 await new Promise(resolve=>setImmediate(resolve));
 assert.equal(ui.tasks.value[1]['synthetic-b'].budget,456);
 assert.equal(ui.tasks.value[2]['other-axis'].fields.budget,35);

 ui.openManager();await ui.removeDraft();assert.equal(ui.library.value.entries.length,0);assert.equal(data.get(libraryApi.teamDpsLibraryKey(1)).entries.length,0);
 await ui.flushTasks();assert.deepEqual(Object.keys(data.get('mona_account_team_dps_tasks_1')),['2']);
 assert.equal(JSON.stringify(data.get('mona_account_presets_1')),saved);assert.equal(data.has(libraryApi.teamDpsLibraryKey(2)),false);
 for(const f of unmount)f();scope.stop();
});
