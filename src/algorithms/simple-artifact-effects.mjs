import { partyArtifactConfig, stellarSetTriggers } from './single-artifact-effects.mjs'
import { wearerFacts, scrollConfig, swirlElements } from './simple-party.mjs'

export function teammateSetEffects(set, wearer, scene, add) {
    const { element, sustained, canReact, scroll, magus } = wearer
    const hit = scene.element
    switch (set) {
        case 'ViridescentVenerer':
            if (element === 'Anemo' && swirlElements.includes(hit)) add('ViridescentVenerer4', { element: hit })
            break
        case 'ArchaicPetra':
            if (element === 'Geo' && swirlElements.includes(hit)) add('ArchaicPetra4', { element: hit })
            break
        case 'DeepwoodMemories':
            if (hit === 'Dendro') add('DeepwoodMemories4', { rate: 1 })
            break
        case 'Instructor':
            if (canReact) add('Instructor4')
            break
        case 'TenacityOfTheMillelith':
            if (sustained) add('TenacityOfTheMillelith4')
            break
        case 'NoblesseOblige': add('NoblesseOblige4'); break
        case 'ScrollOfTheHeroOfCinderCity':
            if (scroll.length) add('ScrollOfTheHeroOfCinderCity4', scrollConfig(wearer))
            break
        case 'SpinMoonSerenade':
            if (scene.moon) add('SpinMoonSerenade', { effect_active: true })
            break
        case 'HeavensGift': {
            const extra = scene.magic && scene.onField
            if (magus && (element === hit || extra)) add('HeavensGift4', {
                elements1: [element], elements2: extra ? [hit] : [], is_secret_arts: scene.magic, rate: 1,
            })
            break
        }
        case 'HeartOfTheFurnace':
            if (scene.entry.reaction.startsWith('direct_stellar')
                && stellarSetTriggers(wearer.name, scene.party, new Set(scene.elements)).furnace) {
                add('HeartOfTheFurnace4', { rate: 1 })
            }
            break
        // No six-second healing record in simple mode. Realm Mirror needs
        // the wearer to remain active, so neither grants a support buff.
    }
}

export function simpleArtifactConfig(manual, name, scene) {
    const wearer = wearerFacts(name, scene)
    const { element, others, canReact, front, charged, burst, target, sustained, night } = wearer
    const config = partyArtifactConfig(manual, name, new Set(others))
    const has = type => scene.elements.includes(type)
    const frozen = has('Hydro') && has('Cryo') && !has('Pyro')
    const ice = scene.aura.includes('Cryo') && (frozen || element === 'Cryo' || scene.entry.reaction === 'melt')
    const stacks = name === 'Tartaglia' || charged ? 3 : 2
    const rate = active => ({ rate: Number(active) })
    return {
        ...config,
        config_berserker: rate(name === 'HuTao'),
        config_bloodstained_chivalry: rate(false),
        config_brave_heart: rate(true),
        config_blizzard_strayer: { critical_bonus: ice ? (frozen ? 0.4 : 0.2) : 0 },
        config_crimson_witch_of_flames: { level: name === 'Diluc' ? 3 : 1 },
        config_desert_pavilion_chronicle: rate(charged),
        config_deepwood_memories: rate(true),
        config_flower_of_paradise_lost: { stack: has('Dendro') && has('Hydro') && canReact ? 4 : 0 },
        config_gilded_dreams: { ...config.config_gilded_dreams, ...rate(canReact) },
        config_golden_troupe: rate(!front),
        config_instructor: rate(canReact && (!target || front)),
        config_lavawalker: rate(scene.aura.includes('Pyro')),
        config_thundersoother: rate(scene.aura.includes('Electro')),
        config_marechaussee_hunter: { stack: name === 'HuTao' ? 1 : config.config_marechaussee_hunter.stack },
        config_martial_artist: rate(true),
        config_nymphs_dream: { w1: 0, w2: Number(stacks === 2), w3: Number(stacks === 3), rate: 1 },
        config_retracing_bolide: rate(scene.shield),
        config_shimenawas_reminiscence: rate(charged || wearer.normal || scene.kind === 'plunging'),
        config_tenacity_of_the_millelith: rate(sustained),
        config_vermillion_hereafter: { rate_q: Number(front), stack: name === 'HuTao' ? 1 : name === 'Xiao' ? 4 : 0 },
        config_vourukashas_glow: { stack: 0 },
        config_song_of_days_past: { regeneration: 0, rate: 0 },
        config_scroll_of_the_hero_of_cinder_city: scrollConfig(wearer),
        config_obsidian_codex: { set2_rate: Number(front && night), set4_rate: Number(front && night) },
        config_nighttime_whispers_in_the_echoing_woods: { rate1: Number(element === 'Geo'),
            rate2: Number(element === 'Geo' && canReact) },
        config_finale_of_the_deep_galleries: { rate1: Number(wearer.normal && wearer.zeroEnergy), rate2: Number(burst) },
        config_aubade_of_morningstar_and_moon: { ...config.config_aubade_of_morningstar_and_moon, ...rate(!front) },
    }
}
