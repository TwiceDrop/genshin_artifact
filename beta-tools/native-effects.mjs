// Snapshot the existing declarative rule book and editor fields as data.
// No source functions are serialized. Non-declarative effects live in Rust.
import {writeFileSync} from 'node:fs'
import {CHARACTER_EFFECT_RULES} from '../beta-data/character-effect-rules.mjs'
import {BUFF_RULE_SCHEMA} from '../beta-data/buff-rule-schema.mjs'
import {buffSourceCharacters} from '../beta-data/moonsign.mjs'

const rows = []
const keys = new Set([...Object.keys(BUFF_RULE_SCHEMA), ...Object.keys(CHARACTER_EFFECT_RULES)])
for (const name of [...keys].sort()) {
  const fields = BUFF_RULE_SCHEMA[name]?.fields ?? []
  const rule = CHARACTER_EFFECT_RULES[name.replace(/^LumineCryo/, 'AetherCryo')]
  // Only character entries with an identified owner supply a party element.
  const [owner] = buffSourceCharacters([{name}])
  const row = {fields, owner}
  if (typeof rule === 'function') {
    if (name !== 'AnastasyaA4') throw Error('Needs a native rule for ' + name)
  } else if (rule) {
    if (rule.version !== 1) throw Error('Unexpected rule version for ' + name)
    // Preserve dependency order independently of the JSON map implementation.
    row.rule = {...rule, variables: Object.entries(rule.variables ?? {})}
  }
  rows.push(JSON.stringify(name) + ':' + JSON.stringify(row))
}
writeFileSync(new URL('../native-kernel/src/effects.json', import.meta.url), '{\n' + rows.join(',\n') + '\n}\n')
