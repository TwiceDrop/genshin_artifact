import generated from "./_gen_buff.js"
import {MOONLIGHT_SETS} from '../../beta-data/moonsign.mjs'
import {mercyBurstBonusByLevel} from '../../beta-data/anastasya-talent-values.mjs'
// import _data from "!../../loaders/meta_loader.js?type=buff!./meta"
// The team owns the moon phase. Only the per-source trigger remains in the catalog.
const _data = {...generated}
for (const name of MOONLIGHT_SETS) {
    const set = generated[name]
    _data[name] = {...set, config: set.config.filter(field => field.name === 'effect_active')}
}
Object.freeze(_data)

export const buffData = _data

export function formatBuffDescription(name, description, burstLevel) {
    if (name !== 'AnastasyaMercyBurst') return description
    const level = burstLevel ?? buffData[name].config.find(field => field.name === 'q_level').default
    const percent = Number((mercyBurstBonusByLevel[level - 1] * 100).toFixed(1))
    return description.replace('{bonus}', percent + '%')
}

let _buffByGenre = {}
for (let name in _data) {
    const buff = _data[name]
    const genre = buff.genre
    if (!Object.prototype.hasOwnProperty.call(_buffByGenre, genre)) {
        _buffByGenre[genre] = []
    }
    if (buff.selectable !== false) _buffByGenre[genre].push(buff)
}
for (let genre in _buffByGenre) {
    // _buffByGenre[genre].sort((a, b) => a.chs.localeCompare(b.chs))
    _buffByGenre[genre].sort((a, b) => a.name.localeCompare(b.name))
}
Object.freeze(_buffByGenre)

export const buffByGenre = _buffByGenre

let _buffFlat = []
for (let name in _data) {
    if (_data[name].selectable !== false) _buffFlat.push(_data[name])
}
Object.freeze(_buffFlat)

export const buffFlat = _buffFlat
