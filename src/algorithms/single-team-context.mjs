import {deriveTeamBuffs,TEAM_BUFF_SOURCES} from '../../beta-data/hybrid-team-optimizer.mjs';
import {readTeamPresets,teamContextResult} from './single-team-presets.mjs';

export {createTeamContextSource} from './single-team-presets.mjs';

function manualOverrides(auto, manual) {
    return manual.some(buff => {
        if (buff.source_effect) return buff.source_effect === auto.source_effect;
        if (buff.source_id) return buff.source_id === auto.source_id && buff.name === auto.name;
        // Old presets do not have source IDs. The character-specific name
        // uniquely identifies the calibrated source when only one is selected.
        return buff.name === auto.name && TEAM_BUFF_SOURCES.some(name=>auto.name.startsWith(name));
    });
}

export function deriveSingleTeamContext(api, recipient, selectedSources, presets, getArtifact, convertArtifact) {
    const manual = recipient.buffs || [];
    const occupied = new Set();
    const entries = readTeamPresets(recipient, selectedSources, presets, getArtifact, convertArtifact, occupied);
    return teamContextResult(manual, entries, ({source, artifacts}) => {
        const triggers = source.team_effects.support_triggers;
        const recipientWithMode = {...recipient, team_effects:{...(recipient.team_effects || {}),
            on_field:triggers.recipientOnField !== false,
            stellar_mode:recipient.team_effects?.stellar_mode}};
        try {
            const effects = deriveTeamBuffs(api, [recipientWithMode, source], [recipient.artifacts || [], artifacts], 0);
            return {automatic:effects.filter(effect => !manualOverrides(effect, manual)), effectNames:effects.map(e => e.name)};
        } catch (error) {
            return {error};
        }
    }, occupied);
}
