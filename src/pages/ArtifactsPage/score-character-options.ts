import { scoreCharacterNames, rankingContext } from '@/algorithms/artifact-score/score.mjs'
import characters from '@/assets/_gen_character'
import scoreLocale from '@/i18n/generated/zh-cn.json'
import { isPickerCharacter } from '@/import/character-summary.mjs'

const scoreCharacters = Object.values(characters)
const scoreCharactersByName = new Map(scoreCharacters.map(role => [scoreLocale[role.nameLocale], role]))
const travelersByElement = new Map(scoreCharacters.filter(role => role.name.startsWith('Aether'))
    .map(role => [role.element.toLowerCase(), role]))
export const scoreCharacterOptions = [...scoreCharacterNames].sort((a, b) => a.localeCompare(b, 'zh-CN')).flatMap(value => {
    const { name, options } = rankingContext(value)
    const role = (name === '旅行者' ? travelersByElement.get(options.elem) : scoreCharactersByName.get(name))!
    return isPickerCharacter(role.name, value) ? [{ value, label: value, avatar: role.avatar, element: role.element, star: role.star }] : []
})
