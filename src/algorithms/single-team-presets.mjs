import {TEAM_BUFF_SOURCES} from '../../beta-data/team-buff-sources.mjs';
import {presetDisplayName} from '../utils/preset-workflow.mjs';

const clone = value => JSON.parse(JSON.stringify(value));
const SUPPORTED_SOURCES = new Set(TEAM_BUFF_SOURCES);

export function createTeamContextSource(presetName, preset) {
    const item = preset?.item || preset;
    const name = item?.character?.name;
    const characterParams = item?.character?.params?.[name] || {};
    const weaponParams = item?.weapon?.params?.HymnOfTheMaelstrom || {};
    return {
        presetName,
        sourceId: item?.miyousheKey ? `miyoushe:${item.miyousheKey}` : `preset:${presetName}`,
        triggers: {
            eActive: characterParams.e_active === true,
            songActive: characterParams.song_active === true,
            a1Active: false,
            a4Active: false,
            c1Active: characterParams.c1_active === true,
            c2Active: characterParams.c2_active === true,
            vesnaRadiance: characterParams.radiance === true,
            vesnaTalentActive: false,
            vesnaTalentCoverage: 1,
            signatureStacks: Number(weaponParams.stacks || 0),
            signatureBoosted: weaponParams.boosted === true,
            signatureOnField: weaponParams.on_field !== false,
            recipientOnField: true,
            odetteRadianceMode: characterParams.radiance_mode ?? 0,
            odetteStacks: 0, odetteBlessing: false, odetteSplendor: false, odetteDouble: false, odetteDream: false,
            qiqiTalisman: false, qiqiC6: false, sandroneBlessing: false, sandroneC1: false,
        },
    };
}

function sourceInterface(item, sourceId, triggers) {
    const character = clone(item.character);
    const weapon = clone(item.weapon);
    if (character.name === 'Vodyanitsa') {
        character.params = {Vodyanitsa:{...(character.params?.Vodyanitsa || {}),
            e_active: triggers.eActive === true,
            song_active: triggers.songActive === true,
            c1_active: triggers.c1Active === true,
            c2_active: triggers.c2Active === true}};
        if (weapon.name === 'HymnOfTheMaelstrom') {
            weapon.params = {HymnOfTheMaelstrom:{...(weapon.params?.HymnOfTheMaelstrom || {}),
                stacks: Number(triggers.signatureStacks || 0), boosted: triggers.signatureBoosted === true,
                on_field:triggers.signatureOnField !== false}};
        }
    } else if (character.name === 'Vesna') {
        character.params = {Vesna:{...(character.params?.Vesna || {}),radiance:triggers.vesnaRadiance === true}};
    }
    return {
        character, weapon, source_id:sourceId,
        buffs:(item.buffs || []).filter(buff => !buff.lock).map(buff => ({name:buff.name,config:clone(buff.config)})),
        artifact_config:item.artifactEffectMode === 'custom' ? clone(item.artifactConfig || null) : null,
        team_effects:{
            support_triggers:clone(triggers),
            a1_active:triggers.a1Active === true,
            a4_active:triggers.a4Active === true,
            vesna_talent_active:triggers.vesnaTalentActive === true,
            vesna_talent_coverage:Number(triggers.vesnaTalentCoverage ?? 1),
        },
    };
}

const overlap = label => `队友预设「${label}」与当前角色或其他队友占用了同一件圣遗物。`;
const failed = (label, error) => `队友预设「${label}」无法计算来源面板：${error?.message || error}`;

// Preset lookup, display labels and inventory callbacks stay in the UI. The
// synchronous caller marks successful donors as it iterates. A native batch
// resolves conflicts between successful donors in Rust.
export function* readTeamPresets(recipient, selectedSources, presets, getArtifact, convertArtifact, occupied = new Set()) {
    if (!selectedSources?.length) return;
    if (selectedSources.length > 3) {
        yield {issue:'单支队伍最多关联三名队友。'};
        return;
    }
    const sourceIds = new Set(), characterNames = new Set();
    const validId = id => Number.isInteger(id) && id >= 0;
    const equipped = new Set((recipient.equipped_artifact_ids || []).filter(validId));
    for (const {presetName, sourceId, triggers = {}} of selectedSources) {
        const entry = presets?.[presetName], item = entry?.item || entry;
        const label = presetDisplayName(presetName, item);
        if (!item) {yield {issue:`队友预设「${label}」已不存在，请重新选择。`};continue;}
        const name = item.character?.name;
        if (!SUPPORTED_SOURCES.has(name)) {yield {issue:`队友预设「${label}」的角色效果尚未校准。`};continue;}
        if (!item.weapon) {yield {issue:`队友预设「${label}」缺少武器，请重新保存。`};continue;}
        if (name === recipient.character?.name) {yield {issue:`队伍不能重复使用 ${name}。`};continue;}
        if (!sourceId || sourceIds.has(sourceId)) {yield {issue:`队友「${label}」的来源 ID 为空或重复。`};continue;}
        if (characterNames.has(name)) {yield {issue:`当前仅支持一名 ${name} 作为 BUFF 来源。`};continue;}
        sourceIds.add(sourceId);
        characterNames.add(name);
        if (!Array.isArray(item.artifactIds)) {
            yield {issue:`队友预设「${label}」没有保存当前装备；请打开该预设并重新保存。`};
            continue;
        }
        const ids = item.artifactIds.filter(validId);
        if (new Set(ids).size !== ids.length) {yield {issue:`队友预设「${label}」重复使用了圣遗物。`};continue;}
        if (ids.some(id => equipped.has(id) || occupied.has(id))) {yield {issue:overlap(label)};continue;}
        const gear = ids.map(getArtifact);
        if (gear.some(artifact => !artifact)) {
            yield {label, ids, issue:`队友预设「${label}」有圣遗物已从库存删除，请重新保存装备。`};
            continue;
        }
        try {
            const source = sourceInterface(item, sourceId, triggers);
            yield {presetName, sourceId, label, ids, source, artifacts:gear.map(convertArtifact)};
        } catch (error) {
            yield {label, ids, issue:failed(label, error)};
        }
    }
}

export function teamContextResult(manual, entries, evaluate, occupied = new Set()) {
    const result = {buffs:[...manual], automatic:[], sources:[], issues:[], team_context:[]};
    for (const entry of entries) {
        const {presetName, sourceId, label, ids, source} = entry;
        if (entry.issue) {
            // A batch may discover a missing piece before it knows whether a
            // prior donor succeeded. Occupation preceded inventory lookup in 7.3.
            result.issues.push(ids?.some(id => occupied.has(id)) ? overlap(label) : entry.issue);
            continue;
        }
        const report = evaluate(entry);
        if (report.occupied) {result.issues.push(overlap(label));continue;}
        if (report.error) {result.issues.push(failed(label, report.error));continue;}
        ids.forEach(id => occupied.add(id));
        result.automatic.push(...report.automatic);
        result.sources.push({presetName, sourceId, characterName:source.character.name,
            artifactCount:ids.length, effectNames:report.effectNames});
        result.team_context.push({source_id:sourceId, preset_name:presetName, triggers:source.team_effects.support_triggers});
    }
    result.buffs.push(...result.automatic);
    return result;
}
