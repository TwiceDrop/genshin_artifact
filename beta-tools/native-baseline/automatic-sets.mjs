// Run with KUUTAR_NATIVE_BIN pointing to the local kuutar_core CLI.
// Independent solo expectations, including the automatic uptime assumptions.
import assert from 'node:assert/strict'
import {isDeepStrictEqual} from 'node:util'
import {nativeBatch} from '../native-stream.mjs'
import characters from '../../src/assets/_gen_character.js'
import sets from '../../src/assets/_gen_artifact.js'
import {singleSearchArtifactConfig} from '../../src/algorithms/single-artifact-effects.mjs'

const bin = process.env.KUUTAR_NATIVE_BIN
assert.ok(bin, 'Set KUUTAR_NATIVE_BIN')
const names = Object.keys(characters)
const catalog = Object.values(sets).map(s => s.name2)
const defaults = fields => Object.fromEntries(fields.map(f => [f.name, f.default]))
const config = Object.fromEntries(Object.values(sets).filter(s => s.config2.length + s.config4.length)
    .map(s => ['config' + s.name2.replace(/[A-Z]/g, c => '_' + c.toLowerCase()), defaults([...s.config2, ...s.config4])]))
const weapon = {Sword:'DullBlade', Claymore:'WasterGreatsword', Polearm:'BeginnersProtector', Bow:'HuntersBow', Catalyst:'ApprenticesNotes'}
const gear = ['Flower','Feather','Sand','Goblet','Head'].map((slot, i) => ({
    id:i+1, slot, star:5, level:20, main_stat:[['HPFixed',4780],['ATKFixed',311]][i] ?? ['ATKPercentage',0.466], sub_stats:[],
}))
function input(name, artifact_config) {
    const c = characters[name]
    return {character:{name, level:90, ascend:false, constellation:0, skill1:9, skill2:9, skill3:9,
        params:c.config.length ? {[name]:defaults(c.config)} : 'NoConfig'},
        weapon:{name:weapon[c.weapon], level:90, ascend:false, refine:1, params:'NoConfig'}, buffs:[], artifact_config}
}

const group = list => new Set(list.split(' '))
const night = group('AetherPyro LuminePyro Kachina Mualani Kinich Xilonen Chasca Ororon Citlali Mavuika Iansan Varesa Ifa')
const magic = group('Albedo Durin Fischl Klee Lohen Mona Nicole Prune Razor Sucrose Varka Venti')
const lunar = group('Aino Columbina Flins Illuga Ineffa Jahoda Lauma Linnea Nefer Zibai')
const direct = group('AetherCryo LumineCryo Cyno Wriothesley Qiqi YaeMiko YumemizukiMizuki Sandrone Odette Mitya Vesna Anastasya Danica')
const husk = group('Albedo AratakiItto Chiori Gorou Illuga Kachina Linnea Noelle Xilonen Yunjin Zibai')
const pairs = {}
function pair(list, stats) {
    for (const set of list.split(' ')) pairs[set] = stats
}
pair('BraveHeart EchoesOfAnOffering GladiatorsFinale ResolutionOfSojourner ShimenawasReminiscence VermillionHereafter NighttimeWhispersInTheEchoingWoods FragmentOfHarmonicWhimsy UnfinishedReverie ADayCarvedFromRisingWinds DisenchantmentInDeepShadow ScarletProof HeartOfTheFurnace EpochalAdvent', {ATKPercentage:0.18})
pair('TenacityOfTheMillelith VourukashasGlow', {HPPercentage:0.2})
pair('DefendersWill HuskOfOpulentDreams', {DEFPercentage:0.30})
pair('Berserker', {CriticalRate:0.12})
pair('Instructor GildedDreams FlowerOfParadiseLost RealmMirrorNight WanderersTroupe AubadeOfMorningstarAndMoon', {ElementalMastery:80})
pair('Scholar TheExile EmblemOfSeveredFate SpinMoonSerenade HeavensGift EmpyreanSojourn', {Recharge:0.2})
pair('Adventurer', {HPFixed:1000})
pair('LuckyDog', {DEFFixed:100})
pair('RetracingBolide', {ShieldStrength:0.35})
pair('MaidenBeloved OceanHuedClam SongOfDaysPast', {HealingBonus:0.15})
pair('BloodstainedChivalry PaleFlame', {PhysicalBonus:0.25})
pair('BlizzardStrayer FinaleOfTheDeepGalleries', {CryoBonus:0.15})
pair('DesertPavilionChronicle ViridescentVenerer', {AnemoBonus:0.15})
pair('HeartOfDepth NymphsDream', {HydroBonus:0.15})
pair('DeepwoodMemories', {DendroBonus:0.15})
pair('CrimsonWitchOfFlames', {PyroBonus:0.15})
pair('ArchaicPetra', {GeoBonus:0.15})
pair('ThunderingFury', {ElectroBonus:0.15})
pair('NoblesseOblige', {BonusElementalBurst:0.2})
pair('GoldenTroupe Gambler', {BonusElementalSkill:0.2})
pair('LongNightsOath', {BonusPlungingAttack:0.25})
pair('MartialArtist MarechausseeHunter', {BonusNormalAttack:0.15, BonusChargedAttack:0.15})
// No outgoing stats on the single-character panel for these pairs.
pair('Lavawalker Thundersoother TinyMiracle TravelingDoctor ScrollOfTheHeroOfCinderCity PrayersForDestiny PrayersForIllumination PrayersForWisdom PrayersToSpringtime', {})
pairs.ObsidianCodex = name => night.has(name) ? {BonusBase:0.15} : {}
assert.deepEqual(Object.keys(pairs).sort(), [...catalog].sort())

