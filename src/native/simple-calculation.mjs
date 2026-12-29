import { nativeRequest } from './client.mjs'
import { nativeInput } from './input.mjs'
import { simpleArtifactConfig } from '../algorithms/simple-artifact-effects.mjs'
import { simpleWeapon, weaponOutcomes } from '../algorithms/simple-weapon-effects.mjs'
import { bindCompanion, companionEffects, simulatedGear, simpleObjective } from '../algorithms/simple-calculation.mjs'
import { dslGeneratorInput } from '../algorithms/dsl-generator.mjs'
import { buffData } from '../assets/buff.js'
import characters from '../assets/_gen_character.js'
import { characterForScene } from '../algorithms/simple-character-state.mjs'
import { witchEffects } from '../algorithms/simple-supports.mjs'

// Fixed team-wide stats apply before reading the donor. Percentage shares
// derived from another panel must not recursively feed one another.
const sharedStats = new Set([
    'NoblesseOblige4', 'TenacityOfTheMillelith4', 'Instructor4', 'AThousandFloatingDreams',
    'ElegyOfTheEnd', 'FreedomSworn', 'AmberC6', 'AloyTalent1', 'AratakiIttoC4', 'AlbedoTalent2',
    'BaizhuC4', 'ElementalMastery', 'GorouTalent1', 'TighnariC4', 'ShikanoinHeizouTalent2',
    'LohenC2', 'MityaA1', 'MityaC2', 'ValeriyC2', 'XilonenC2', 'YoimiyaTalent2',
    'MonaC2', 'NilouTalent1', 'RaidenShogunC4', 'OdetteC2MarvelousSplendor',
    'AnastasyaHonors', 'SpinMoonSerenade',
])

function sourceBuffs(member, scene) {
    const buffs = scene.resonance.filter(buff => buff.name !== 'ResonanceCryo2')
    if (member.name !== 'Yelan') buffs.push(...scene.hpBuffs)
    if (member.name === 'KaedeharaKazuha' && member.character.constellation >= 2) {
        buffs.push({ name: 'KaedeharaKazuhaC2', config: 'NoConfig' })
    }
    const element = characters[member.name].element
    const recipient = { ...scene, character: member.character, element, scalesWithAttack: true,
        onField: false, snapshotAttack: false,
        elements: [element, ...scene.party.filter(id => id !== member.name).map(id => characters[id].element)] }
    // Nahida compares each donor's own mastery, including Yae's off-field C2.
    witchEffects(member.character, recipient, (name, config) => {
        if (name === 'YaeMikoC2') buffs.push({ name, source_character: member.name, config: { [name]: config } })
    })
    const sources = scene.weapon ? [...scene.sources, { name: scene.character.name,
        character: scene.character, weapon: scene.weapon }] : scene.sources
    for (const source of sources) {
        if (source.name === member.name) continue
        const { effects } = companionEffects(source, recipient)
        // Sucrose swirls the target's element. Reading a second donor's panel
        // must not change that reaction or share her percentage-based mastery.
        const fixed = effects.filter(({ id }) => sharedStats.has(id) ||
            (id === 'SucroseTalent1' && element === scene.element))
        buffs.push(...bindCompanion({ ...source, effects: fixed }, buffData))
    }
    return buffs
}

export async function prepareCompanion(member, scene, artifactConfig, signal) {
    const { fields, effects } = companionEffects(member, scene)
    const initial = {}
    let rollValues = []
    if (fields.length && member.preset && member.gear.length === 5) {
        const character = characterForScene(member.character, scene)
        const weapon = simpleWeapon(member.weapon, member.name, scene)
        const artifacts = simulatedGear(member.gear, member.override)
        const buffs = sourceBuffs(member, scene)
        const input = nativeInput({ character, weapon, artifacts, buffs,
            artifact_config: simpleArtifactConfig(artifactConfig, member.name, scene) })
        const readPanel = async profile => {
            const panel = await nativeRequest({ operation: 'panel', input: profile }, { signal })
            return Object.fromEntries(fields.map(key => [key,
                key === 'elemental_mastery' ? panel.elemental_mastery_convertible : key === 'critical' ? panel.critical * 100 : panel[key]]))
        }
        if (weapon.name === 'TheWidsith' && fields.some(key => ['elemental_mastery', 'atk'].includes(key))) {
            rollValues = await Promise.all(weaponOutcomes(weapon).map(params =>
                readPanel(dslGeneratorInput(input, { weapon: params, buffs: input.buffs }))))
            for (const key of fields) initial[key] = rollValues.reduce((sum, row) => sum + row[key], 0) / rollValues.length
        } else Object.assign(initial, await readPanel(input))
    }
    return { ...member, fields, effects, initial, values: { ...initial }, rollValues }
}

export async function simpleInput(scene, team, metadata, enemy, artifactConfig, setMode, signal) {
    const { character } = scene
    const weapon = simpleWeapon(scene.weapon, character.name, scene)
    const recipient = { character, weapon, ...simpleObjective(scene, weapon, team, metadata) }
    signal?.throwIfAborted()
    return { ...recipient, team_effects: { recipient_on_field: scene.onField }, enemy, artifact_config: simpleArtifactConfig(artifactConfig, character.name, scene), algorithm: 'AStar',
        requireFullBuild: true, constraint: { set_mode: setMode, recharge_min: 1 } }
}
