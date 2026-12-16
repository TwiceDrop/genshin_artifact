import test from 'node:test';
import assert from 'node:assert/strict';
import {readFileSync} from 'node:fs';
import characters from '../src/assets/_gen_character.js';
import buffs from '../src/assets/_gen_buff.js';
import targets from '../src/assets/_gen_tf.js';
import {api,sum} from '../beta-tools/runtime.mjs';
import {input,gear} from '../beta-tools/preview-7201-fixtures.mjs';
import {calculateSingleHit} from '../beta-data/single-hit-damage.mjs';
import {withDanicaFormSettings} from '../beta-data/preview-7201-config.mjs';
import {isAnastasyaHitAvailable} from '../src/utils/anastasya-damage-state.mjs';
import {characterDamageModes} from '../src/utils/character-damage-mode.mjs';

const near=(actual,expected)=>assert.ok(Number.isFinite(actual)&&Math.abs(actual-expected)<1e-8*Math.max(1,Math.abs(expected)),`${actual} != ${expected}`);
const effect=values=>({name:'ExtensionEffect',config:{ExtensionEffect:{label:'合成属性',values}}});
function unit(name,index,params){
    const x=input(name);
    Object.assign(x.character,{skill1:0,skill2:0,skill3:0,params:{[name]:params}});
    x.weapon.name=name==='Anastasya'?'HuntersBow':'WasterGreatsword';
    x.skill.index=index;
    return x;
}
const analyze=x=>api.CalculatorInterface.get_damage_analysis(x,null);

test('角色基础面板与原始成长曲线逐级一致，包括突破前后', () => {
    for (const name of ['Anastasya', 'Danica']) {
        const data = JSON.parse(readFileSync(new URL(`../docs/specs/anastasya-danica/${name.toLowerCase()}.json`, import.meta.url)));
        const x = unit(name, 0, {});
        for (let level = 1; level <= 100; level++) {
            const limits = data.promotions.slice(0, -1).map(p => p.maximum_level);
            for (const ascend of limits.includes(level) ? [false, true] : [false]) {
                Object.assign(x.character, {level, ascend});
                const panel = api.CommonInterface.get_attribute(x);
                const stage = limits.filter(end => level > end || level === end && ascend).length;
                for (const [id, key, label] of [[1,'hp','角色基础生命'], [4,'atk','角色基础攻击'], [7,'def','角色基础防御']]) {
                    const stat = data.attributes.find(s => s.attribute_id === id);
                    const bonus = data.promotions[stage].stat_additions.find(s => s.stat_id === id)?.value ?? 0;
                    const expected = Math.round(stat.value * data.growthCurves[stat.curve_id][level - 1] + bonus);
                    assert.equal(panel[key][label], expected, `${name} Lv.${level} ascend=${ascend} ${label}`);
                }
            }
        }
    }
});

test('达妮卡内核与伤害列表对每个技能使用相同的形态、辉映与命座条件', () => {
    for (const form of [0,1,2]) for (const radiance of [false,true]) {
        for (const order of [false,true]) for (const constellation of [0,2,4]) {
            const settings = {form, radiance, order, ode:2};
            const x = unit('Danica', 0, settings);
            x.character.constellation = constellation;
            for (let i = 0; i < 24; i++) {
                x.skill.index = i;
                const h = analyze(x);
                assert.equal((h.direct_stellarconduct ?? h.normal).expectation > 0,
                    characterDamageModes.Danica.available(i, settings, constellation), JSON.stringify({i, ...settings, constellation}));
            }
            const result = api.DSLInterface.run('dmg hit = Danica.Clean\nprint(hit.direct_stellarconduct.e)', x, []);
            assert.equal(result.is_error, false, result.error_msg);
            assert.equal(Number(result.output.trim().replace('MONA: ', '')) > 0, form === 2);
        }
    }
});

