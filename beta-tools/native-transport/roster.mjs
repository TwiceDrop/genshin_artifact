import { createNativeRoster } from '../../src/native/roster.mjs'
import { syntheticGear } from './gear.mjs'

export const rosterModes = ['panel','weapons','compare','export']
export function rosterCase(mode, request) {
    const client = createNativeRoster(request)
    const weapon = {name: 'PrimordialJadeCutter', level: 90, ascend: false, refine: 3}
    const gear = { character: {name: 'Kaeya', level: 60, ascend: true, constellation: 2},
        weapon, artifacts: syntheticGear() }
    if (mode === 'weapons') return client.nativeWeaponStats([weapon, {name:'DullBlade',level:90,ascend:false}])
    if (mode === 'export') return client.nativeExportPanel(gear)
    if (mode === 'compare') return client.nativeCompareRolls(gear,{hp:15000,def:null,critical:'55.9',recharge:''})
    const sources = gear.artifacts.map((a,i) => [a.main_stat,...a.sub_stats].map((_,j) => '装备 ' + i + '/' + j))
    return client.nativeRoster(gear,{sources})
}
