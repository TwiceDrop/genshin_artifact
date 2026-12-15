// Each case replaces exactly one weapon. Compare all four contributions,
// including allies who receive party effects and damage from timing changes.
import assert from 'node:assert/strict';
import {weapons} from '../interface-audit-7108.mjs';
import {AUTO_WEAPON_FIELDS} from '../../beta-data/equipment-axis-rules.mjs';
import {compare} from './equipment-axis.mjs';

const purposes = {
    Sword:['freeze-song',0],
    Polearm:['freeze-song',2],
    Catalyst:['stellar-beacon',0],
    Claymore:['stellar-hunter',0],
    Bow:['lunar',2],
};
const cases = {
    SplendorOfTranquilWaters:['freeze-song',1],
    KeyOfKhajNisut:['freeze-song',1],
    TheBlackSword:['freeze-song',1],
    PeakPatrolSong:['lunar',0],
    SerenitysCall:['lunar',0],
    Silverdawn:['stellar-swirl',3],
    HymnOfTheMaelstrom:['freeze-song',3],
    TheWidsith:['freeze-song',3],
    CashflowSupervision:['freeze-song',3],
    TomeOfTheEternalFlow:['freeze-song',3],
    ThrillingTalesOfDragonSlayers:['freeze-song',3],
    NocturnesCurtainCall:['lunar',1],
    BlackmarrowLantern:['lunar',1],
    NewBough:['stellar-beacon',2],
    SongOfTheVigil:['stellar-hunter',1],
    WintersHeavyHeart:['stellar-beacon',0],
};
const executable = process.argv[2];
assert.ok(executable,'Pass the native CLI executable');
// Extra attacks and restoration can be present without an automatic
// single-character configuration field. Keep their probes in this pass.
const extras = [
    'PrototypeArchaic', 'SnowTombedStarsilver', 'DebateClub', 'LuxuriousSeaLord', 'SkywardPride',
    'Messenger', 'SkywardSpine', 'Frostbearer', 'DragonspineSpear', 'Halberd', 'PrizedIsshinBlade',
    'SwordOfNarzissenkreuz', 'SkywardAtlas', 'EyeOfPerception', 'FilletBlade', 'SwordOfDescension',
    'SkywardBlade', 'CursedBlade', 'AshGravenDrinkingHorn', 'TheFlute', 'PrototypeAmber',
];
const timed = new Set([...Object.keys(AUTO_WEAPON_FIELDS), ...extras]);
const requested = process.argv.slice(3);
const names = requested[0] === '--timed' ? [...timed] :
    requested[0] === '--remaining' ? Object.keys(weapons).filter(name=>!timed.has(name)) :
    requested.length ? requested : Object.keys(weapons);
let mismatch = 0, errors = 0, max = 0;
for (const name of names) {
    const w = weapons[name];
    const [axis,role] = cases[name] ?? purposes[w.weapon_type ?? w.type];
    try {
        const report = compare(executable,axis,{weapons:{[role]:name}});
        if (report.failures.length) {
            console.error(JSON.stringify([name,axis,role,report.failures.map(([,i,v])=>[i,v])]));
            mismatch++;
        }
        max = Math.max(max,report.max);
    } catch(error) {
        console.error(name,axis,role,error.message.slice(0,380));
        errors++;
    }
}
console.log(JSON.stringify({weapons:names.length,mismatch,errors,max}));
if (mismatch || errors) process.exitCode = 1;
