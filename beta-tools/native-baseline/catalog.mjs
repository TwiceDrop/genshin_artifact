import {createHash} from 'node:crypto';
import {readFileSync} from 'node:fs';
import {characterPackages} from '../../beta-data/team-engine/character-packages.mjs';
import {TEAM_ACTION_RULES_VERSION} from '../../beta-data/team-engine/rules-version.mjs';
import {PATCHABLE_DATA} from '../../server/patchable-data.mjs';
import {data, read} from '../runtime.mjs';

function files(paths) {
    return Object.fromEntries(paths.map(path => {
        const bytes = readFileSync(new URL('../../' + path, import.meta.url));
        return [path, createHash('sha256').update(bytes).digest('hex')];
    }));
}

function namesBy(catalog, field) {
    const groups = {};
    for (const [name, entry] of Object.entries(catalog)) (groups[entry[field]] ??= []).push(name);
    return groups;
}

export function catalog() {
    const {version, displayVersion, updateVersion, devPatchBaseVersion} = read('package.json');
    return {
        version, displayVersion, updateVersion, devPatchBaseVersion,
        teamRules: TEAM_ACTION_RULES_VERSION,
        loadedWasm: files([
            'mona_wasm/pkg/mona_effect_bridge_progress.wasm',
            'mona_wasm/extension/mona_extension_bg_progress.wasm',
            'mona_wasm/dsl-expression/dsl-expression_bg.wasm',
        ]),
        preservedWasm: files(['mona_wasm/pkg/mona_wasm_bg.wasm']),
        dataFiles: files([...Object.values(PATCHABLE_DATA), 'src/assets/_gen_weapon.js',
            'src/assets/_gen_artifact.js', 'beta-data/dsl-skill-names.json', 'beta-data/team-engine/character-packages.mjs']),
        overlay: {applied: false, patchable: PATCHABLE_DATA,
            weapons: data.weapons.weapons.map(w => w.name),
            signatureWeapons: data.signatureWeapons.weapons.map(w => w.name)},
        characters: namesBy(data.characters, 'element'),
        weapons: namesBy(read('src/assets/_gen_weapon.js'), 'type'),
        sets: Object.values(read('src/assets/_gen_artifact.js')).map(set => set.name2),
        team: Object.keys(characterPackages),
    };
}
