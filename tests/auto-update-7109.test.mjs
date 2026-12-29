import test from 'node:test'
import assert from 'node:assert/strict'
import {mkdtemp, mkdir, cp, writeFile, readFile, rm, access} from 'node:fs/promises'
import path from 'node:path'
import {tmpdir} from 'node:os'
import http from 'node:http'
import {EventEmitter} from 'node:events'
import {execFileSync} from 'node:child_process'
import {createRequire} from 'node:module'
import {LocalUpdater} from '../server/updates.mjs'
import {createLocalServer} from '../server/local.mjs'
import {findReleaseAsset, releaseAsset, sourceUrl, fetchReleaseMetadata} from '../server/update-sources.mjs'
import {describeRelease} from '../src/platform/release-update.mjs'
const require = createRequire(import.meta.url)
const repository = 'https://github.com/TwiceDrop/genshin_artifact/releases/'
const metadata = size => ({tag_name: 'v7.1.10', html_url: repository + 'tag/v7.1.10', body: '合成更新',
    assets: ['windows_x64_setup.exe', 'windows_desktop_tauri_x64.exe', 'web.zip', 'android.apk'].map(kind => ({
        name: 'genshin_artifact_V7.1.10_' + kind,
        browser_download_url: repository + 'download/v7.1.10/genshin_artifact_V7.1.10_' + kind, size,
    }))})
const listen = server => new Promise(resolve => server.listen(0, '127.0.0.1', resolve))
const close = server => new Promise(resolve => {server.close(resolve); server.closeAllConnections()})
const psQuote = value => "'" + value.replaceAll("'", "''") + "'"
const powershell = code => execFileSync('powershell.exe',
    ['-NoProfile', '-EncodedCommand', Buffer.from(code, 'utf16le').toString('base64')], {encoding: 'utf8', windowsHide: true})

test('1. release metadata uses an available source and selects EXE, ZIP, APK with correct version', async () => {
    const urls = []
    const release = await fetchReleaseMetadata(async url => {
        urls.push(url)
        if (url.startsWith('https://api.github.com')) throw new Error('合成直连失败')
        return new Response(JSON.stringify(metadata(128)), {headers: {'Content-Type': 'application/json'}})
    }, true)
    const described = describeRelease(release, '7.1.09')
    assert.equal(described.newer, true)
    assert.equal(described.version, 'v7.1.10')
    assert.equal(findReleaseAsset(described, 'installer'), undefined)
    assert.match(releaseAsset(described, 'tauri').name, /tauri_x64\.exe$/)
    assert.match(releaseAsset(described, 'portable').name, /web\.zip$/)
    assert.match(releaseAsset(described, 'android').name, /android\.apk$/)
    assert.deepEqual(urls, ['https://cnb.cool/twicedrop/genshin_artifact/-/releases/latest'])
    assert.equal(sourceUrl('https://github.com/a', 'github'), 'https://github.com/a')
})

