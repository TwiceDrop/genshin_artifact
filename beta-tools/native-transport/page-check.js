// Loaded before the compiled Vue bundles in the disposable WebView2 profile
// and the read-only emulator. The two calculation transports are real.
;(function () {
    const preset = 'kuutar-lab-test'
    const resume = JSON.parse(sessionStorage.getItem('kuutarPageProbe'))
    const ready = resume?.ready ?? Math.round(performance.timeOrigin + performance.now())
    const calls = new Set(resume?.calls), wasm = resume?.wasm ?? [], checkpoints = resume?.checkpoints ?? []
    let axisExport
    const fail = reason => {
        if (window.nativeProbe) return
        window.nativeProbe = {
            ok: false, message: reason?.message ?? String(reason), checkpoints,
            calls: [...calls], wasm, fragment: location.hash,
            view: (document.body?.innerText ?? '').slice(-410),
        }
    }
    window.addEventListener('error', e => fail(e.error || e.message))
    window.addEventListener('unhandledrejection', e => fail(e.reason))
    function check(test, message) { if (!test) throw new Error(message) }
    check(['http://127.0.0.1:47504','https://localhost'].includes(location.origin), 'wrong test origin')
    if (resume) check(location.hash === '#/calculate?preset=' + preset, 'wrong cold-start route')
    else check(localStorage.length === 0, 'page probe requires empty storage')
    localStorage.setItem('mona.automaticReleaseUpdates', 'false')
    localStorage.setItem('mona.automaticContentPatches', 'false')
    Object.defineProperty(window, 'WebAssembly', {value: undefined})
    const fetchHost = window.fetch.bind(window)
    window.fetch = (input, options) => {
        const url = new URL(input?.url ?? input, location.href)
        if (url.pathname.endsWith('.wasm')) {
            wasm.push(url.pathname)
            throw new Error('Unexpected WASM lookup')
        }
        if (url.hostname === 'ipc.localhost' || url.protocol === 'ipc:') {
            if (url.pathname.endsWith('/kuutar_calculate')) {
                const data = options.body
                const payload = JSON.parse(typeof data === 'string' ? data : new TextDecoder().decode(data))
                calls.add(payload.request.operation)
            }
            return fetchHost(input, options)
        }
        check(url.origin === location.origin, 'unexpected external request')
        if (url.pathname.startsWith('/api/')) {
            const response = url.pathname === '/api/calculation/session' ? {id: 'synthetic-session'} :
                {loggedIn:false, enabled:false, accounts:[], user:null}
            return Promise.resolve(Response.json(response))
        }
        return fetchHost(input, options)
    }
    if (location.protocol === 'https:') {
        const cap = window.Capacitor
        const nativePromise = cap.nativePromise.bind(cap)
        cap.nativePromise = (plugin, method, args) => {
            check(plugin !== 'CapacitorHttp', 'unexpected native network request')
            if (plugin === 'MonaLocal') {
                // Stop at the save boundary. Never open the host file picker.
                if (method === 'saveFile') {
                    axisExport = args
                    return Promise.resolve({})
                }
                if (method === 'readCloudVault') return Promise.resolve({text:'{}'})
                if (method === 'readVault') return Promise.resolve({text:'{"accounts":[]}'})
                if (method === 'calculationSession') return Promise.resolve({id:'synthetic-session'})
            }
            if (plugin === 'KuutarCore' && method === 'calculate') calls.add(args.request.operation)
            return nativePromise(plugin, method, args)
        }
    }
    const inventory = {
        format:'GOOD',version:3,source:'Synthetic',
        artifacts:['flower','plume','sands','goblet','circlet','sands'].map((slotKey,i) => ({
            slotKey,level:20,rarity:5,location:'',setKey:'GladiatorsFinale',lock:false,
            mainStatKey:['hp','atk','atk_','pyro_dmg_','critDMG_','hp_'][i],
            substats:[{key:'eleMas',value:140},{key:'critRate_',value:3.9},{key:'def',value:23},{key:'enerRech_',value:6.5}],
        })),
    }
    const delay = ms => new Promise(resolve => setTimeout(resolve, ms))
    const visible = el => el.getClientRects().length && getComputedStyle(el).visibility !== 'hidden'
    const find = selector => [...document.querySelectorAll(selector)].filter(visible)
    async function wait(name, read) {
        const deadline = performance.now() + 12500
        while (performance.now() < deadline) {
            const result = read()
            if (result) return result
            await delay(50)
        }
        throw new Error('missing ' + name)
    }
    async function click(selector, label, last = false) {
        const button = await wait(label || selector, () => {
            const matches = find(selector).filter(el => !el.disabled && (!label || el.textContent.trim() === label))
            return last ? matches.at(-1) : matches[0]
        })
        button.click()
    }
    const press = (text, last) => click('button,[role="button"],[role="radio"],a,label,span',text,last)

    function upload(input, data, filename) {
        const transfer = new DataTransfer()
        transfer.items.add(new File([JSON.stringify(data)], filename, {type:'application/json'}))
        input.files = transfer.files
        input.dispatchEvent(new Event('change', {bubbles:true}))
    }
    async function importAxis() {
        const axis = await (await fetch('/synthetic.mona-axis.json')).json()
        location.hash = '/team-optimization'
        await wait('axis import', () => find('[data-axis-import]:enabled').length)
        const input = document.querySelector('.team-configurations input[type="file"]')
        upload(input, axis, 'synthetic.mona-axis.json')
        // This button appears only after the real account library write resolves.
        await wait('active team', () => find('.team-configurations .actions button')
            .some(el => el.innerText.trim() === '计算当前配装' && !el.disabled))
        checkpoints.push('axis_import')
    }
    async function checkAxis() {
        const expected = await (await fetch('/synthetic.mona-axis.json')).json()
        location.hash = '/team-optimization'
        await wait('restored team', () => find('.team-configurations .actions button').length)
        await click('[data-tour="team.manage-btn"]')
        const title = await wait('saved axis', () => find('#team-axis-name')[0])
        check(title.value === expected.title, 'wrong restored axis')

        // Capture the actual download Blob on desktop, or the exact text
        // passed to MonaLocal.saveFile on Android. Nothing leaves the test.
        const create = URL.createObjectURL
        const blobs = new Map()
        URL.createObjectURL = blob => {
            const url = create.call(URL, blob)
            blobs.set(url, blob)
            return url
        }
        function capture(event) {
            const link = event.target.closest('a[download]')
            if (!link) return
            event.preventDefault()
            const blob = blobs.get(link.href)
            axisExport = {filename:link.download, mimeType:blob.type, text:blob.text()}
        }
        document.addEventListener('click', capture, true)
        try {
            await click('.editor-actions button', '导出')
            const output = await wait('exported axis', () => axisExport)
            check(output.filename === expected.id + '.mona-axis.json' && output.mimeType === 'application/json', 'wrong axis file')
            check(JSON.stringify(JSON.parse(await output.text)) === JSON.stringify(expected), 'axis changed after save and export')
        } finally {
            document.removeEventListener('click', capture, true)
            URL.createObjectURL = create
        }
        checkpoints.push('axis_export')
        await click('.editor-actions button', '用于计算')
        await click('.team-configurations .actions button', '计算当前配装')
        await wait('calculated team detail', () => find('.dps-events').length)
        const damage = Number(find('.metric-total strong')[0].innerText.replaceAll(',', ''))
        check(damage === 382136.84, 'unexpected team damage ' + damage)
        checkpoints.push('team_result')
        return {actions:expected.timeline.length, selections:expected.selections, damage}
    }

    async function importAndSave() {
        location.hash = '/calculate'
        for (const text of ['关闭统计','以离线模式继续','先自己逛逛']) await press(text)
        location.hash = '/calculate'
        await wait('calculator', () => find('button.calc-top-run')[0])
        checkpoints.push('offline')
        location.hash = '/artifacts'
        await wait('artifact list', () => find('.art-count')[0])
        if (find('[data-tour="artifacts.import"]').length) {
            await click('[data-tour="artifacts.import"]')
        } else {
            const menu = await wait('mobile inventory menu', () => find('[data-tour="artifacts.more"]')[0])
            menu.dispatchEvent(new KeyboardEvent('keydown', {key:'Enter', bubbles:true, cancelable:true}))
            await click('[data-slot="dropdown-menu-item"]', '导入')
        }
        const file = await wait('GOOD input', () => document.querySelector('[role="dialog"] input[type="file"]'))
        upload(file, inventory, 'GOOD.json')
        await click('[role="dialog"] button', '确定')
        const uid = await wait('synthetic uid', () => find('[role="dialog"] input').filter(el => el.type !== 'file').at(-1))
        uid.value = '100000001'
        uid.dispatchEvent(new Event('input', {bubbles:true}))
        await press('确定',true)
        // The first selected slot shows just one card. Read the inventory
        // total independently of the active filter and virtualized rows.
        await wait('six imported pieces', () => /共\s*6\s*件/.test(find('.art-count')[0]?.innerText) && find('button.art-card').length)
        checkpoints.push('GOOD')
        await importAxis()
        location.hash = '/calculate'

        // Observe the real IndexedDB commit, then start a new document at
        // the preset URL without sending a hashchange to the warm router.
        let committed = false
        const put = IDBObjectStore.prototype.put
        IDBObjectStore.prototype.put = function (value, key) {
            const request = put.apply(this, arguments)
            if (String(key).startsWith('mona_account_presets_') && JSON.stringify(value).includes(preset)) {
                this.transaction.addEventListener('complete', () => { committed = true }, {once:true})
            }
            return request
        }
        await click('button.preset-save')
        const prompt = await wait('preset prompt', () =>
            find('[role="dialog"]').find(el => el.innerText.includes('新建自定义预设') && el.querySelector('input')))
        const name = prompt.querySelector('input')
        name.value = preset
        name.dispatchEvent(new Event('input', {bubbles:true}))
        const save = await wait('save preset', () => [...prompt.querySelectorAll('button')]
            .find(el => !el.disabled && el.innerText.trim() === '确定'))
        save.click()
        await wait('preset saved', () => committed && find('button.preset-save')[0]?.innerText.includes(preset))
        IDBObjectStore.prototype.put = put
        checkpoints.push('preset_saved')
        sessionStorage.setItem('kuutarPageProbe', JSON.stringify({ready,calls:[...calls],wasm,checkpoints}))
        history.replaceState(history.state, '', '#/calculate?preset=' + preset)
        location.reload()
    }
    async function exercise() {
        if (!resume) return importAndSave()
        await wait('cold preset', () => find('button.preset-save')[0]?.innerText.includes(preset))
        checkpoints.push('cold_preset')
        await click('button.calc-top-run')
        await press('查看搭配')
        await wait('two builds', () => find('.build-result').length === 2)
        checkpoints.push('search')
        await click('.build-result button', '详情')
        const stats = await wait('build detail', () => find('.result-stats')[0]?.innerText)
        checkpoints.push('details')
        await click('.build-result',null,true)
        await press('新评分')
        await click('.calculate-artifact-score')
        await wait('dynamic score', () => find('.score-basis-button')[0])
        const score = await wait('dynamic score value', () =>
            find('.artifact-grade-summary strong').map(el => el.textContent.trim()).find(value => /\d/.test(value)))
        checkpoints.push('dynamic_score')
        const team = await checkAxis()
        await delay(180)
        check(typeof WebAssembly === 'undefined' && !wasm.length, 'WASM became available')
        for (const operation of ['search','build_previews','dynamic_score','team_result']) {
            check(calls.has(operation), 'missing native operation ' + operation)
        }
        window.nativeProbe ||= {
            ok:true,ready_epoch_ms:ready,checkpoints,calls:[...calls].sort(),wasm,team,
            elapsed_page_ms:Math.round(performance.timeOrigin + performance.now() - ready),stats,score,width:innerWidth,
        }
    }
    window.addEventListener('DOMContentLoaded', () => exercise().catch(fail), {once:true})
})()
