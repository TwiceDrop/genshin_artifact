import { readTeamPresets, teamContextResult } from '../algorithms/single-team-presets.mjs'
import { nativeRequest } from './client.mjs'
import { nativeInput } from './input.mjs'

// Manual configs stay on the page. Rust only needs their identities to resolve
// overrides and party membership. Do not collapse these into a single source key.
function origin({ name, source_id, source_effect, source_character, source_buff }) {
    return { name, source_id, source_effect, source_character, source_buff }
}

function donor({ source, artifacts }) {
    const { character, weapon, buffs, artifact_config, source_id, team_effects } = source
    return {
        source_id,
        triggers: team_effects.support_triggers,
        input: nativeInput({ character, weapon, artifacts, buffs, artifact_config }),
    }
}

export async function nativeSingleTeamContext(
    recipient, selectedSources, presets, getArtifact, convertArtifact,
    { signal, artifactConfig, artifactEffectMode = 'auto' } = {},
) {
    if (signal?.aborted) throw new DOMException('Cancelled', 'AbortError')
    const entries = [...readTeamPresets(recipient, selectedSources, presets, getArtifact, convertArtifact)]
    // Vue's watchEffect collects dependencies up to the first await. Read
    // nested settings now so edits cancel this job and never change its input.
    const { manual, config } = JSON.parse(JSON.stringify({ manual: recipient.buffs || [], config: artifactConfig }))
    const result = await nativeRequest({
        operation: 'support',
        character: recipient.character.name,
        target: (recipient.target_function || recipient.tf)?.name,
        stellar_mode: recipient.team_effects?.stellar_mode,
        radiance: recipient.character.params?.Vesna?.radiance,
        buffs: manual.map(origin),
        sources: entries.filter(entry => !entry.issue).map(donor),
        artifact_effect_mode: artifactEffectMode,
        artifact_config: config,
    }, { signal })
    if (signal?.aborted || result.cancelled) throw new DOMException('Cancelled', 'AbortError')
    let index = 0
    const context = teamContextResult(manual, entries, () => result.sources[index++])
    return { ...context, effectiveArtifactConfig: result.effectiveArtifactConfig }
}