test('2. real local API downloads complete bytes; truncation and cancellation do not install; installer starts before tray exit signal', async () => {
    const root = await mkdtemp(path.join(tmpdir(), 'mona-update-api-'))
    let mode = 'short', signals = 0, command, argumentsList, takeover = true
    const payload = Buffer.alloc(65536, 42)
    const fixture = http.createServer((req, res) => {
        if (req.headers.range) {res.writeHead(206); res.end(payload.subarray(0, 16384)); return}
        if (mode === 'short') {res.end(payload.subarray(0, 10)); return}
        if (mode === 'slow') {res.write(payload.subarray(0, 10)); return}
        res.end(payload)
    })
    await listen(fixture)
    const updater = new LocalUpdater({root: path.resolve('.'), directory: root,
        fetchImpl: (url, options) => url.includes('/releases/latest') ?
            Promise.resolve(new Response(JSON.stringify(metadata(payload.length)))) :
            fetch('http://127.0.0.1:' + fixture.address().port + '/', options),
        launch: (exe, args) => {
            command = exe; argumentsList = args
            const child = new EventEmitter(); child.unref = () => {}
            queueMicrotask(() => {
                child.emit('spawn')
                assert.equal(signals, 0, 'spawn alone must not close the application')
                child.emit('message', takeover ? {ready: true} : {error: '合成安装脚本未就绪'})
            })
            return child
        }, notify: () => {signals++}})
    const server = createLocalServer({updater, credentialStore: {}})
    await listen(server)
    const api = async (name, body) => {
        const response = await fetch('http://127.0.0.1:' + server.address().port + '/api/update/' + name,
            {method: body === undefined ? 'GET' : 'POST', headers: {'x-mona-local': '1', 'Content-Type': 'application/json'},
                ...(body === undefined ? {} : {body: JSON.stringify(body)})})
        return {status: response.status, data: await response.json()}
    }
    const originalPid = process.env.MONA_LAUNCHER_PID
    try {
        process.env.MONA_LAUNCHER_PID = String(process.pid)
        assert.equal((await api('latest', {accelerated: false})).data.tag_name, 'v7.1.10')
        assert.equal((await api('probe', {version: 'v7.1.10', source: 'github'})).status, 200)
        await api('download', {version: 'v7.1.10', source: 'github'}); await updater.task
        assert.equal((await api('status')).data.phase, 'error')
        assert.match(updater.status().error, /下载不完整/)
        assert.equal((await api('install', {})).status, 502)
        assert.equal(signals, 0)
        await assert.rejects(access(updater.state.file + '.part'))
        mode = 'slow'
        await api('download', {version: 'v7.1.10', source: 'github'})
        assert.equal((await api('cancel', {})).data.phase, 'cancelled')
        assert.equal(signals, 0)
        mode = 'complete'
        await api('download', {version: 'v7.1.10', source: 'github'}); await updater.task
        assert.equal((await api('status')).data.phase, 'ready')
        assert.deepEqual(await readFile(updater.state.file), payload)
        const completedFile = updater.state.file
        assert.equal((await api('cancel', {})).data.phase, 'cancelled')
        assert.equal((await api('install', {})).status, 502)
        assert.equal(signals, 0)
        await assert.rejects(access(completedFile))
        await api('download', {version: 'v7.1.10', source: 'github'}); await updater.task
        takeover = false
        assert.equal((await api('install', {})).status, 502)
        assert.equal(updater.status().phase, 'ready')
        assert.equal(signals, 0)
        takeover = true
        assert.equal((await api('install', {})).data.phase, 'installing')
        assert.equal(command, path.join(updater.state.directory, 'node.exe'))
        assert.ok(argumentsList.includes(path.join(updater.state.directory, 'install-update.mjs')))
        assert.ok(argumentsList.includes(String(server.address().port)))
        assert.equal(signals, 1)
        assert.match(await readFile(path.join(updater.state.directory, 'install-update.ps1'), 'utf8'), /Install-PortablePackage/)
    } finally {
        if (originalPid === undefined) delete process.env.MONA_LAUNCHER_PID
        else process.env.MONA_LAUNCHER_PID = originalPid
        await close(server); await close(fixture)
        assert.ok(root.startsWith(path.join(tmpdir(), 'mona-update-api-')))
        await rm(root, {recursive: true, force: true})
    }
})

test('the local update API does not expose or install the old Windows setup package', async () => {
    const name = 'synthetic_windows_x64_setup.exe'
    const updater = {
        kind: 'installer', info: () => ({kind: 'installer', canInstall: true}),
        latest: async () => ({assets: [{name}, {name: 'synthetic_windows_x64.exe'}]}),
    }
    const server = createLocalServer({updater, credentialStore: {}})
    await listen(server)
    try {
        const call = (action, method = 'POST') => fetch(`http://127.0.0.1:${server.address().port}/api/update/${action}`, {
            method, headers: {'x-mona-local': '1', 'Content-Type': 'application/json'}, ...(method === 'POST' && {body: '{}'}),
        })
        assert.deepEqual(await (await call('info', 'GET')).json(), {kind: 'installer', canInstall: false})
        assert.deepEqual((await (await call('latest')).json()).assets, [{name: 'synthetic_windows_x64.exe'}])
        for (const action of ['probe', 'download', 'install']) assert.equal((await call(action)).status, 403)
    } finally { await close(server) }
})

