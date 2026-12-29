import type {IBuff, IPreset} from '@/types/preset'

function buff(name: string, params?: Record<string, number | string | boolean>): IBuff {
    return {name, lock: false, config: params ? {[name]: params} : 'NoConfig'}
}

export const developmentPreset: IPreset = {
    name: '',
    character: {
        name: 'Anastasya', level: 90, ascend: false, constellation: 6,
        skill1: 12, skill2: 12, skill3: 12,
        params: {Anastasya: {protection: 2, radiance: 1, cryo_honors: 3, non_cryo_honors: 0, burst_active: true}},
    },
    weapon: {name: 'Silverdawn', level: 90, ascend: false, refine: 1, params: {Silverdawn: {silverdawn: false}}},
    targetFunction: {name: 'AnastasyaDefault', params: 'NoConfig', use_dsl: false},
    skill: {index: 14, config: 'NoConfig'},
    buffs: [
        buff('ResonancePolestarField', {stacks: 8}),
        buff('SucroseTalent2', {em: 700}),
        buff('SucroseTalent1'),
        buff('OdetteTalent1', {atk: 2000, radiance_mode: 1}),
        buff('OdetteMarvelousSplendor', {stacks: 6}),
        buff('OdetteC2MarvelousSplendor', {stacks: 6}),
        buff('OdetteC2SoloDance', {radiance_mode: 1}),
        buff('AlyoshaHunterPrecision', {
            skill_level: 13, stacks: 2, stellar_conduct: true,
            c6: true, effect_active: true, recipient_on_field: true,
        }),
        buff('ThrillingTalesOfDragonSlayers', {refine: 5, ratio: 1}),
        buff('HeartOfTheFurnace4', {rate: 1}),
        buff('TenacityOfTheMillelith4'),
        buff('ViridescentVenerer4', {element: 'Electro'}),
        buff('ResonanceCryo2', {rate: 1}),
    ],
}
