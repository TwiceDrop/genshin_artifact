import weapons from '../assets/_gen_weapon.js'
import characters from '../assets/_gen_character.js'
import { isNightsoul, isMagus } from './single-artifact-effects.mjs'
import { energy, reactsWith, wearerFacts } from './simple-party.mjs'

export { energy }

const liyue = new Set(['HuTao', 'Xiangling', 'Keqing', 'Ganyu', 'Chongyun', 'Yelan', 'Xingqiu', 'Zhongli', 'Shenhe',
    'Baizhu', 'Beidou', 'Gaming', 'Lanyan', 'Ningguang', 'Qiqi', 'Xianyun', 'Xiao', 'Xinyan', 'Yanfei', 'Yaoyao', 'Yunjin'])
const repeatedBurst = new Set(['Xiangling', 'KaedeharaKazuha', 'Xingqiu', 'Yelan', 'Shenhe', 'Layla',
    'Ganyu', 'KamisatoAyaka', 'Kaeya', 'Amber', 'Lisa', 'Sucrose', 'Keqing'])
const rate = active => ({ rate: Number(active) })
const stack = stack => ({ stack })

// Single hits sample each theme independently. The regular rotation weapons
// keep their equal weighting in simple mode, without simulating a timeline.
export function weaponOutcomes(weapon) {
    switch (weapon.name) {
        case 'TheWidsith':
            return [1, 2, 3].map(i => ({ t1_rate: Number(i === 1), t2_rate: Number(i === 2), t3_rate: Number(i === 3) }))
        case 'BeyondTheChrysalis':
            if (!weapon.params.BeyondTheChrysalis.on_field) return []
            return [1, 2, 3].map(i => ({ loyal_rate: i === 1 ? 100 : 0, rebel_rate: i === 2 ? 100 : 0, plenty_rate: i === 3 ? 100 : 0 }))
        case 'ForgedByTheGoldenMelody':
        case 'FadingTwilight':
            return [0, 1, 2].map(state => ({ state }))
        default: return []
    }
}

