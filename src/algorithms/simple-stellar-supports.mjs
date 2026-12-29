import { unlockedAt } from './simple-hits.mjs'

const atk = { atk: 'atk' }
const em = { em: 'elemental_mastery' }

export function stellarEffects({ name, character }, scene, add) {
    const { element, onField, stellar, entry, scalesWithAttack } = scene
    const c = character.constellation
    const a1 = unlockedAt(character, 20)
    const a4 = unlockedAt(character, 60)
    const conduct = entry.reaction === 'direct_stellarconduct'
    const swirl = entry.reaction === 'direct_stellarswirl'
    const star = conduct || swirl
    const mode = swirl ? 2 : stellar ? 1 : scene.stellarSwirl ? 2 : 0
    switch (name) {
        case 'AetherCryo': case 'LumineCryo':
            if (star) add(name + 'Talent1', { radiance_mode: mode }, atk)
            if (c >= 2 && onField) add(name + 'C2', { stellar_triggered: mode !== 0 })
            if (c >= 6 && star) add(name + 'C6')
            break
        case 'Qiqi':
            if (star && a4) add('QiqiTalent2StellarConduct')
            if (star && c >= 6 && onField) add('QiqiC6StellarConduct', {}, atk)
            break
        case 'Cyno':
            if (stellar && c >= 1 && onField) add('CynoC1StellarConduct')
            if (conduct && c >= 2 && onField && ['normal', 'charged'].includes(scene.kind)) add('CynoC2StellarConduct')
            break
        case 'Vesna':
            if (swirl) add('VesnaTalent1', {}, atk)
            break
        case 'Sandrone':
            if (star) {
                add('SandroneTalent1', {}, atk)
                if (c >= 1) add('SandroneC1')
            }
            break
        case 'Odette': {
            const stacks = c >= 1 ? 6 : 4
            if (star) {
                add('OdetteTalent1', { radiance_mode: mode }, atk)
                if (a1) add('OdetteMarvelousSplendor', { stacks })
                if (c >= 4) add('OdetteC4SnowSwanDream')
                if (a1 && c >= 6) add('OdetteC6MarvelousSplendor')
            }
            if (a1 && c >= 2 && scalesWithAttack) add('OdetteC2MarvelousSplendor', { stacks })
            if (mode && c >= 2) add('OdetteC2SoloDance', { radiance_mode: mode })
            break
        }
        case 'Mitya':
            if (conduct) add('MityaStellarBlessing', {}, em)
            if (a1) add('MityaA1', { core_mode: 1, beacons: c >= 1 ? 5 : 4,
                ascension: [20, 40, 50, 60, 70, 80].filter(level => unlockedAt(character, level)).length })
            if (c >= 1 && onField) add('MityaC1', { core_mode: 1 })
            if (c >= 2) add('MityaC2', { core_mode: 1, polestar: stellar, recipient_on_field: onField })
            if (c >= 6 && conduct) add('MityaC6')
            break
        case 'Valeriy':
            if (element === 'Electro' && onField && (!stellar || conduct)) {
                add('ValeriyDirective', { ascended: a4, radiance: stellar }, atk)
            }
            if (c >= 2) add('ValeriyC2')
            if (c >= 6 && element === 'Electro') add('ValeriyC6')
            break
        case 'Anastasya': {
            const ice = scene.elements[0] === 'Cryo'
            if (a1) add('AnastasyaHonors', { cryo_honors: Number(ice), non_cryo_honors: Number(!ice) })
            if (star) {
                add('AnastasyaBlessing', {}, atk)
                add('AnastasyaMercyBurst')
                if (a4) add('AnastasyaA4')
                if (c >= 2) add('AnastasyaC2', { protection: 1 })
                if (c >= 6) add('AnastasyaC6', { protection: 1 })
            }
            break
        }
        case 'Danica':
            if (element === 'Electro' || stellar && element === 'Cryo') add('DanicaAnchor', { radiance: stellar })
            if (stellar && scalesWithAttack) add('DanicaGuardBurst', {}, atk)
            if (conduct) {
                add('DanicaBlessing', {}, atk)
                if (c >= 2) add('DanicaOde', { ode: 1 }, atk)
                if (c >= 6) add('DanicaC6', { recipient_on_field: onField, form: 1, anchor: true }, atk)
            }
            break
        case 'YumemizukiMizuki':
            // Dreamdrifter ends on switching out. Only a background hit can coexist.
            if (!onField) {
                if (swirl) {
                    add('YumemizukiMizukiE', {}, em)
                    if (c >= 6) add('YumemizukiMizukiC6')
                }
                if (c >= 2 && ['Pyro', 'Hydro', 'Electro', 'Cryo'].includes(element)) add('YumemizukiMizukiC2', {}, em)
                if (scene.stellarSwirl) add('YumemizukiMizukiEnhancedEM', {}, em)
            }
            break
    }
}
