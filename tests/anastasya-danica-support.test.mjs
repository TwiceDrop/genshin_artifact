import assert from 'node:assert/strict';
import test from 'node:test';
import {api, sum} from '../beta-tools/runtime.mjs';
import {gear, input, named} from '../beta-tools/preview-7201-fixtures.mjs';
import {singleHitBuffs} from '../beta-data/single-hit-damage.mjs';

const near = (actual, expected) => assert.ok(Math.abs(actual - expected) < 1e-8 * Math.max(1, Math.abs(expected)), `${actual} != ${expected}`);
function effects(name, params, recipient, onField = true) {
    return singleHitBuffs([named(name, params)], {name: recipient}, onField).values;
}

test('未挽的悼亡只将正层数辉域的星超导系数提高一档', () => {
    const talent = named('AnastasyaA4', {});
    const field = stacks => named('ResonancePolestarField', {stacks});
    const coefficient = x => sum(api.CalculatorInterface.get_damage_analysis(x,null).stellar_detail.base_multiplier);
    const queen = input('Anastasya');
    queen.character.params.Anastasya = {protection:1, radiance:1};
    queen.weapon.name = 'HuntersBow';
    queen.skill.index = 13;
    const maid = input('Danica');
    maid.character.params.Danica = {form:2};
    maid.weapon.name = 'WasterGreatsword';
    maid.skill.index = 11;
    for (const [stacks, expected, elementBonus] of [[0,1,.20],[1,1.50,.29],[2,1.55,.30],[8,1.85,.36],[11,2,.39],[12,2,.40]]) {
        queen.buffs = [field(stacks)];
        maid.buffs = [field(stacks), talent];
        near(coefficient(queen),expected);
        near(coefficient(maid),expected);
        const {values} = singleHitBuffs(maid.buffs, maid.character);
        near(values.BonusCryo,elementBonus);
        near(values.BonusElectro,elementBonus);
    }
    maid.buffs = [{...field(8),lock:true},talent];
    near(coefficient(maid),1);
    maid.buffs = [field(8),{...talent,lock:true}];
    near(coefficient(maid),1.8);
    queen.buffs = [field(8),talent];
    queen.character.level = 60;
    near(coefficient(queen),1.8);
    queen.character.ascend = true;
    near(coefficient(queen),1.85);
});

test('队友来源、加护、形态和命座只影响适用的乘区', () => {
    const shares = {honors: 1.5, c1: true, c4: true};
    near(effects('AnastasyaHonors', shares, 'Kaeya').ATKPercentage, .2925);
    const electro = effects('AnastasyaHonors', shares, 'Danica');
    near(electro.ElementalMastery, 117);
    near(electro.CriticalDamageBase, .234);
    assert.deepEqual(effects('AnastasyaHonors', shares, 'Anastasya'), {});
    for (const protection of [0, 1, 2]) {
        const c2 = effects('AnastasyaC2', {protection}, 'Mitya');
        near(c2.StellarConductCritDamage ?? 0, protection === 1 ? .5 : 0);
        near(c2.StellarSwirlElevation, .05);
        near(effects('AnastasyaC6', {protection}, 'Mitya').StellarConductElevation ?? 0, protection === 1 ? .1 : 0);
    }
    near(effects('AnastasyaBlessing', {atk: 5000}, 'Danica').StellarSwirlBaseBonus, .14);
    near(effects('AnastasyaMercyBurst', {q_level: 13}, 'Danica').EnhanceStellarSuperconduct, .354);
    near(effects('DanicaBlessing', {atk: 1000}, 'Anastasya').StellarConductBaseBonus, .07);
    assert.deepEqual(effects('DanicaAnchor', {radiance:false}, 'Kaeya'), {ResMinusElectro:.15});
    near(effects('DanicaAnchor', {radiance:true}, 'Kaeya').ResMinusCryo, .3);
    near(effects('DanicaGuardBurst', {atk:5000, q_level:13, c1:true}, 'Amber').ATKFromSecondaryConversion, 944);
    for(const ode of [0,1,10]) near(effects('DanicaOde', {atk:2500,ode}, 'Anastasya').StellarConductFlat ?? 0, ode ? 2000 : 0);
    const c6 = {form:1,anchor:true,atk:5000};
    near(effects('DanicaC6', c6, 'Kaeya').EnhanceStellarSuperconduct, .4);
    assert.deepEqual(effects('DanicaC6', c6, 'Kaeya', false), {StellarConductElevation:.15});
    assert.deepEqual(effects('DanicaC6', {...c6,form:2,anchor:false}, 'Kaeya'), {});
    const swirl = singleHitBuffs([named('AnastasyaA4',{}), named('StellarSwirlDamageMultiplier',{p:150})], {name:'Vesna'}).values;
    near(1 + swirl.StellarSwirlIndependentBaseMultiplier, 1.65);
});

test('公开入口使用相同队友效果，祝歌只给本次星超导定额', () => {
    const x = input('Anastasya');
    x.character.params.Anastasya = {protection:1, radiance:1};
    x.weapon = {name:'HuntersBow', level:1, ascend:false, refine:1, params:'NoConfig'};
    x.skill.index = 13;
    x.artifacts = structuredClone(gear);
    const hit = () => api.CalculatorInterface.get_damage_analysis(x,null);
    const panel = () => sum(api.CommonInterface.get_attribute(x).atk);
    const before = hit().direct_stellarconduct.non_critical, atk = panel();
    x.buffs = [named('DanicaOde',{ode:1,atk:2000}), named('DanicaOde',{ode:10,atk:2000})];
    near(hit().direct_stellarconduct.non_critical-before, 1600*.9);
    x.character.params.Anastasya.radiance = 2;
    const swirl = hit().direct_stellarswirl.non_critical;
    x.buffs = [];
    near(hit().direct_stellarswirl.non_critical, swirl);
    x.character.params.Anastasya.radiance = 1;
    x.buffs = [named('DanicaGuardBurst',{atk:3000,c1:false,q_level:10}), named('DanicaOde',{ode:1,atk:2000})];
    near(panel()-atk, 300);
    const expected = hit().direct_stellarconduct.expectation;
    const source = 'dmg hit = Anastasya.CrownFinal\nresult = hit.direct_stellarconduct.e';
    const target = {name:'AnastasyaDefault',params:'NoConfig',use_dsl:true,dsl_source:source};
    const dsl = api.DSLInterface.run(source+'\nprint(result)',x,x.artifacts);
    assert.equal(dsl.is_error,false,dsl.error_msg);
    near(Number(dsl.output.trim().replace(/^MONA: /,'')),expected);
    const rows = api.OptimizeSingleWasm.optimize({...x,target_function:target,algorithm:'Naive',constraint:{set_mode:'Any'},filter:null},x.artifacts);
    near(rows[0].value,expected);
    const gains = api.BonusPerStat.bonus_per_stat({...x,tf:target,artifacts_config:null});
    assert.ok(gains.atk_percentage.some(v=>v>0));
    x.character.name = 'Kaeya';
    x.character.params = 'NoConfig';
    x.weapon.name = 'DullBlade';
    x.skill.index = 0;
    x.buffs = [];
    const legacy = panel();
    x.buffs = [named('DanicaGuardBurst',{atk:3000,q_level:10,c1:true})];
    near(panel()-legacy,600);
});