test('3. portable update accepts the default trailing-separator root and applies a real synthetic ZIP while preserving data', async () => {
    assert.ok(new LocalUpdater().root.endsWith(path.sep))
    const root = await mkdtemp(path.join(tmpdir(), 'mona-update-zip-'))
    const stage = path.join(root, 'stage'), target = path.join(root, 'existing app'), zip = path.join(root, 'fixture.zip')
    try {
        for (const name of ['dist', 'server', 'script', 'runtime']) {
            await mkdir(path.join(stage, name), {recursive: true})
            await mkdir(path.join(target, name), {recursive: true})
            await writeFile(path.join(stage, name, name === 'dist' ? 'index.html' : 'program.txt'), 'new-' + name)
            await writeFile(path.join(target, name, name === 'dist' ? 'index.html' : 'program.txt'), 'old-' + name)
        }
        await cp(path.resolve('server'), path.join(stage, 'server'), {recursive: true, filter: file => !file.endsWith('.local.json')})
        for (const name of ['启动7.1.10.exe', '启动7.1.10.bat', 'LICENSE', 'THIRD_PARTY_NOTICES.md', 'LICENSE.miao'])
            await writeFile(path.join(stage, name), 'fixture')
        await mkdir(path.join(target, '.local-data'))
        await writeFile(path.join(target, '.local-data', 'synthetic.json'), 'synthetic-saved-data')
        await writeFile(path.join(target, 'user-file.txt'), 'keep')
        await writeFile(path.join(target, '启动7.1.09.exe'), 'old')
        await writeFile(path.join(target, '启动7.1.09.bat'), 'old')
        const helper = path.resolve('script/install-update.ps1')
        powershell("$ErrorActionPreference='Stop'\n$tokens=$null;$errors=$null\n" +
            '$ast=[Management.Automation.Language.Parser]::ParseFile(' + psQuote(helper) + ',[ref]$tokens,[ref]$errors)\n' +
            "if($errors.Count){throw $errors[0]}\n" +
            "$function=$ast.Find({param($item) $item -is [Management.Automation.Language.FunctionDefinitionAst] -and $item.Name -eq 'Install-PortablePackage'},$true)\n" +
            'Invoke-Expression $function.Extent.Text\n' +
            '$destinationPath=[IO.Path]::GetFullPath(' + psQuote(new LocalUpdater().root) + ')\n' +
            "$prefix=$function.Find({param($item) $item -is [Management.Automation.Language.AssignmentStatementAst] -and $item.Left.VariablePath.UserPath -eq 'destinationPrefix'},$true)\n" +
            'Invoke-Expression $prefix.Extent.Text\n' +
            "foreach($name in @('dist','server','script','runtime')){\n" +
            "if(-not ([IO.Path]::GetFullPath((Join-Path $destinationPath $name))).StartsWith($destinationPrefix,[StringComparison]::OrdinalIgnoreCase)){throw '默认更新根目录未接受程序子目录'}\n}\n" +
            "$sibling=$destinationPath.TrimEnd([IO.Path]::DirectorySeparatorChar)+'-outside'+[IO.Path]::DirectorySeparatorChar+'dist'\n" +
            "if($sibling.StartsWith($destinationPrefix,[StringComparison]::OrdinalIgnoreCase)){throw '相似名称的兄弟目录未被排除'}\n" +
            'Compress-Archive -Path ' + psQuote(path.join(stage, '*')) + ' -DestinationPath ' + psQuote(zip) + '\n' +
            'Install-PortablePackage ' + psQuote(zip) + ' ' + psQuote(target + path.sep) + " '7.1.10'")
        for (const name of ['dist', 'server', 'script', 'runtime'])
            assert.equal(await readFile(path.join(target, name, name === 'dist' ? 'index.html' : 'program.txt'), 'utf8'), 'new-' + name)
        assert.equal(await readFile(path.join(target, '.local-data', 'synthetic.json'), 'utf8'), 'synthetic-saved-data')
        assert.equal(await readFile(path.join(target, 'user-file.txt'), 'utf8'), 'keep')
        await assert.rejects(access(path.join(target, '启动7.1.09.exe')))
        await assert.rejects(access(path.join(target, '启动7.1.09.bat')))
        await access(path.join(target, '启动7.1.10.exe'))
        await access(path.join(target, '启动7.1.10.bat'))
        execFileSync(process.execPath, ['--input-type=module', '-e', "await import('./server/local.mjs')"], {cwd: target, windowsHide: true})
    } finally {
        assert.ok(root.startsWith(path.join(tmpdir(), 'mona-update-zip-')))
        await rm(root, {recursive: true, force: true})
    }
})

