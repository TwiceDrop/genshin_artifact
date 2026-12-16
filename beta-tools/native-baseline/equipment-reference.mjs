// Synthetic end-to-end references. Only tests consume the generated files.
import assert from 'node:assert/strict';
import {mkdirSync, writeFileSync} from 'node:fs';
import {api, named, sum} from '../runtime.mjs';
import {fixture, gear, sets, weapon, weapons} from '../interface-audit-7108.mjs';

const folder = new URL('../../.cache/test/native-equipment/', import.meta.url);
const roles = {Sword:'Kaeya', Claymore:'Mavuika', Polearm:'Xiangling', Bow:'Amber', Catalyst:'Citlali'};
const indices = {Kaeya:[0,5,7,10,11], Mavuika:[0,4,5,8,19], Amber:[0,6,7,10,11], Citlali:[0,3,4,8,10], Xiangling:[0,8,9,12,13]};

function build(role) {
    const {character,weapon,enemy,buffs} = fixture(role);
    return {character, weapon, enemy, buffs, artifacts: gear.map(a=>({...a,set_name:'Empty'})), artifact_config:null};
}

function observation(input, label, skills = indices[input.character.name]) {
    const {weapon_effects,weapon_precision,...panel} = api.CommonInterface.get_attribute(input);
    const values = Object.fromEntries(Object.keys(panel).map(k => [k, sum(panel[k])]));
    assert.equal(Object.keys(values).length,17,label);
    assert.ok(Object.values(values).every(Number.isFinite),label);
    const hits = skills.map(index => {
        const skill = {index, config:'NoConfig'};
        const {normal} = api.CalculatorInterface.get_damage_analysis({...input,skill},null);
        assert.ok(Number.isFinite(normal?.expectation),label + ' #' + index);
        return {skill, normal};
    });
    return {label, input, values, hits};
}

function active(p) {
    if (p.type==='bool') return true;
    if (p.type==='element4') return 'Cryo';
    if (p.type==='element8multi') return ['Hydro','Cryo'];
    if (p.type==='option') return 1;
    if (p.name==='regeneration') return 12500;
    if (p.name==='moon_reaction_bonus') return 1;
    if (p.name==='moon_state') return 2;
    if (p.name==='critical_bonus') return 0.4;
    if (p.name==='same_count' || p.name==='diff_count') return 1;
    if (p.name==='w1') return 0.2;
    if (p.name==='w2') return 0.3;
    if (p.name==='w3') return 0.5;
    if (p.max===1 && p.type==='float') return 0.625;
    return Math.min(p.max, 2);
}

function* setRows() {
    for (const {name2:name, config2, config4} of Object.values(sets)) {
        const rows = [...(config2??[]), ...(config4??[])];
        const values = Object.fromEntries(rows.map(p=>[p.name,active(p)]));
        const key = 'config' + name.replace(/[A-Z]/g,c=>'_'+c.toLowerCase());
        const configs = rows.length ? [null,{}, {[key]:values}] : [null];
        for (const size of [1,2,4,5]) for (const [i,config] of configs.entries()) {
            if (i>0 && size!==4) continue;
            const input=build('Kaeya');
            input.artifacts=input.artifacts.slice(0,size).map(a=>({...a,set_name:name}));
            input.artifact_config=config;
            yield observation(input,name+' '+size+'pc '+['absent','explicit','active'][i]);
        }
    }
    for(const name of ['GladiatorsFinale','WanderersTroupe','EchoesOfAnOffering']){
        const input=build('Amber');
        input.artifacts=input.artifacts.map(a=>({...a,set_name:name}));
        input.buffs=[named('IndependentDamageMultiplier',{p:150})];
        yield observation(input,name+' 5pc bow x1.5',[0,6,10,11]);
    }
}

function* weaponRows(){
    for(const [name,spec] of Object.entries(weapons)){
        for(const refine of (name==='PrizedIsshinBlade' ? [1] : [1,2,3,4,5])){
            const input=build(roles[spec.type]);
            input.weapon={...weapon(name),refine};
            if (refine===3 && ['RedhornStonethresher','EverlastingMoonglow','CinnabarSpindle'].includes(name))
                input.buffs=[named('IndependentDamageMultiplier',{p:150})];
            if (refine >= 2 && refine <= 4) {
                for (const p of spec.configs??[]) {
                    let value;
                    if (p.type==='bool') value=refine===3 || (refine===4 && !p.default);
                    else if (p.type==='option') value=refine===2?0:refine===3?p.options.length-1:1;
                    else if (refine===2) value=p.min;
                    else if (p.name==='hp') value=50000;
                    else if (p.name==='max_energy') value=refine===3?40:80;
                    else if (p.name==='energy') value=refine===3?400:240;
                    else if (p.name==='overlap_rate') value=refine===3?1:0.5;
                    else if (p.name==='same_count'||p.name==='diff_count') value=1;
                    else if (p.name==='cryo_count'||p.name==='electro_count') value=2;
                    else if (refine===3) value=p.max;
                    else if (p.max===1) value=0.625;
                    else value=Math.ceil(p.max/2);
                    input.weapon.params[name][p.name]=value;
                }
            }
            yield observation(input,name+' R'+refine);
        }
    }
}

mkdirSync(folder,{recursive:true});
for (const [name,source] of [['sets',setRows],['weapons',weaponRows]]) {
    if (process.argv[2] && process.argv[2]!==name) continue;
    const rows=[...source()];
    writeFileSync(new URL(name+'.json',folder),JSON.stringify(rows));
    console.log(name,rows.length,'panels,',rows.reduce((n,r)=>n+r.hits.length,0),'hits');
}
