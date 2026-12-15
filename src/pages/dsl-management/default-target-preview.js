import { skillRows } from '@/algorithms/dsl-generator.mjs'

const verifiedSegments = {
    AloyDefault: [['Normal11', 'normal']],
    AmberDefault: [['Charged2', 'normal']],
    ClorindeDefault: [['E11', 'normal']],
    DionaDefault: [['QHeal', 'normal']],
    FurinaDefault: [['E2', 'normal']],
    GamingDefault: [['E1', 'normal']],
    IneffaDefault: [['VilkitaDischarge', 'normal'], ['TalentOverclocking', 'direct_moonelectro']],
    KamisatoAyatoDefault: [['ENormal1', 'normal']],
    KujouSaraDamage: [['Q1', 'normal']],
    LinneaDefault: [['EMega', 'direct_mooncrystallize']],
    LisaDefault: [['E1', 'normal']],
    MityaDefault: [['GradientStellar', 'direct_stellarconduct']],
    NeuvilletteDefault: [['Charged2', 'normal']],
    NingguangDefault: [['Charged1', 'normal']],
    NoelleDefault: [['Normal1', 'normal']],
    OroronDefault: [['Passive1', 'normal']],
    RazorDefault: [['Normal1', 'normal']],
    SandroneDefault: [['ChargedRayStellar', 'direct_stellarconduct']],
    SangonomiyaKokomiDefault: [['Normal1', 'normal']],
    SethosDefault: [['Charged3', 'normal']],
    ValeriyDefault: [['Mortar', 'normal']],
    YelanDefault: [['Q2', 'normal']],
    YumemizukiMizukiStellarSwirl: [['TalentStellarSwirl', 'direct_stellarswirl']],
}

const defaults = config => Object.fromEntries(config.map(({ name, default: value }) => [name, value]))

export function defaultTargetPreview(target, role, skillNames) {
    const segments = verifiedSegments[target.name]
    const skills = segments ? skillRows(role, skillNames) : []
    const hits = segments?.map(([token, reaction]) => ({
        text: skills.find(skill => skill.token === token).text,
        reaction,
        count: 1,
    }))
    const params = target.config.length ? { [target.name]: defaults(target.config) } : 'NoConfig'
    return { hits, goal: { name: target.name, params } }
}