function four(name, recharge) {
    const {element, weapon} = characters[name]
    const melee = ['Polearm','Claymore','Sword'].includes(weapon)
    return {
        ArchaicPetra: element === 'Geo' && {ElectroBonus:0.35},
        BlizzardStrayer: name === 'KamisatoAyaka' && {CriticalAttacking:0.4},
        CrimsonWitchOfFlames:{PyroBonus:0.1125, EnhanceVaporize:0.15, EnhanceMelt:0.15, EnhanceOverload:0.4, EnhanceBurning:0.4, EnhanceBurgeon:0.4},
        DeepwoodMemories: element === 'Dendro' && {ResMinusDendro:0.30},
        EchoesOfAnOffering:{ATKRatioNormalAttack:0.3537298635131502},
        EmblemOfSeveredFate:{BonusElementalBurst:Math.min(0.75, recharge/4)},
        FlowerOfParadiseLost:{EnhanceBloom:0.8, EnhanceBurgeon:0.8, EnhanceHyperbloom:0.8, EnhanceMoonbloom:0.2},
        DesertPavilionChronicle:{BonusNormalAttack:0.4, BonusChargedAttack:0.4, BonusPlungingAttack:0.4},
        GladiatorsFinale: melee && {BonusNormalAttack:0.35},
        GoldenTroupe:{BonusElementalSkill:['Fischl','YaeMiko','Furina'].includes(name) ? 0.5 : 0.25},
        HeartOfDepth:{BonusNormalAttack:0.30, BonusChargedAttack:0.30},
        HuskOfOpulentDreams: husk.has(name) && {DEFPercentage:0.24, GeoBonus:0.24},
        Lavawalker: element === 'Pyro' && {BonusBase:0.35},
        MarechausseeHunter: ['Neuvillette','Wriothesley'].includes(name) && {CriticalRate:0.36},
        NoblesseOblige:{ATKPercentage:0.2},
        NymphsDream:{ATKPercentage:0.25, HydroBonus:0.15},
        PaleFlame: name === 'Eula' && {ATKPercentage:0.18, PhysicalBonus:0.25},
        ResolutionOfSojourner:{CriticalChargedAttack:0.3},
        RealmMirrorNight: lunar.has(name) && {CriticalRate:0.15, EnhanceMoonReaction:0.1},
        ShimenawasReminiscence: name === 'Yoimiya' && {BonusNormalAttack:0.5, BonusChargedAttack:0.5, BonusPlungingAttack:0.5},
        SpinMoonSerenade: lunar.has(name) && {ElementalMastery:60, EnhanceMoonReaction:0.1},
        TenacityOfTheMillelith:{ATKPercentage:0.2, ShieldStrength:0.3},
        ThunderingFury:{EnhanceOverload:0.4, EnhanceElectroCharged:0.4, EnhanceSuperconduct:0.4, EnhanceHyperbloom:0.4, EnhanceAggravate:0.2, EnhanceMoonelectro:0.2},
        Thundersoother: element === 'Electro' && {BonusBase:0.35},
        VermillionHereafter: name === 'Xiao' && {ATKPercentage:0.48},
        ViridescentVenerer:{EnhanceSwirl:0.6, StellarSwirlBonus:0.2, ...(element === 'Anemo' && {ResMinusElectro:0.4})},
        VourukashasGlow:{BonusElementalSkill:0.42, BonusElementalBurst:0.42},
        WanderersTroupe: !melee && {BonusChargedAttack:0.35},
        NighttimeWhispersInTheEchoingWoods: name === 'Navia' && {GeoBonus:0.5},
        FragmentOfHarmonicWhimsy: ['Arlecchino','Clorinde'].includes(name) && {BonusBase:0.54},
        ObsidianCodex: night.has(name) && {CriticalRate:0.40},
        LongNightsOath: ['Varesa','Xiao','Gaming','Xianyun'].includes(name) && {BonusPlungingAttack:0.75},
        FinaleOfTheDeepGalleries: name === 'Skirk' && {BonusNormalAttack:0.6, BonusElementalBurst:0.6},
        AubadeOfMorningstarAndMoon: ['Columbina','Ineffa','Linnea'].includes(name) && {EnhanceMoonReaction:0.2},
        ADayCarvedFromRisingWinds:{ATKPercentage:0.25, ...(magic.has(name) && {CriticalRate:0.2})},
        HeavensGift: magic.has(name) && {[element+'Bonus']:0.2},
        DisenchantmentInDeepShadow:{EnhanceSuperconduct:0.8, EnhanceStellarSuperconduct:0.4},
        HeartOfTheFurnace: direct.has(name) && {ATKPercentage:0.12, StellarSwirlBonus:0.5, EnhanceStellarSuperconduct:0.5},
        EpochalAdvent:{CriticalCryo:0.2, ...(element === 'Cryo' && {StellarConductCritRate:0.2, StellarSwirlCritRate:0.2})},
        EmpyreanSojourn:{BonusElementalSkill:0.25, BonusElementalBurst:0.25},
    }
}