// Only set conditions here. The native weapon rules still own all magnitudes.
function conditions(id, name, scene, w) {
    const { party, shield, healer, aura, magic, moon, stellar, elements } = scene
    const { element, same, different, canReact, front, night, createsShield, heals, sustained, charged, skill, burst } = w
    const has = type => elements.includes(type)
    const attacking = charged || w.normal
    const hpChanges = name === 'Neuvillette' || name === 'HuTao' || party.includes('Furina')
    const elementalHits = sustained || repeatedBurst.has(name)
    switch (id) {
        case 'Akuoumaru': case 'WavebreakersFin': case 'MouunsMoon':
            return { energy: party.reduce((sum, role) => sum + energy[role], 0) }
        case 'LithicBlade': case 'LithicSpear': return { liyue_count: party.filter(role => liyue.has(role)).length }
        case 'AThousandFloatingDreams': case 'JadeVista': return { same_count: same, diff_count: different }
        case 'TheFirstGreatMagic': return { same_count: Math.min(3, same + 1), diff_count: different }
        case 'SummitShaper': case 'TheUnforged': case 'VortexVanquisher': case 'MemoryOfDust':
            return { stack: 5, shield_rate: Number(shield) }
        case 'BlackcliffLongsword': case 'BlackcliffSlasher': case 'BlackcliffPole':
        case 'BlackcliffAgate': case 'BlackcliffWarbow': return stack(0)
        case 'TheDockhandsAssistant': case 'PortablePowerSaw': case 'ProspectorsDrill': case 'RangeGauge':
            return stack(healer ? 3 : 0)
        case 'TheBell': case 'CalamityOfEshu': return rate(shield)
        case 'TidalShadow': case 'SongOfStillness': return rate(healer)
        case 'FreedomSworn': case 'MissiveWindspear': return rate(canReact)
        case 'WindblumeOde': return rate(true)
        case 'LionsRoar': case 'BloodstainedGreatsword': return rate(aura.includes('Pyro') || aura.includes('Electro'))
        case 'CoolSteel': return rate(aura.includes('Hydro') || aura.includes('Cryo'))
        case 'Rainslasher': case 'MagicGuide': return rate(aura.includes('Hydro') || aura.includes('Electro'))
        case 'DragonsBane': case 'RavenBow': return rate(aura.includes('Hydro') || aura.includes('Pyro'))
        case 'FinaleOfTheDeep': case 'FlowingPurity': return { rate1: 1, rate2: Number(healer) }
        case 'TheAlleyFlash': case 'SkyriderSword': case 'ToukabouShigure': case 'FluteOfEzpitzal':
        case 'FootprintOfTheRainbow': case 'TamayurateiNoOhanashi': case 'OathswornEye':
        case 'RingOfYaxche': case 'EtherlightSpindlelute': return rate(true)
        case 'Emberwell': case 'BladeOfAtonement': case 'EchoesOfTheHeart':
            return { reaction_active: canReact, stellar_active: stellar }
        case 'MistsplitterReforged': return { emblem_level: attacking || name === 'KamisatoAyaka' ? 3 : 2 }
        case 'Azurelight': return { after_skill: true, zero_energy: w.zeroEnergy && name === 'Skirk' }
        case 'LightbearingMoonshard':
            return { extra_active: w.target && scene.entry.reaction === 'direct_mooncrystallize', rate: 1 }
        case 'PrototypeRancour': case 'Whiteblind': case 'SkyriderGreatsword': case 'CompoundBow': return stack(attacking ? 4 : 0)
        case 'IronSting': return stack(2)
        case 'CinnabarSpindle': case 'LightOfFoliarIncision': case 'FleuveCendreFerryman': return rate(skill)
        case 'HarbingerOfDawn': return rate(!hpChanges)
        case 'DarkIronSword': return rate(canReact && has('Electro'))
        case 'HaranGeppakuFutsu': return stack(Math.min(2, party.length - 1))
        case 'CursedBlade': case 'HuntersPath': case 'ScionOfTheBlazingSun': return rate(charged)
        case 'SapwoodBlade': case 'ForestRegalia': case 'Moonpiercer': return rate(w.target && has('Dendro') && canReact)
        case 'KeyOfKhajNisut': return { stack: sustained ? 3 : 1, rate: Number(sustained) }
        case 'WolfFang': return { e_stack: skill ? 1 : 0, q_stack: burst ? (repeatedBurst.has(name) ? 4 : 1) : 0 }
        case 'SplendorOfTranquilWaters': return { stack1: hpChanges ? 3 : 0, stack2: healer || party.includes('Furina') ? 2 : 0 }
        case 'UrakuMisugiri': return rate(has('Geo'))
        case 'Absolution': return stack(['Clorinde', 'Arlecchino'].includes(name) ? 3 : 0)
        case 'AthameArtis': return { rate: Number(burst), magus: magic }
        case 'PeakPatrolSong': return { stack: name === 'Xilonen' ? 2 : 0, rate: Number(name === 'Xilonen') }
        case 'HereticsMoltenBlade': return { movement_rate: 0.5, rate: Number(front) }
        case 'WhitelakeFrostfeather': return stack(sustained ? 3 : 1)
        case 'NewBough': return { stacks: 3, radiance: stellar }
        case 'SilverLight': return { stacks: 1 }
        case 'BeyondTheChrysalis': return { on_field: front }
        case 'MoonweaverDawn': return { max_energy: energy[name] }
        case 'SerenitysCall': return { rate: Number(canReact), full_moon: moon === 2 }
        case 'SerpentSpine': return stack(front ? 5 : 0)
        case 'Quartz': return rate(element === 'Pyro' && canReact)
        case 'BeaconOfTheReedSea': return { rate_atk: 0.5, rate_hp: Number(!shield) }
        case 'MailedFlower': return rate(skill || canReact)
        case 'Verdict': return stack(has('Geo') && shield && skill ? 2 : 0)
        case 'EarthShaker': return rate(has('Pyro') && new Set(elements).size > 1)
        case 'FangOfTheMountainKing': return stack(has('Dendro') && has('Pyro') ? 6 : Number(skill))
        case 'AThousandBlazingSuns': return { rate1: 1, rate2: Number(night) }
        case 'ForgedByTheGoldenMelody': return { counterpoint_active: false }
        case 'MasterKey': case 'SnareHook': return { enable: canReact, moon_state: moon }
        case 'GestOfTheMightyWolf': return { stack: attacking ? 4 : 0, ritual_active: magic }
        case 'FlameForgedInsight': return { uptime: Number(has('Hydro') && has('Electro') && ['Hydro','Electro'].includes(element)) }
        case 'ATeaspoonOfTranscendence': return { atk_active: true, transcend_stacks: attacking ? 3 : 0 }
        case 'TorrentsOfSpring': return { standard_active: element === 'Electro', stellar_hit: stellar }
        case 'EngulfingLightning': return rate(burst)
        case 'PrimordialJadeWingedSpear': return { stack: attacking ? 7 : 0, full_rate: Number(attacking) }
        case 'CalamityQueller': return { stack: 6, backend_rate: Number(!front) }
        case 'StaffOfHoma': return { be50_rate: Number(name === 'HuTao') }
        case 'Deathmatch': return { ge2: false }
        case 'PrototypeStarglitter': return stack(1)
        case 'StaffOfTheScarletSands': return stack(sustained ? 3 : 1)
        case 'BalladOfTheFjords': return { use_effect: new Set(elements).size >= 3 }
        case 'CrimsonMoonsSemblance': return { rate1: Number(charged || name === 'Arlecchino'), rate2: Number(name === 'Arlecchino') }
        case 'LumidouceElegy': return stack(element === 'Dendro' && has('Pyro') ? 2 : 0)
        case 'MountainBracingBolt': return rate(party.length > 1)
        case 'Frostbreath': return { active: canReact && (has('Hydro') || has('Cryo')) }
        case 'FracturedHalo': return { after_skill_burst: true, has_shield: createsShield }
        case 'SymphonistOfScents': return { off_field_rate: Number(!front), sweet_echoes_rate: Number(heals) }
        case 'BloodsoakedRuins': return { after_burst_rate: Number(burst), elegy_active: !!moon && has('Hydro') && has('Electro') }
        case 'SacrificersStaff': return stack(sustained ? 3 : 1)
        case 'ProspectorsShovel': case 'BlackmarrowLantern': return { moon_state: moon }
        case 'DisasterAndRemorse': return { is_secret_arts: magic }
        case 'SongOfTheVigil': return { stellar_active: stellar }
        case 'LostPrayerToTheSacredWinds': return stack(front && attacking ? 4 : 0)
        case 'TheWidsith': return { t1_rate: 0, t2_rate: 0, t3_rate: 0 }
        case 'SolarPearl': return { rate1: Number(skill || burst), rate2: Number(w.normal) }
        case 'MitternachtsWaltz': return { rate1: Number(skill || burst), rate2: 0 }
        case 'VividNotions': {
            const plunge = Number(w.target && scene.kind === 'plunging')
            return { rate1: plunge, rate2: plunge }
        }
        // The first plunge activates the party buff for subsequent hits only.
        case 'CranesEchoingCall': return rate(false)
        // The skill is active, but a first lunar bloom cannot buff itself.
        case 'ReliquaryOfTruth': return { false_secret_active: true, true_moon_active: false }
        case 'MappaMare': return stack(canReact ? 2 : 0)
        case 'DodocoTales': return { rate1: Number(charged), rate2: Number(charged) }
        case 'KagurasVerity': return { stack: name === 'YaeMiko' ? 3 : 1, full_rate: Number(name === 'YaeMiko') }
        case 'EmeraldOrb': return rate(has('Hydro') && canReact)
        case 'FruitOfFulfillment': return stack(canReact ? 5 : 0)
        case 'TulaytullahsRemembrance': return stack(0)
        case 'JadeFallsSplendor': return rate(burst || createsShield)
        case 'SacrificialJade': return rate(!front || !charged)
        case 'BalladOfTheBoundlessBlue': return stack(attacking ? 3 : 0)
        case 'CashflowSupervision': case 'TomeOfTheEternalFlow': return stack(hpChanges ? 3 : 0)
        case 'SurfsUp': return stack(3)
        case 'WaveridingWhirl': return { rate: 1, hydro_count: elements.filter(e => e === 'Hydro').length }
        case 'StarcallersWatch': return { use_buff: createsShield && front }
        case 'SunnyMorningSleepIn': return { rate1: Number(element === 'Anemo' && canReact), rate2: 1, rate3: 1 }
        case 'NightweaversLookingGlass': return { northernmost_runo_active: ['Hydro', 'Dendro'].includes(element),
            crescent_verse_active: !!moon && has('Hydro') && has('Dendro') }
        case 'DawningFrost': return { rate_charged: Number(charged), rate_skill: 1 }
        case 'AngelosHeptades': return { shield_rate: Number(createsShield && front) }
        case 'ClashOfKings': return { active: skill || charged }
        case 'HymnOfTheMaelstrom': return { hp: 0, stacks: heals ? 3 : 0, boosted: false, on_field: front }
        case 'WintersHeavyHeart': return { cryo_count: elements.filter(e => e === 'Cryo').length,
            electro_count: elements.filter(e => e === 'Electro').length, radiance: stellar }
        case 'StarsealedEdict': return { skill_active: true, stacks: canReact ? 3 : 0, radiance: stellar }
        case 'PolarStar': return stack(name === 'Tartaglia' ? 4 : attacking ? 3 : 2)
        case 'ThunderingPulse': return stack(w.normal ? 3 : 2)
        case 'ElegyOfTheEnd': case 'BreezeborneRefrain': return rate(elementalHits)
        case 'AlleyHunter': return stack(front && attacking ? 0 : 10)
        case 'Slingshot': return { is_effect: true, rate: 1 }
        case 'FadingTwilight': return { state: 1 }
        case 'KingsSquire': return rate(front)
        case 'IbisPiercer': return stack(charged ? 2 : 0)
        case 'Cloudforged': return stack(1)
        case 'SilvershowerHeartstrings': return { stack: heals ? 3 : 1, stack3_rate: Number(heals) }
        case 'ChainBreaker': return { count: party.filter(id => isNightsoul(id) || characters[id].element !== element).length }
        case 'FlowerWreathedFeathers': return stack(charged ? 6 : 0)
        case 'AstralVulturesCrimsonPlumage': return { rate: Number(element === 'Anemo' && canReact), different_count: Math.min(2, different) }
        case 'RainbowSerpentsRainBow': return { uptime: Number(!front) }
        case 'DaybreakChronicles': return { rate: 1, magus: magic }
        case 'Silverdawn': return { silverdawn: true }
        case 'GoldenFrostboundOath': return { rate: 1, rate2: Number(!!moon && has('Geo') && has('Hydro')) }
    }
}

