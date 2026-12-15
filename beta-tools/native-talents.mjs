// Extract *numbers* only. Hit semantics and talent selection live in native-kernel.
// Run from any working directory when one of the source tables changes.
import { readFileSync, writeFileSync } from 'node:fs'
const sources = {
  xiangling: 'pyro/xiangling',
  amber: 'pyro/amber', citlali: 'cryo/citlali', mavuika: 'pyro/mavuika', kaeya: 'cryo/kaeya',
}
const out = ['//! Talent coefficients from the local character data. See beta-tools/native-talents.mjs.']
for (const [name, path] of Object.entries(sources)) {
  const raw = readFileSync(new URL('../mona_core/src/character/characters/' + path + '.rs', import.meta.url), 'utf8')
  const block = raw.match(/pub const \w+_SKILL\s*:[^{]+\{([^}]+)\}/)?.[1]
  if (!block) throw Error('missing coefficients for ' + name)
  out.push('#[rustfmt::skip]', 'pub mod ' + name + ' {')
  for (const [, field, data] of block.matchAll(/\b(\w+)\s*:\s*\[([0-9\s,.]+)\]/g)) {
    if (name === 'amber' && field.toUpperCase() === 'ELEMENTAL_SKILL_HP') continue // Decoy HP, not a hit
    const values = data.trim().replace(/,$/, '').split(',').map(Number)
    if (values.length !== 15 || !values.every(Number.isFinite)) throw Error(name + '.' + field)
    out.push('    pub const ' + field.toUpperCase() + ': [f64; 15] = [' +
      values.map(x => Number.isInteger(x) ? x + '.0' : x).join(', ') + '];')
  }
  out.push('}')
}
writeFileSync(new URL('../native-kernel/src/talents.rs', import.meta.url), out.join('\n') + '\n')