const failures = []
function check(condition, message) {
    if (!condition) failures.push(message)
}
function compare(events, expected, label) {
    const sum = {}
    for (const {stat,amount} of events) sum[stat] = (sum[stat] ?? 0) + amount
    for (const stat of new Set([...Object.keys(sum), ...Object.keys(expected)])) {
        check(Math.abs((sum[stat] ?? 0) - (expected[stat] ?? 0)) < 1e-9,
            label+' '+stat+' expected '+expected[stat]+' got '+sum[stat])
    }
}
const parties = [[], ['Anastasya'], ['Vesna','Qiqi'], ['Mitya','Lisa'], ['Qiqi','Lisa'],
    ['Mona','Fischl'], ['Furina','Ineffa','Linnea'], ['Amber','Nahida','Amber']]
const conduct = group('AetherCryo LumineCryo Mitya Odette Sandrone Danica Anastasya')
const swirl = group('AetherCryo LumineCryo Vesna Odette Sandrone Anastasya')
const solo = {}
let contexts = 0
for (const name of names) {
    const requests = [...names.map(source => [source]), ...parties].map(owners => ({
        operation:'support', character:name, artifact_effect_mode:'auto', artifact_config:config, sources:[],
        buffs:owners.map(source_character => ({name:'ATKPercentage', source_character})),
    }))
    const results = nativeBatch(bin, requests)
    for (const [i, {buffs}] of requests.entries()) {
        const result = results[i]
        assert.ok(!result.error, name+' '+JSON.stringify(result.error))
        const native = result.effectiveArtifactConfig
        const js = singleSearchArtifactConfig(config, name, buffs)
        const allies = [...new Set(buffs.map(b=>b.source_character))].filter(ally=>ally!==name)
        const party = [name, ...allies]
        const label = party.join('+')
        const own = characters[name].element
        const elements = party.map(n=>characters[n].element)
        const wind = own === 'Anemo' && elements.includes('Cryo') && party.some(n=>swirl.has(n))
        const ice = ['Electro','Cryo'].includes(own) && elements.includes('Electro') && elements.includes('Cryo')
        const furnace = direct.has(name) || wind || (ice && party.some(n=>conduct.has(n)))
        const moon = Math.min(2, party.filter(n=>lunar.has(n)).length)
        check(isDeepStrictEqual(js, native), label+' JS/native mismatch')
        check(native.config_heart_of_the_furnace.rate === Number(furnace), label+' Furnace')
        check(native.config_scarlet_proof.rate === Number(wind), label+' Scarlet')
        check(!wind || native.config_viridescent_venerer.element === 'Cryo', label+' Swirl')
        check(native.config_disenchantment_in_deep_shadow.rate === Number(ice), label+' Superconduct')
        check(native.config_heavens_gift.is_secret_arts === (magic.has(name) && allies.some(n=>magic.has(n))), label+' Hexerei')
        check(native.config_spin_moon_serenade.moon_state === moon && native.config_realm_mirror_night.moon_state === moon, label+' Moonsign')
        const same = elements.filter(e=>e===own).length - 1
        check(isDeepStrictEqual(native.config_gilded_dreams, {same_count:same,diff_count:allies.length-same,rate:Number(allies.length>0)}),label+' Gilded')
        if (!buffs.length) solo[name] = native
        contexts++
    }
}