test('4. real update component compiles and runs source selection, download progress and install actions', async () => {
    const compiler = require('@vue/compiler-sfc'), parser = require('@babel/parser')
    const {descriptor} = compiler.parse(await readFile('src/App.vue', 'utf8'))
    compiler.compileScript(descriptor, {id: 'update-regression'})
    const template = compiler.compileTemplate({source: descriptor.template.content, filename: 'src/App.vue', id: 'update-regression'})
    assert.deepEqual(template.errors, [])
    const code = descriptor.scriptSetup.content, ast = parser.parse(code, {sourceType: 'module'})
    let body = code
    for (const node of ast.program.body.filter(node => node.type === 'ImportDeclaration').reverse())
        body = body.slice(0, node.start) + body.slice(node.end)
    const calls = [], usage = []
    let phases = ['pending', 'paused', 'downloading', 'ready']
    const bindings = {
        ref: value => ({value}), computed: get => ({get value() {return get()}}), onMounted() {}, onBeforeUnmount() {}, watch() {},
        useRoute: () => ({name: 'home'}), createPatchChecker: () => async () => ({status: 'disabled'}), startPatchChecks: () => ({requestCheck() {}, stop() {}}), refreshPatchInfo: async () => ({}),
        ElMessage: {error: message => {throw Error(message)}, success() {}},
        process: {env: {MONA_VERSION: '7.1.09', MONA_UPDATE_VERSION: '7.1.09.0'}},
        createReleaseCheckCoordinator: version => {
            assert.equal(version, '7.1.09.0')
            return async () => describeRelease(metadata(128), version)
        },
        isAutomaticUpdateEnabled: () => true, setAutomaticUpdateEnabled: () => true, MANUAL_UPDATE_EVENT: 'test',
        openReleaseDownload: () => calls.push('external'), UPDATE_SOURCES: [{id: 'cnb', name: 'CNB.cool'}, {id: 'github', name: 'GitHub'}, {id: 'mirror', name: 'Mirror'}],
        sourceUrl, findReleaseAsset, releaseAsset,
        getUpdatePlatform: async () => ({kind: 'android', canInstall: true}),
        getResumableUpdateStatus: async (release, kind) => {
            assert.equal(release.version, 'v7.1.10')
            assert.equal(kind, 'android')
            return {phase: 'idle', downloaded: 0, total: 0}
        },
        probeUpdateSource: async (release, kind, source) => {calls.push('probe:'+source);return {speed: source === 'mirror' ? 2000 : 1000, elapsed: 10}},
        getUpdateStatus: async () => ({phase: phases.shift(), downloaded: 128, total: 128}),
        startUpdateDownload: async (release, kind, source) => {calls.push('source:'+source,'download'); return {phase: 'pending', downloaded: 0, total: 128}},
        cancelUpdateDownload: async () => ({phase: 'cancelled'}), installDownloadedUpdate: async () => {calls.push('install')},
        setTimeout: callback => {callback()},
        recordUsage: id => usage.push(id),
    }
    const setup = new Function(...Object.keys(bindings), body + '\nreturn {checkForUpdates, acceptUpdate, openOtherSources, acceptOtherSource, cancelDownload, progress, otherSource};')(...Object.values(bindings))
    await setup.checkForUpdates(true)
    assert.deepEqual(calls, [], 'opening the update prompt does not probe any download source')
    await setup.acceptUpdate()
    assert.deepEqual(calls, ['source:cnb', 'download', 'install'])
    assert.deepEqual(usage, ['action.update-install'])
    assert.equal(setup.progress.value.phase, 'installing')
    assert.equal(phases.length, 0, 'waiting and paused states must keep polling until ready')
    calls.length = 0
    phases = ['ready']
    setup.progress.value = {phase:'idle'}
    await setup.openOtherSources()
    assert.deepEqual(calls, ['probe:github','probe:mirror'], 'CNB is never speed tested')
    assert.equal(setup.otherSource.value, 'mirror')
    await setup.acceptOtherSource()
    assert.deepEqual(calls, ['probe:github','probe:mirror','source:mirror','download','install'])
    calls.length = 0
    let completeStatus
    bindings.getUpdateStatus = () => new Promise(resolve => {completeStatus = resolve})
    const cancelled = new Function(...Object.keys(bindings), body + '\nreturn {checkForUpdates, acceptUpdate, cancelDownload, progress};')(...Object.values(bindings))
    await cancelled.checkForUpdates(true)
    const pending = cancelled.acceptUpdate()
    while (!completeStatus) await new Promise(resolve => setImmediate(resolve))
    await cancelled.cancelDownload()
    completeStatus({phase: 'paused', downloaded: 0, total: 128, message: '等待网络连接（代码 2）'})
    await pending
    assert.equal(cancelled.progress.value.phase, 'cancelled', 'late status must not replace cancellation')
    assert.deepEqual(calls, ['source:cnb','download'])

    const desktopName = 'genshin_artifact_V7.2.07_windows_desktop_tauri_x64.exe'
    const assets = [desktopName, 'genshin_artifact_V7.2.07_android.apk'].map(name => ({name,
        browser_download_url: repository + 'download/v7.2.07/' + name}))
    const manifest = {tag_name: 'v7.2.07', html_url: repository + 'tag/v7.2.07', assets}
    const {displayVersion, updateVersion} = JSON.parse(await readFile('package.json', 'utf8'))
    let onDevMount, devManualCheck, developmentChecks = 0, developmentPatchChecks = 0, dslChecks = 0
    const devNotices = []
    const devBindings = {...bindings, process: {env: {NODE_ENV: 'development',
        MONA_VERSION: displayVersion, MONA_UPDATE_VERSION: updateVersion}},
        onMounted: mount => {onDevMount = mount},
        updateOnlineDsl: async () => {dslChecks++},
        startPatchChecks: () => {developmentPatchChecks++},
        setInterval: () => {throw Error('development should not schedule release checks')},
        window: {addEventListener(event, listener) {assert.equal(event, 'test'); devManualCheck = listener}},
        createReleaseCheckCoordinator: version => async () => {
            assert.equal(version, updateVersion)
            developmentChecks++
            return describeRelease(manifest, version)
        },
        showCalculationNotice: (type, message) => devNotices.push([type, message]),
    }
    const dev = new Function(...Object.keys(devBindings), body + '\nreturn {updateVisible};')(...Object.values(devBindings))
    onDevMount()
    assert.equal(dslChecks, 1)
    assert.equal(developmentChecks, 0)
    assert.equal(developmentPatchChecks, 1)
    await devManualCheck()
    assert.equal(developmentChecks, 1)
    assert.equal(dev.updateVisible.value, false)
    assert.deepEqual(devNotices, [['success', '当前已是最新版本（'+displayVersion+'）']])

    const unexpected = () => assert.fail('主播版不应启动在线手法、补丁或软件更新')
    let mountStreamer, unmountStreamer
    const streamer = {...bindings, process: {env: {MONA_STREAMER_EDITION: true, NODE_ENV: 'production'}},
        onMounted: fn => { mountStreamer = fn }, onBeforeUnmount: fn => { unmountStreamer = fn },
        updateOnlineDsl: unexpected, createReleaseCheckCoordinator: unexpected, refreshPatchInfo: unexpected,
        startPatchChecks: unexpected, isAutomaticUpdateEnabled: unexpected, setInterval: unexpected,
        window: {addEventListener: unexpected, removeEventListener: unexpected},
    }
    new Function(...Object.keys(streamer), body)(...Object.values(streamer))
    mountStreamer()
    unmountStreamer()

    const nextRelease = describeRelease(manifest, '7.2.06.04')
    for (const [kind, canInstall, release, shouldPrompt] of [
        ['tauri', false, nextRelease, true],
        ['tauri', true, nextRelease, true],
        ['android', true, nextRelease, true],
        ['tauri', false, describeRelease({...manifest, assets: assets.slice(1)}, '7.2.06.04'), false],
    ]) {
        bindings.createReleaseCheckCoordinator = () => async () => release
        bindings.getUpdatePlatform = async () => ({kind, canInstall})
        let resumed = false
        bindings.getResumableUpdateStatus = async () => {
            resumed = true
            return {phase: 'idle'}
        }
        const downloads = []
        bindings.openReleaseDownload = async url => downloads.push(url)
        const check = new Function(...Object.keys(bindings), body + '\nreturn {checkForUpdates, acceptUpdate, updateVisible, availableRelease};')(...Object.values(bindings))
        await check.checkForUpdates()
        assert.equal(check.updateVisible.value, shouldPrompt, kind)
        assert.equal(resumed, shouldPrompt && canInstall, kind)
        assert.equal(check.availableRelease.value, shouldPrompt ? release : null, kind)
        if (shouldPrompt && !canInstall) {
            calls.length = 0
            await check.acceptUpdate('cnb')
            await check.checkForUpdates()
            await check.acceptUpdate('github')
            assert.deepEqual(downloads, [
                'https://cnb.cool/twicedrop/genshin_artifact/-/releases/download/v7.2.07/' + desktopName,
                repository + 'download/v7.2.07/' + desktopName,
            ])
            assert.deepEqual(calls, [], 'browser opens the desktop attachment without starting an in-place update')
        }
    }
})
