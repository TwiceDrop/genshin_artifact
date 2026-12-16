export const EPOCHAL_ADVENT='EpochalAdvent';
export const EMPYREAN_SOJOURN='EmpyreanSojourn';
export const isSeasonalArtifact=name=>name===EPOCHAL_ADVENT||name===EMPYREAN_SOJOURN;
export const SEASONAL_ARTIFACT_BONUSES=[
 {set:EPOCHAL_ADVENT,pieces:2,label:'肇史之遗2',values:{ATKPercentage:.18}},
 {set:EMPYREAN_SOJOURN,pieces:2,label:'遥天奉翠华引2',values:{Recharge:.2}},
 {set:EMPYREAN_SOJOURN,pieces:4,label:'遥天奉翠华引4',values:{BonusElementalSkill:.25,BonusElementalBurst:.25}},
];
