export const previewDefaults={"Anastasya":{"protection":0,"radiance":0,"cryo_honors":0,"non_cryo_honors":0,"burst_active":false},"Danica":{"form":0,"on_field":true,"radiance":false,"anchor":false,"ode":0,"burst_active":false,"cleaning_stacks":0,"order":false},"Mitya":{"core_mode":2,"beacons":4,"crit_stacks":4,"on_field":true,"polestar":true,"field_hits":0},"Valeriy":{"radiance":true,"directive":false,"momentum":40,"shield_overflow":0,"c2_active":false,"c6_active":false,"on_field":true}};
// In this calculator, no form represents the state before casting the skill.
export function withDanicaFormSettings(character) {
 if (character?.name !== 'Danica') return character;
 const settings = {...previewDefaults.Danica, ...character.params?.Danica};
 const {form} = settings;
 return {...character, params:{Danica:{...settings,
  on_field:form !== 1,
  anchor:form === 1 || form === 2,
  cleaning_stacks:form === 2 ? settings.cleaning_stacks : 0,
 }}};
}