test('两人的默认配装和词条收益随形态使用对应的命中', () => {
    for (const name of ['Anastasya', 'Danica']) {
        const queen = name === 'Anastasya';
        for (const mode of [0,1,2]) for (const radiant of queen ? [0,1,2] : [false,true]) {
            const settings = queen ? {protection: mode, radiance: radiant} : {form: mode, radiance: radiant};
            const index = queen ? (mode === 2 ? 31 : 26) : [radiant ? 19 : 9, 10, 11][mode];
            const x = unit(name, index, settings);
            x.artifacts = structuredClone(gear);
            const branch = queen && radiant === 2 ? 'direct_stellarswirl'
                : !queen && !radiant && mode === 0 ? 'normal' : 'direct_stellarconduct';
            const expected = analyze(x)[branch].expectation;
            assert.ok(expected > 0);
            const tf = {name:name+'Default', params:'NoConfig', use_dsl:false};
            const rows = api.OptimizeSingleWasm.optimize({...x,target_function:tf,algorithm:'Naive',constraint:{set_mode:'Any'},filter:null}, x.artifacts);
            near(rows[0].value, expected);
            const gains = api.BonusPerStat.bonus_per_stat({...x,tf,artifacts_config:null});
            assert.ok(gains.atk_percentage.some(value => value > 0));
            assert.equal(gains.elemental_mastery.some(value => value > 0), branch !== 'normal');
        }
    }
});

test('安娜丝塔夏可见伤害与实际命中的加护、爆发和命座条件一致', () => {
    const hit = x => {
        const a = analyze(x);
        return (a.direct_stellarconduct ?? a.normal).non_critical;
    };
    for (let index = 0; index <= 33; index++) {
        for (const protection of [0, 1, 2]) {
            for (const burst_active of [false, true]) {
                const params = { protection, burst_active, radiance: 1 };
                const x = unit('Anastasya', index, params);
                for (const constellation of [0, 6]) {
                    x.character.constellation = constellation;
                    assert.equal(isAnastasyaHitAvailable(index, params, constellation), hit(x) > 0,
                        JSON.stringify({index, constellation, ...params}));
                }
            }
        }
    }
});

test('安娜丝塔夏六命追加攻击与擢升由命座和加护决定，兼容旧预设', () => {
    const x = unit('Anastasya', 26, {});
    const nonCritical = index => {
        x.skill.index = index;
        const result = analyze(x);
        return (result.direct_stellarswirl ?? result.normal).non_critical;
    };
    for (const protection of [0, 1, 2]) {
        x.character.params.Anastasya = { protection, radiance: 2 };
        const baseSkill = protection === 2 ? 31 : 26;
        x.character.constellation = 5;
        const baseline = nonCritical(baseSkill);
        assert.ok(baseline > 0);
        for (const constellation of [5, 6]) {
            x.character.constellation = constellation;
            const mercy = constellation === 6 && protection === 1;
            const glory = constellation === 6 && protection === 2;
            // C2 already contributes 5% elevation to the baseline.
            const elevation = mercy ? 0.10 : glory ? 0.20 : 0;
            const expected = baseline * (1.05 + elevation) / 1.05;
            for (const legacy of [{}, { c6_active: false }, { c6_active: true }]) {
                x.character.params.Anastasya = { protection, radiance: 2, ...legacy };
                near(nonCritical(baseSkill), expected);
                near(nonCritical(32), mercy ? 2 * expected : 0);
                near(nonCritical(33), glory ? 2.5 * expected : 0);
            }
        }
    }
});

test('安娜丝塔夏二命按当前加护生效，旧预设的两个开关不参与选择',()=>{
    const params={protection:0,radiance:2};
    const x=unit('Anastasya',26,params);
    for(const constellation of [1,2]){
        x.character.constellation=constellation;
        for(const protection of [0,1,2]){
            params.protection=protection;
            // Supply stale flags opposite to the selected protection.
            params.c2_tap=protection!==1;
            params.c2_hold=protection!==2;
            x.skill.index=protection===2?29:26;
            const stellar=analyze(x).direct_stellarswirl;
            assert.ok(stellar.non_critical>0);
            const extraCritDamage = constellation === 2 && protection === 1 ? 0.5 : 0;
            near(stellar.critical/stellar.non_critical,1.884+extraCritDamage);
        }
    }
    params.protection=2;
    x.skill.index=14;
    x.character.constellation=1;
    const ordinary=analyze(x).normal.non_critical;
    assert.ok(ordinary>0);
    x.character.constellation=2;
    near(analyze(x).normal.non_critical,1.30*ordinary);
    params.protection=0;
    params.c2_hold=true;
    x.skill.index=0;
    const unprotected=analyze(x).normal.non_critical;
    x.character.constellation=1;
    near(analyze(x).normal.non_critical,unprotected);
});

