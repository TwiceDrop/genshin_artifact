import _characterData from "./_gen_character.js"
// import _characterData from "!../../loaders/meta_loader.js?type=character!./meta"

Object.freeze(_characterData)
export const characterData = _characterData

// Keep the published schema for reading saved states. A shared slider is edited per skill.
export function characterSettingFields(character) {
    return character.config.filter(field => !character.configSkill.some(skill => skill.name === field.name))
}

let _charactersByElement = {
    Pyro: [],
    Cryo: [],
    Anemo: [],
    Electro: [],
    Hydro: [],
    Geo: [],
    Dendro: [],
}
for (let character of Object.values(characterData)) {
    if (Object.prototype.hasOwnProperty.call(_charactersByElement, character.element)) {
        _charactersByElement[character.element].push(character)
    } else {
        console.log(character)
    }
}
for (let ele in _charactersByElement) {
    _charactersByElement[ele].sort((a, b) => {
        return b.star - a.star;
    })
}
Object.freeze(_charactersByElement)

export const characterByElement = _charactersByElement;
