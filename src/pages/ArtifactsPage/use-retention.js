import {computed, inject, ref, watch, reactive} from 'vue'
import {useKumiStore} from '@/store/pinia/kumi'
import {usePresetStore} from '@/store/pinia/preset'
import {changeMarks, undoMarks, strategies} from '@/algorithms/artifact-retention.mjs'
import {createReviewClient} from '@/algorithms/artifact-review-client.mjs'
import {makeMatchWorker, useWorkerJob} from './artifact-matching'

export const manualLabels = {protect:'手动保护',watch:'手动观望',pending:'待清理'}
export function useRetention({account, inventoryItems, input, profilesFor, save}) {
    const catalog = inject('artifactMatch')
    const sets = useKumiStore(), presets = usePresetStore()
    const loadouts = computed(() => [
        ...sets.kumi.value.filter(k=>!k.dir).map(k=>({value:'k'+k.id,label:k.title,ids:k.artifactIds})),
        ...presets.allFlat.value.map(p=>({value:'p'+p.name,label:'预设 · '+p.name,ids:p.item.artifactIds})),
    ])
    const key = computed(()=>'appraisal/'+account.value)
    const state = computed(()=>catalog.preferences[key.value] || {manual:{},policy:{
        strategy:'safe',...strategies.safe,exceptions:[],important:[],
    }})
    function persist(data) { catalog.save({[key.value]:data}) }
    function build(policy,settings) {
        const range = {owned:catalog.owned,preset:catalog.presetNames,focus:catalog.preferences.favorites,manual:settings.people}[settings.scope]
        const profiles = profilesFor(settings)
        const missing = catalog.missing.map(r=>r.name).filter(name=>(!range || range.includes(name)) &&
            (settings.mode!=='team' || settings.team.includes(name)) &&
            (!settings.style || profiles.some(p=>p.name===name)) && !profiles.some(p=>p.name===name && p.custom))
        const protectedIds = loadouts.value.filter(k=>policy.important.includes(k.value)).flatMap(k=>k.ids)
        const items = input.value.items.map((item,i)=>({...item,omit:inventoryItems.value[i].omit}))
        return {...input.value,retention:true,profiles,settings,missing,policy:{...policy,protectedIds},manual:state.value.manual,items}
    }
    const request = computed(()=>build(state.value.policy,input.value.settings))
    // The desk and its two modal previews are mutually exclusive.
    const client = createReviewClient(makeMatchWorker)
    const batch = useWorkerJob(client), compare = useWorkerJob(client), simulation = useWorkerJob(client)
    const {progress,result:report,error} = batch
    const byId = computed(()=>new Map(report.value?.records.map(r=>[r.id,r])))
    const picked = ref([]), preview = ref(false), editing = ref(false)
    const draft = ref(null)
    function analyze() {
        picked.value=[]
        preview.value=false
        batch.run(request.value)
    }
    function mark(ids,value) { persist(changeMarks(state.value,ids,value)) }
    function undo() { persist(undoMarks(state.value)) }
    function edit() {
        draft.value = JSON.parse(JSON.stringify({policy:state.value.policy,settings:input.value.settings}))
        editing.value = true
    }
    function check() {
        const {settings,policy} = draft.value
        compare.run(build(policy,{...settings,rules:settings.rules.filter(r=>r.reserve!=null)}))
    }
    function apply() {
        save(draft.value.settings)
        persist({...state.value,policy:draft.value.policy})
        editing.value=false
    }
    function simulate(ids) {
        preview.value=true
        simulation.run({...request.value,preview:ids})
    }
    function confirm(ids) {
        mark(ids,'pending')
        preview.value=false
    }
    function clear(job) {
        job.cancel()
        job.result.value=null
        job.error.value=''
    }
    watch(draft,()=>clear(compare),{deep:true})
    watch(preview,open=>{ if (!open) clear(simulation) })
    watch(request,(value,previous)=>{
        const refresh = value.account===previous.account && (report.value || progress.value)
        picked.value=[]
        preview.value=editing.value=false
        clear(batch)
        clear(simulation)
        clear(compare)
        if (refresh) analyze()
    },{deep:true})
    return reactive({state,request,byId,report,progress,error,analyze,cancel:batch.cancel,
        picked,preview,editing,draft,check,compare,edit,apply,loadouts,simulation,simulate,confirm,mark,undo})
}
