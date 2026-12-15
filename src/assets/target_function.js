import generatedTargets from "./_gen_tf.js"
import characters from "./_gen_character.js"

Object.freeze(generatedTargets)

// New presets take the first target for their character. Keep the original
// key, schema and recipe intact for saved combos and the published kernel.
const bolt = characters.Cyno.skillMap2.find(skill => skill.index === 11)
const cynoStellarConduct = {
    ...generatedTargets.CynoDefault,
    name: "CynoStellarConduct",
    nameLocale: bolt.text,
    description: bolt.text,
    config: [],
}
const nativeTargets = {}
for (const [key, target] of Object.entries(generatedTargets)) {
    if (key === 'CynoDefault') nativeTargets.CynoStellarConduct = cynoStellarConduct
    nativeTargets[key] = target
}
export const nativeTargetFunctionData = Object.freeze(nativeTargets)
export const targetFunctionData = process.env.VUE_APP_KUUTAR_NATIVE === '1'
    ? nativeTargetFunctionData : generatedTargets

let _tfByCharacterName = {}

for (let targetFunction of Object.values(targetFunctionData)) {
    if (!Object.prototype.hasOwnProperty.call(_tfByCharacterName, targetFunction["for"])) {
        _tfByCharacterName[targetFunction["for"]] = []
    }
    _tfByCharacterName[targetFunction["for"]].push(targetFunction)
}

Object.freeze(_tfByCharacterName)

export const targetFunctionByCharacterName = _tfByCharacterName