let panels = 0
for (const name of names) {
    const base = input(name, solo[name])
    const rows = catalog.flatMap(set_name => [1,2,3,4,5].map(n => ({
        operation:'panel',input:{...base,artifacts:gear.slice(0,n).map(item=>({...item,set_name}))},
    })))
    const results = nativeBatch(bin, rows)
    for (const [i,{input:{artifacts}}] of rows.entries()) {
        const {set_name:set} = artifacts[0]
        const n = artifacts.length
        const result = results[i]
        if (result.error) {
            check(false,name+' '+set+' '+JSON.stringify(result.error))
            continue
        }
        const expected = {}
        if (n >= 2) Object.assign(expected, typeof pairs[set] === 'function' ? pairs[set](name) : pairs[set])
        if (n >= 4) for (const [key, amount] of Object.entries(four(name,result.recharge)[set] || {})) {
            expected[key] = (expected[key] ?? 0) + amount
        }
        compare(result.sources.filter(x=>x.source===set),expected,name+' '+set+' '+n)
        panels++
    }
}
// Compare the actual source totals, including the wearer's pair and any
// personal part of the four-piece effect. No real inventory is needed.
const overlaps = [
    ['NoblesseOblige',{rate:1},{},{BonusElementalBurst:0.2, ATKPercentage:0.2}],
    ['TenacityOfTheMillelith',{rate:1},{},{HPPercentage:0.2, ATKPercentage:0.2, ShieldStrength:0.3}],
    ['Instructor',{rate:1},{},{ElementalMastery:200}],
    ['ArchaicPetra',{element:'Cryo',rate:1},{element:'Cryo'},{GeoBonus:0.15,CryoBonus:0.35}],
    ['ViridescentVenerer',{element:'Hydro',rate:1},{element:'Hydro'},
        {AnemoBonus:0.15, EnhanceSwirl:0.6, StellarSwirlBonus:0.2, ResMinusHydro:0.4}],
    ['ViridescentVenerer',{element:'Cryo',rate:1},{element:'Hydro'},
        {AnemoBonus:0.15, EnhanceSwirl:0.6, StellarSwirlBonus:0.2, ResMinusHydro:0.4, ResMinusCryo:0.4}],
    ['DeepwoodMemories',{rate:0.5},{rate:1},{DendroBonus:0.15,ResMinusDendro:0.3}],
    ['DeepwoodMemories',{rate:1},{rate:0.25},{DendroBonus:0.15,ResMinusDendro:0.3}],
    ['HeartOfTheFurnace',{rate:1},{rate:1},{ATKPercentage:0.30, StellarSwirlBonus:0.5, EnhanceStellarSuperconduct:0.5}],
    ['SongOfDaysPast',{rate:1,regeneration:9000},{rate:1,regeneration:8000},{HealingBonus:0.15,ExtraDmgBase:1200}],
    ['SongOfDaysPast',{rate:1,regeneration:3000},{rate:1,regeneration:2000},{HealingBonus:0.15,ExtraDmgBase:400}],
    ['ScrollOfTheHeroOfCinderCity',{elements:['Cryo','Electro'],rate1:1,rate2:1},
        {elements:['Hydro','Cryo'],rate1:1,rate2:0},{HydroBonus:0.12,CryoBonus:0.4,ElectroBonus:0.4}],
    ['HeavensGift',{is_completed_witch_homework:true,is_secret_arts:true,rate:1},
        {elements1:['Cryo'],elements2:[],is_secret_arts:false,rate:1},{Recharge:0.2,CryoBonus:0.4}],
]
const overlapResults = nativeBatch(bin,overlaps.map(([set,own,donor])=>{
    const key = 'config' + set.replace(/[A-Z]/g, c => '_' + c.toLowerCase())
    const wearer = input('Kaeya', {[key]:own})
    const buff = {name:set+'4',config:{[set+'4']:donor},source:'teammate'}
    wearer.buffs = set === 'SongOfDaysPast' ? [buff] : [buff, buff]
    wearer.artifacts = gear.slice(0,4).map(item=>({...item,set_name:set}))
    return {operation:'panel',input:wearer}
}))
for (const [i, [set,,,expected]] of overlaps.entries()) {
    const result = overlapResults[i]
    assert.ok(!result.error, set+' '+JSON.stringify(result.error))
    compare(result.sources.filter(row=>[set,'teammate'].includes(row.source)),expected,set+' overlap')
}
console.log({overlaps:overlaps.length,characters:names.length,sets:catalog.length,support:contexts,panels,failures:failures.length})
if (failures.length) {
    console.error(failures.slice(0,12))
    console.error([...new Set(failures.map(v=>v.split(' ')[1]))].slice(0,40))
    process.exitCode = 1
}
