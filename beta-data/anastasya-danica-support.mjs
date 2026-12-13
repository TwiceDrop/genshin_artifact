import {R, E, P, I, V, at, sub, mul, min, eq, not, and, choose} from './rule-dsl.mjs';
import {stellarSwirlMultiplier} from './stellar-swirl-multiplier.mjs';
import {guardBurstRatioByLevel} from './danica-talent-values.mjs';
import {mercyBurstBonusByLevel} from './anastasya-talent-values.mjs';
import {previewDefaults} from './preview-7201-config.mjs';

const teammate = (source, effects, variables) => R(effects, {
    when: not(eq(I('character.name'), source)), variables,
});
const atk = P('atk');
const blessing = min(mul(atk, .00007), .14);
const mercy = eq(P('protection'), 1);
const cryo = eq(I('recipient_element'), 'Cryo');
const qIndex = sub(P('q_level'), 1);
const mercyBonus = at(mercyBurstBonusByLevel, qIndex);
const guardRatio = at(guardBurstRatioByLevel, qIndex);
const front = and(P('recipient_on_field'), not(eq(I('team_effects.recipient_on_field'), false)),
    not(eq(I('team_effects.on_field'), false)), not(eq(I('recipient_on_field'), false)));

function fieldCoefficientBonus(input) {
    const field = input.buffs?.find(b => b.name === 'ResonancePolestarField' && !b.lock && b.config?.ResonancePolestarField?.active !== false);
    let stacks = field?.config?.ResonancePolestarField?.stacks;
    if (!field && input.character.name === 'Mitya') {
        const params = {...previewDefaults.Mitya, ...input.character.params?.Mitya};
        stacks = params.polestar ? params.field_hits : 0;
    }
    // Each adjacent pair of positive rows differs by 0.05. The actual stack count stays intact.
    return stacks > 0 && stacks < 12 ? .05 : 0;
}

export const SNEZHNAYA_SUPPORT_RULES = {
    AnastasyaBlessing: teammate('Anastasya', [E('StellarConductBaseBonus', blessing), E('StellarSwirlBaseBonus', blessing)]),
    AnastasyaHonors: teammate('Anastasya', [
        E('CriticalDamageBase', mul(.12, V('shares'))),
        E('ATKPercentage', mul(.15, V('shares')), and(P('c1'), cryo)),
        E('ElementalMastery', mul(60, V('shares')), and(P('c1'), not(cryo))),
    ], {shares: mul(P('honors'), choose(P('c4'), 1.3, 1))}),
    AnastasyaMercyBurst: teammate('Anastasya', [E('EnhanceStellarSuperconduct', mercyBonus), E('StellarSwirlBonus', mercyBonus)]),
    AnastasyaA4(_params, input) {
        const {name, level, ascend} = input.character;
        const bonus = fieldCoefficientBonus(input);
        if (name === 'Anastasya') {
            // Her native talent already applies the Swirl coefficient.
            const unlocked = level > 60 || (level === 60 && ascend);
            return unlocked && bonus ? {StellarConductBaseMultiplier: bonus} : {};
        }
        // A 1.1 coefficient multiplies the existing main-hit multiplier, before flat damage.
        return {StellarSwirlIndependentBaseMultiplier: .1 * stellarSwirlMultiplier(input),
            ...(bonus ? {StellarConductBaseMultiplier: bonus} : {})};
    },
    AnastasyaC2: teammate('Anastasya', [
        E('StellarConductElevation', .05), E('StellarSwirlElevation', .05),
        E('StellarConductCritDamage', .5, mercy), E('StellarSwirlCritDamage', .5, mercy),
    ]),
    AnastasyaC6: teammate('Anastasya', [E('StellarConductElevation', .1, mercy), E('StellarSwirlElevation', .1, mercy)]),
    DanicaBlessing: teammate('Danica', [E('StellarConductBaseBonus', blessing)]),
    DanicaAnchor: teammate('Danica', [E('ResMinusElectro', choose(P('radiance'), .30, .15)), E('ResMinusCryo', .30, P('radiance'))]),
    DanicaGuardBurst: teammate('Danica', [
        E('ATKFromSecondaryConversion', mul(min(atk, 4000), guardRatio, choose(P('c1'), 2, 1))),
    ]),
    DanicaOde: teammate('Danica', [E('StellarConductFlat', mul(.8, atk), not(eq(P('ode'), 0)))]),
    DanicaC6: teammate('Danica', [
        E('StellarConductElevation', .15, P('anchor')),
        E('EnhanceStellarSuperconduct', min(mul(.0001, atk), .4), and(eq(P('form'), 1), front)),
    ]),
};