test('7.2.54 荣耀枪普攻和裁灭各段读取该等级的星烁倍率', () => {
    const rows = [
        [19, .780051, 1.170076],
        [20, .817367, 1.226051],
        [21, .992195, 1.488292],
        [22, 1.134038, 1.701058],
        [23, 1.383677, 2.075515],
        [29, 1.2024, 1.8036],
        [30, 2.004, 3.006],
        [31, 2.8056, 4.2084],
    ];
    const params = {protection:2, radiance:1};
    const x = unit('Anastasya', 19, params);
    Object.assign(x.character, {skill2:9, skill3:9, constellation:2});
    for (const [index, conduct, swirl] of rows) {
        x.skill.index = index;
        for (const [radiance, ratio] of [[1, conduct], [2, swirl]]) {
            params.radiance = radiance;
            const {stellar_detail: detail} = analyze(x);
            near(sum(detail.ratio), ratio);
            near(1 + sum(detail.independent), 1.30);
        }
    }
});

test('苍星圣冕的直接星扩散使用冰抗与冰暴伤，保留精通和独立乘区',()=>{
    const x=unit('Anastasya',13,{protection:1,radiance:2});
    const atk=356+23;
    x.buffs=[effect({ElementalMastery:200,StellarSwirlIndependentBaseMultiplier:.25,ResMinusCryo:.3,ResMinusAnemo:.8,CriticalDamageCryo:.4,CriticalDamageAnemo:.9})];
    const n=atk*.504*1.1*(1+atk*.00007)*(1+6*200/2200)*1.25*1.1;
    const reaction=analyze(x).direct_stellarswirl;
    near(reaction.non_critical,n);
    near(reaction.critical,n*(1+.5+.384+.4));
    const manual=calculateSingleHit({kind:'stellar-swirl',character:x.character,panelMode:'before-buffs',panel:{ATK:atk,em:0,critRate:.05,critDamage:.884},element:'Cryo',skillMultiplier:.504*1.1,baseBonus:atk*.00007,buffs:x.buffs});
    near(manual.critical,reaction.critical);
});

test('达妮卡的侍者形态决定定锚、普通攻击和应是扫除之日层数', () => {
    for (const form of [0, 1, 2]) {
        const x = unit('Danica', 0, {form, anchor: form === 0, cleaning_stacks: 3});
        const settings = withDanicaFormSettings(x.character).params.Danica;
        assert.equal(settings.cleaning_stacks, form === 2 ? 3 : 0);
        assert.equal(analyze(x).normal.non_critical > 0, form === 0);
        x.skill.index = 14;
        assert.equal(analyze(x).normal.non_critical > 0, form === 2);
    }
});

test('新角色的双语设置沿用旧目标说明索引，祝歌帮助与两层倍率一致',()=>{
    assert.equal(targets.MityaDefault.description,3811);
    assert.equal(targets.ValeriyDefault.description,3812);
    const title=(entry,name)=>entry.config.find(c=>c.name===name).title;
    const ode=characters.Danica.config.find(c=>c.name==='ode');
    for(const [locale,protection,radiance] of [['zh-cn','加护','辉映'],['en','Protection','Radiance']]){
        const strings=JSON.parse(readFileSync(new URL('../src/i18n/generated/'+locale+'.json',import.meta.url)));
        for(const entry of [characters.Anastasya,buffs.AnastasyaC2,buffs.AnastasyaC6])
            assert.equal(strings[title(entry,'protection')],protection);
        assert.equal(strings[title(characters.Anastasya,'radiance')],radiance);
        assert.match(strings[ode.help],/80%[\s\S]*500%/);
    }
});

