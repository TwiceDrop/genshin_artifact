export const roles = [
    'Ifa','YumemizukiMizuki','Lauma','Sandrone','Odette',
    'AetherCryo','LumineCryo','Qiqi','YaeMiko','Mitya',
    'Alyosha','Vesna','Valeriy','Anastasya','Danica',
]
export const phases = {
    Qiqi:[['inactive',{stellar_conduct_state:false}],['radiance',{}]],
    Mitya:[['overload',{}],['steady',{core_mode:1}]],
    AetherCryo:[['conduct',{}],['swirl',{radiance_mode:2}],['ordinary',{radiance_mode:0}]],
    LumineCryo:[['conduct',{}],['swirl',{radiance_mode:2}],['ordinary',{radiance_mode:0}]],
    Vesna:[['swirl',{}],['ordinary',{radiance:false,stance:false,disciplinary_stacks:4}]],
    Valeriy:[['radiance',{}],['directive',{radiance:false,directive:true,momentum:100,shield_overflow:5,c2_active:true,c6_active:true}]],
    Anastasya:[['idle',{}],...[1,2].flatMap(protection=>[0,1,2].map(radiance=>[
        'protection'+protection+'rad'+radiance,{protection,radiance,cryo_honors:3.5,non_cryo_honors:0,burst_active:true}
    ]))],
    Danica:[['idle',{}],...[1,2].flatMap(form=>[true,false].map(radiance=>[
        'form'+form+'rad'+radiance,{form,radiance,burst_active:true,ode:4,cleaning_stacks:3,order:true}
    ]))],
}
