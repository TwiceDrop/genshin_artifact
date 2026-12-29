import characters from '../assets/_gen_character.js'
import { moonLevelFor } from '../../beta-data/moonsign.mjs'
import { swirlElements } from './simple-party.mjs'
import { unlockedAt } from './simple-hits.mjs'

const fontaine = new Set(['Freminet', 'Lynette', 'Lyney', 'Neuvillette', 'Wriothesley', 'Furina',
    'Charlotte', 'Navia', 'Chevreuse', 'Clorinde', 'Sigewinne', 'Emilie', 'Escoffier'])
export function fanfare(c) { return c >= 1 ? 400 : 300 }

export function rescueEssentials(character) {
    if (!unlockedAt(character, 20)) return 0
    // Opening skill grants 80 Nightsoul. C2 adds four points per point above 60.
    return character.constellation >= 2 ? 160 : 80
}

export function illugaPartyCount(elements) {
    return Math.min(3, elements.filter(e => e === 'Hydro' || e === 'Geo').length)
}

export function characterForScene(source, scene, skill = {}) {
    const { name, constellation: c } = source
    const { party, elements, magic, moon, stellar, stellarSwirl, aura } = scene
    const fields = characters[name].config
    const p = Object.fromEntries(fields.map(field => [field.name, field.default]))
    const has = el => elements.includes(el)
    const count = (...types) => elements.filter(e => types.includes(e)).length
    const converted = count(...swirlElements)
    const varieties = new Set(elements.filter(e => swirlElements.includes(e))).size
    const iceWater = has('Hydro') && has('Cryo')
    const radiance = stellar ? 1 : stellarSwirl ? 2 : 0
    const full = moon === 2
    const a1 = unlockedAt(source, 20)
    const a4 = unlockedAt(source, 60)
    if ('stellar_conduct_state' in p) p.stellar_conduct_state = stellar
    if ('full_moon' in p) p.full_moon = full
    if ('magus' in p) p.magus = magic
    if ('radiance_mode' in p) p.radiance_mode = radiance
    switch (name) {
        case 'AetherPyro': case 'LuminePyro':
            p.nightsoul_state = p.after_q = true
            break
        case 'AetherDendro': case 'LumineDendro':
            p.p1_stacks = a1 ? 10 : 0
            p.burst_transform = has('Hydro') ? 1 : has('Electro') ? 2 : 0
            break
        case 'AetherGeo': case 'LumineGeo': p.c1_active = c >= 1; break
        case 'AetherElectro': case 'LumineElectro': p.c2_active = c >= 2; break
        case 'AetherCryo': case 'LumineCryo': p.c2_em_state = radiance ? 2 : 1; break
        case 'Yelan': p.team_element_count = new Set(elements).size; break
        case 'Amber': p.c6_active = c >= 6; break
        case 'Albedo':
            p.isotoma_team_rate = Number(magic)
            p.c6_rate = Number(scene.shield && converted > 0)
            break
        case 'Alhaitham': Object.assign(p, { c2_stack: 4, c4_stack: 3, c6_rate: 1 }); break
        case 'Arlecchino': skill.bond_of_life = 0.65; break
        case 'Clorinde':
            skill.bond_of_life = 1
            Object.assign(p, { talent1_stack: has('Hydro') || has('Dendro') || has('Cryo') || has('Pyro') ? 3 : 0,
                talent2_stack: 2, c6_rate: 1 })
            break
        case 'Eula': skill.lightfall_stack = c >= 6 ? 20 : 10; break
        case 'Candace': p.c2_rate = Number(c >= 2); break
        case 'Charlotte': {
            const n = party.filter(id => id !== name && fontaine.has(id)).length
            Object.assign(p, { talent2_fontaine_count: n, talent2_non_fontaine_count: party.length - 1 - n, c2_count: 1 })
            break
        }
        case 'Chasca': p.element_count = skill.element_count = varieties; p.c6_rate = skill.c6_rate = Number(c >= 6); break
        case 'Chevreuse':
            p.talent1_rate = Number(a1 && has('Electro') && elements.every(e => e === 'Pyro' || e === 'Electro'))
            p.talent2_rate = Number(a4 && has('Electro'))
            p.c6_stack = Number(c >= 6)
            break
        case 'Chiori': p.talent2 = party.some(id => ['Zhongli', 'Albedo', 'Ningguang', 'AetherGeo', 'LumineGeo', 'Kachina'].includes(id)); break
        case 'Citlali': p.talent1_rate = Number(iceWater || has('Pyro')); p.c6_stack = c >= 6 ? 40 : 0; break
        case 'Cyno': p.c2_stack = 5; p.c2_stellar_stack = stellar ? 5 : 0; break
        case 'Durin': p.magical_mystery = magic; p.c2_active = c >= 2 && varieties > 1; p.c6_active = c >= 6; break
        case 'Emilie': skill.enemy_burn = has('Pyro'); skill.c2_res_minus = c >= 2; break
        case 'Escoffier': p.hydro_cryo_count = count('Cryo', 'Hydro'); p.after_burst = true; break
        case 'Fischl':
            p.overload_rate = Number(has('Pyro'))
            p.electro_charged_rate = Number(has('Hydro'))
            p.coordinated_attack_rate = Number(c >= 6)
            break
        case 'Freminet':
            if (has('Hydro') || has('Electro')) { p.c4_stack = 2; p.c6_stack = 3 }
            skill.talent2_rate = Number(has('Hydro'))
            break
        case 'Furina':
            p.q_enable = true
            p.q_fanfare = fanfare(c)
            skill.hp_above50_count = party.filter(id => id !== 'HuTao').length
            break
        case 'Gaming': skill.pyro = true; break
        case 'Ganyu': p.talent2_rate = Number(a4); break
        case 'KukiShinobu': p.hp_le_50 = false; break
        case 'Klee': skill.magus_medal = magic ? 3 : 0; break
        case 'Iansan': case 'Kachina': p.talent1_rate = Number(a1); break
        case 'Lynette': p.talent1_count = new Set(elements).size; p.talent1_rate = 1; p.talent2_rate = Number(converted > 0); break
        case 'Lyney':
            p.c2_stack = 3; p.c4_rate = 1
            skill.under_pyro = aura.includes('Pyro')
            skill.pyro_count = Math.min(3, count('Pyro'))
            break
        case 'Odette': p.marvelous_splendor_stacks = 0; p.solo_dance_double = false; break
        case 'Mona': skill.c6_omen = c >= 6; break
        case 'Nahida':
            p.c4_e_count = 1
            skill.q_bonus_count = Math.min(2, count('Pyro') + Number(c >= 1))
            skill.q_bonus = skill.q_bonus_count > 0
            if (!skill.q_bonus) skill.q_bonus_count = 1
            break
        case 'Navia': p.talent2_character_count = Math.min(2, converted); skill.shard_count = converted ? 6 : 0; break
        case 'Nilou': p.golden_rate = Number(has('Dendro') && count('Hydro', 'Dendro') === elements.length); break
        case 'Ningguang': p.talent2_rate = Number(a4); break
        case 'Razor': p.c1_rate = 1; p.c4_rate = 1; break
        case 'SangonomiyaKokomi': skill.after_q = false; break
        case 'Sethos': p.c2_stack = 2; break
        case 'Skirk':
            p.death_crossing_stacks = a4 ? count('Hydro', 'Cryo') - 1 : 0
            p.team_has_hydro_cryo = iceWater && count('Hydro', 'Cryo') === elements.length
            p.c2_atk_bonus = c >= 2
            break
        case 'Tighnari': p.talent1_ratio = Number(a1); p.c2_ratio = Number(c >= 2); break
        case 'Varka': p.swirl_stacks = converted ? 4 : 0; p.c4_bonus = c >= 4; break
        case 'Varesa': p.passion = true; p.talent1_rate = 1; p.talent2_stack = 2; break
        case 'Venti': p.song_of_time_rate = Number(magic); p.c6_crit_dmg = magic && c >= 6; break
        case 'Wanderer': p.e_pyro = has('Pyro'); p.e_cryo = has('Cryo'); skill.e_hydro = has('Hydro'); break
        case 'Xianyun': p.talent1_stack = 1; break
        case 'Xilonen':
            for (const type of swirlElements) p['sampler_' + type.toLowerCase()] = has(type)
            p.sampler_geo = converted < 3
            p.talent1_rate = Number(a1); p.talent2_rate = Number(a4)
            break
        case 'Xinyan': skill.shield_rate = 1; break
        case 'YaeMiko':
            // Before Revelation, keep the C2 skill tier but withhold the native EM bonus.
            p.sakura_level = c < 2 ? 3 : stellar && source.level < 70 ? 0 : 4
            break
        case 'Yaoyao': p.c4_rate = Number(c >= 4); break
        case 'Ineffa': p.moonelectro_relay_active = has('Hydro'); break
        case 'Lauma':
            p.grass_count = skill.grass_count = has('Hydro') ? 3 : 1
            p.talent2_mode = moon
            p.pale_hymn_active = has('Hydro')
            break
        case 'Nefer': p.veil_stacks = has('Hydro') ? (c >= 2 ? 5 : 3) : 0; p.c4_shadow_dance_active = c >= 4; break
        case 'Ifa': p.rescue_essentials = rescueEssentials(source); break
        case 'Linnea':
            p.c6_full_moon = full
            p.talent2_mode = a1 ? moon : 0
            p.talent3_enabled = a4 && (party[0] === name || !moonLevelFor(party[0], []))
            p.c1_record_mooncrystallize_rate = skill.c1_record_mooncrystallize_rate = 0
            p.c1_record_mega_layers = skill.c1_record_mega_layers = c >= 1 ? 5 : 0
            p.c4_mode = has('Hydro') ? (scene.party[0] === name ? 2 : 1) : 0
            break
        case 'Illuga':
            p.q_buff_active = party[0] === name
            p.p2_buff_active = false
            p.team_hydro_geo_count = illugaPartyCount(elements)
            break
        case 'Zibai': p.other_geo = count('Geo') - 1; p.hydro = count('Hydro'); break
        case 'Columbina':
            p.gravity_type = has('Electro') ? 1 : has('Dendro') ? 2 : has('Geo') ? 3 : 0
            p.has_verdant_dew = has('Dendro')
            p.p2_stacks = p.gravity_type ? 3 : 0
            p.c2_active = c >= 2 && !!p.gravity_type; p.c6_active = c >= 6 && !!p.gravity_type
            break
        case 'Prune': p.arcane_atk_active = magic; p.arcane_swirl_atk_active = magic && converted > 0; break
        case 'Lohen': p.arcane_active = magic; p.vie_count = c >= 1 ? 300 : 100; break
        case 'Nicole': p.magus_arcane_active = magic; p.ascended_blessing_active = a1; break
        case 'Vodyanitsa':
            Object.assign(p, { ordinary_mode: !stellarSwirl, e_active: true, song_active: true, c1_active: c >= 1, c2_active: c >= 2 })
            break
        case 'Alyosha': p.hunter_precision_stacks = c >= 6 ? 2 : 1; break
        case 'Vesna':
            p.radiance = stellarSwirl
            p.anemo_cryo_count = count('Anemo', 'Cryo')
            p.other_count = elements.length - p.anemo_cryo_count
            break
        case 'Mitya': p.polestar = stellar; break
        case 'Valeriy': p.radiance = stellar; p.c2_active = c >= 2; break
        case 'Anastasya':
            p.protection = 1
            p.radiance = radiance
            p.burst_active = true
            p.cryo_honors = Number(a1)
            break
        case 'Danica': p.radiance = stellar; p.form = 1; p.burst_active = true; break
    }
    return { ...source, params: fields.length ? { [name]: p } : 'NoConfig' }
}