test('清扫者祝歌零、一、两层在本体后加定额，再乘暴击、雷抗及擢升',()=>{
    const p={form:2,ode:0};
    const x=unit('Danica',11,p);
    x.character.constellation=2;
    x.buffs=[effect({ElementalMastery:300,EnhanceStellarSuperconduct:.6,StellarConductElevation:.2,ResMinusElectro:.3})];
    const atk=(337+23)*1.288;
    const main=atk*.79808*(1+atk*.00007)*(1+6*300/2300+.6);
    const resistance = 1 - (.10 - .30 - .15) / 2; // 敌方雷抗、外部减抗、准雷定锚减抗
    for(const [stacks,ratio] of [[0,0],[1,.8],[2,5],[10,5]]){
        p.ode=stacks;
        const a=analyze(x);
        near(sum(a.stellar_detail.flat),atk*ratio);
        near(a.direct_stellarconduct.non_critical,(main+atk*ratio)*resistance*1.2);
        near(a.direct_stellarconduct.critical,(main+atk*ratio)*resistance*1.2*1.5);
    }
    p.form=1;
    x.skill.index=10;
    near(sum(analyze(x).stellar_detail.flat),.8*sum(analyze(x).atk));
    x.character.constellation=1;
    near(sum(analyze(x).stellar_detail.flat),0);
});

test('银昼各精炼的回能间隔为 18 秒，回能条件独立于白冕的遗礼', () => {
    const x = unit('Anastasya', 13, {protection:1, radiance:2});
    Object.assign(x.weapon, {name:'Silverdawn', level:90});
    for (const [refine, amount] of [[1,10], [2,10.5], [3,11], [4,11.5], [5,12]]) {
        x.weapon.refine = refine;
        for (const silverdawn of [false, true]) {
            x.weapon.params = {Silverdawn:{silverdawn}};
            const energy = analyze(x).weapon_effects.directEnergy;
            assert.equal(energy.amount, amount);
            assert.equal(energy.intervalSeconds, 18);
            assert.equal(energy.target, 'wielder');
            assert.equal(energy.offField, true);
        }
    }
});

test('银昼和春潮的武器设置供面板、单次、DSL、配装与词条收益共用',()=>{
    for(const [name,weapon,index,skill,branch,params] of [
        ['Anastasya','Silverdawn',13,'CrownFinal','direct_stellarswirl',{protection:1,radiance:2}],
        ['Danica','TorrentsOfSpring',11,'Clean','direct_stellarconduct',{form:2,ode:1}],
    ]){
        const x=unit(name,index,params);
        x.character.constellation=2;
        Object.assign(x.weapon,{name:weapon,level:90});
        if (weapon === 'Silverdawn') {
            x.weapon.params = {Silverdawn: {silverdawn: false}};
            near(sum(api.CommonInterface.get_attribute(x).atk), 356 + 674);
            const before = analyze(x)[branch];
            x.weapon.params.Silverdawn.silverdawn = true;
            const after = analyze(x)[branch];
            near(after.critical / after.non_critical - before.critical / before.non_critical, 0.4);
        } else {
            for (const [standard_active,stellar_hit,attack,bonus] of [
                [false,false,.16,0], [false,true,.16,0], [true,false,.16,.20], [true,true,.32,.40],
            ]) {
                x.weapon.params = {TorrentsOfSpring:{standard_active,stellar_hit}};
                const hit = analyze(x);
                near(hit.weapon_effects.activeMemberStellarConductBonus,bonus);
                near(sum(api.CommonInterface.get_attribute(x).atk),(337+741)*(1+.288+.165+attack));
            }
        }
        near(sum(api.CommonInterface.get_attribute(x).atk), name==='Anastasya'?(356+674)*1.4:(337+741)*(1+.288+.165+.32));
        x.artifacts=structuredClone(gear);
        const source=`dmg hit = ${name}.${skill}\nresult = hit.${branch}.e`;
        const target={name:name+'Default',params:'NoConfig',use_dsl:true,dsl_source:source};
        const expected=analyze(x)[branch].expectation;
        const dsl=api.DSLInterface.run(source+'\nprint(result)',x,x.artifacts);
        assert.equal(dsl.is_error,false,dsl.error_msg);
        near(Number(dsl.output.trim().replace(/^MONA: /,'')),expected);
        const rows=api.OptimizeSingleWasm.optimize({...x,target_function:target,algorithm:'Naive',constraint:{set_mode:'Any'},filter:null},x.artifacts);
        near(rows[0].value,expected);
        const gain=api.BonusPerStat.bonus_per_stat({...x,tf:target,artifacts_config:null});
        assert.ok(gain.atk_percentage.some(v=>v>0));
    }
});