export function simpleWeapon(weapon, name, scene) {
    const fields = weapons[weapon.name].configs
    if (!fields?.length) return weapon
    const params = Object.fromEntries(fields.map(field => [field.name, field.default]))
    Object.assign(params, conditions(weapon.name, name, scene, wearerFacts(name, scene)))
    return { ...weapon, params: { [weapon.name]: params } }
}

export function teammateWeaponEffects(name, weapon, wearer, scene, add) {
    const { onField, snapshotAttack, element: hit, moon, stellar, magic, elements } = scene
    const { element, createsShield, canReact, sustained, heals } = wearer
    const id = weapon.name
    const active = onField || snapshotAttack
    const attack = scene.scalesWithAttack
    const give = (config = {}, fields = {}, buff = id) => add(buff, { refine: weapon.refine, ...config }, fields)
    switch (id) {
        case 'FreedomSworn':
            if (canReact) give()
            break
        case 'AthameArtis':
            if (onField && repeatedBurst.has(name)) give({ magus: magic })
            break
        case 'ThrillingTalesOfDragonSlayers':
            if (active) give({ ratio: 1 })
            break
        case 'AThousandFloatingDreams': give(); break
        case 'ElegyOfTheEnd':
            if (sustained || repeatedBurst.has(name)) give()
            break
        case 'HakushinRing':
            // The wearer must trigger a reaction involving both Electro and the recipient's element.
            if (hit === elements[0] && elements.some(other => reactsWith(element, other)
                && (element === 'Electro' || other === 'Electro') && (hit === element || hit === other))) {
                give({ element: hit, ratio: 1 })
            }
            break
        case 'SapwoodBlade': case 'ForestRegalia': case 'Moonpiercer':
            if (elements.includes('Dendro') && ['Dendro', 'Pyro', 'Electro', 'Hydro'].includes(element) && canReact) {
                if (id === 'Moonpiercer') give({ ratio: 1 })
                else give({ rate: 1 }, {}, 'SapwoodBlade')
            }
            break
        case 'XiphosMoonlight':
            give({}, { em: 'elemental_mastery' })
            break
        case 'MakhairaAquamarine': case 'WanderingEvenstar':
            if (attack) give({}, { em: 'elemental_mastery' })
            break
        case 'KeyOfKhajNisut':
            if (sustained) give({}, { hp: 'hp' })
            break
        case 'PeakPatrolSong':
            if (name === 'Xilonen') give({ rate: 1 }, { def: 'def' })
            break
        case 'StarcallersWatch':
            if (createsShield && onField) give({ rate: 1 })
            break
        case 'AngelosHeptades':
            if (createsShield && (onField || magic && isMagus(scene.character.name))) {
                give({ secret_arts_offfield: !onField }, { atk: 'atk' })
            }
            break
        case 'SymphonistOfScents':
            if (heals && attack && active) give({ rate: 1 })
            break
        case 'HymnOfTheMaelstrom':
            if (heals && onField && attack) give({ on_field: true, stacks: 3, boosted: false },
                { hp: 'hp' }, 'VodyanitsaSignature')
            break
        case 'GoldenFrostboundOath':
            if (moon && elements.includes('Geo') && elements.includes('Hydro')) {
                give({ rate: 1, favor_active: true, moondrift_present: true, recipient_is_wielder: false })
            }
            break
        case 'NightweaversLookingGlass':
            if (moon && elements.includes('Dendro') && elements.includes('Hydro')) {
                give({ northernmost_runo_active: ['Hydro', 'Dendro'].includes(element), crescent_verse_active: true })
            }
            break
        case 'FracturedHalo':
            if (createsShield && moon && elements.includes('Electro') && elements.includes('Hydro')) give({ rate: 1, edict_active: true })
            break
        case 'BreezeborneRefrain':
            if (scene.entry.reaction.startsWith('direct_stellar') && (sustained || repeatedBurst.has(name))) {
                give({ rate: 1 }, {}, 'BreezeborneRefrainSupport')
            }
            break
        case 'CranesEchoingCall':
            if (scene.kind === 'plunging' && (name === 'Xianyun' || name === 'Varesa')) give({ rate: 1 })
            break
        case 'TorrentsOfSpring':
            if (stellar && element === 'Electro' && onField) give({ stellar_hit: true }, {}, 'TorrentsOfSpringSupport')
            break
        // No low-HP enemy or support normal-attack chain in this scene.
    }
}
