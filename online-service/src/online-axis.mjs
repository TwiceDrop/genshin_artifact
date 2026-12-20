import metadata from '../static/share-catalog.json' with { type: 'json' }
import { sharedAxis } from '../../beta-data/shared-axis.mjs'

const catalog = Object.fromEntries(Object.entries(metadata).map(([id, value]) => [id, value.actions]))

export function onlineAxis(input, options) {
    return sharedAxis(input, catalog, options)
}
