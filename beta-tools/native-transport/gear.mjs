// Five synthetic four-line starters with five upgrades. Each piece has
// three CR, two CD, two EM and two ER rolls at the top tier.
export function syntheticGear() {
    return [
        ['Flower','HPFixed',4780],['Feather','ATKFixed',311],['Sand','ATKPercentage',.466],
        ['Goblet','PyroBonus',.466],['Head','HPPercentage',.466],
    ].map(([slot,key,amount],index) => ({
        id:index+1, slot, set_name:'GladiatorsFinale', star:5, level:20,
        main_stat:[key,amount], sub_stats:[['CriticalRate',.117],['CriticalDamage',.155],['ElementalMastery',47],['Recharge',.13]],
    }))
}
