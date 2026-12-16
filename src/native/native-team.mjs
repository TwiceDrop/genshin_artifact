import { normalizeEnemy } from '../../beta-data/enemy-interface.mjs'
import { nativeArtifact, nativeCharacter, nativeInput } from './input.mjs'

const slots = ['flower', 'feather', 'sand', 'goblet', 'head']

export function nativeRotation(axis, characters, freezable) {
    if (!Object.hasOwn(axis, 'selections')) {
        throw Error('旧轴已保留。请另存为新轴，在时间轴中手动设置反应后再计算。')
    }
    const { selections, ...saved } = axis
    const party = characters.map(c => nativeCharacter({ ...c, params: c.params ?? {} }))
    // Team loadouts determine Blizzard Strayer from the actual candidate.
    return { axis: saved, characters: party, freezable, blizzard_strayer: party.map(() => false), selections }
}

export function teamRequest(input, artifacts, mode, threads) {
    const { single_interfaces: members, team_dps: settings } = input
    const rotation = nativeRotation(settings.axis, members.map(p => p.character),
        Array(settings.enemy_count).fill(settings.frozen))
    const enemy = normalizeEnemy(settings.enemy)
    const byId = new Map(artifacts.map(a => [a.id, a]))
    const profiles = members.map((p, r) => {
        const current = settings.initial_ids[r] ?? []
        const gear = current.filter(id => id != null && id !== -1).map(id => {
            const found = byId.get(id)
            if (!found && mode === 'evaluate') throw Error('[input] team.profiles[' + r + '].artifacts ' + id)
            return found
        }).filter(Boolean)
        return nativeInput({
            character: rotation.characters[r], weapon: p.weapon, artifacts: gear, buffs: [],
            artifact_config: p.artifact_config, enemy,
        })
    })
    const team = {
        rotation, profiles, initial_hp: settings.initial_hp, damage_scope: settings.damage_scope,
        enemy_is_slime: settings.enemy_is_slime, narzissenkreuz_enabled: settings.narzissenkreuz_enabled,
        weapon_conditions: settings.weapon_conditions, widsith_mode: settings.widsith_mode,
    }
    if (mode === 'evaluate') return { operation: 'team_result', team }
    return {
        operation: 'joint', team,
        inventory: artifacts.map(a => ({ ...nativeArtifact(a), omit:a.omit, owner:a.owner })),
        roles: members.map(p => ({ filter:p.filter ?? {}, constraint:p.constraint ?? {} })),
        initial_ids: settings.initial_ids, objective: settings.objective, metric: settings.metric,
        limit: settings.result_count, minimum_artifact_level: settings.minimum_artifact_level,
        time_limit_ms: settings.search_duration_ms, threads,
    }
}

function row(summary, ids, team) {
    const total = values => values.reduce((a,b) => a+b, 0)
    return {
        expectation:summary.damage, critical:total(summary.critical), non_critical:total(summary.non_critical),
        duration:summary.duration, dps:summary.dps, branches:summary.branches,
        character_damage:summary.contributions.map((expectation,r) => ({
            expectation, critical:summary.critical[r], non_critical:summary.non_critical[r],
        })),
        artifacts:ids.map(items => Object.fromEntries(slots.map((slot,i) => [slot,items?.[i]]))),
        profiles:team.profiles.map(({character,weapon}) => ({
            character:Object.fromEntries(Object.entries(character).filter(([,value])=>value!==undefined)),weapon,
        })),
        enemy:team.profiles[0].enemy,
    }
}

export function teamResponse(request, output, settings) {
    if (request.operation === 'team_result') {
        const detail = row(output.summary, settings.initial_ids, request.team)
        detail.eventTrace = output.eventTrace
        detail.panels = output.panels.map(panel => Object.fromEntries(
            Object.entries(panel).filter(([,value]) => typeof value === 'number')
                .map(([key,value]) => [key,{ compiled:value }]),
        ))
        let fanfare = 0
        for (const event of detail.eventTrace.events) {
            if (event.channel === 'health') for (const { value } of event.states) fanfare = Math.max(fanfare,value.fanfare)
        }
        detail.fanfare = fanfare
        return { results:[detail], objective:settings.objective, metric:settings.metric, evaluated_teams:1 }
    }
    if (!output.results.length) {
        throw Error('本次联合搜索未找到满足四人配装限制的组合；已评估 '+output.evaluated_teams+' 组')
    }
    return {
        ...output,
        search_stats: { pruned_nodes:output.pruned_nodes },
        search_stop_reason:output.cancelled ? 'stopped' : output.search_stop_reason,
        results:output.results.map(result => row(result,result.ids,request.team)),
    }
}

export async function runNativeTeam(input, artifacts, { mode, signal, stopSignal, onProgress, threads }, send) {
    const settings = input.team_dps
    const request = teamRequest(input,artifacts,mode,threads)
    // Rust emits its first search progress after assembling the baseline.
    let started
    const controller = new AbortController()
    const cancel = () => controller.abort()
    for (const source of [signal,stopSignal]) {
        if (source?.aborted) cancel()
        source?.addEventListener('abort',cancel,{once:true})
    }
    try {
        const result = await send(request, {
            signal:controller.signal,
            backend: mode === 'optimize' ? settings.compute_backend : 'cpu',
            adapter: mode === 'optimize' ? settings.adapter : undefined,
            onProgress:progress => {
                started ??= performance.timeOrigin + performance.now()
                const duration = settings.search_duration_ms
                onProgress?.({
                    ...progress,
                    phase:'search', evaluated_teams:progress.evaluated, feasible_teams:progress.matched,
                    total_teams:progress.candidate_space_known===false ? null : progress.candidates,
                    search_duration_ms:duration, search_started_ms:started,
                    search_deadline_ms:duration == null ? null : started + duration,
                })
            },
        })
        if (signal?.aborted || (result.cancelled && !stopSignal?.aborted)) {
            throw new DOMException('Cancelled','AbortError')
        }
        return teamResponse(request,result,settings)
    } finally {
        for (const source of [signal,stopSignal]) source?.removeEventListener('abort',cancel)
    }
}
