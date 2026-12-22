import { avatars } from './enka-catalog.mjs'

// Roster keys use the game's element names, including each Traveler variant.
export const gameCharacters = new Map(Object.entries(avatars).map(([key, avatar]) =>
    [avatar.name, { id: Number(key.split('-')[0]), element: avatar.element }]))

// Known local identities from docs/specs/anastasya-danica. Showcase skill data is separate.
gameCharacters.set('Anastasya', { id: 10000149, element: 'Ice' })
gameCharacters.set('Danica', { id: 10000147, element: 'Electric' })
