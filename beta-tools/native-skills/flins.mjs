// Reproduce the 7.3.00 display of the C4 attack change on a clean synthetic profile.
import assert from 'node:assert/strict'
import {api} from '../runtime.mjs'
import {fixture} from '../interface-audit-7108.mjs'
import {attributeComparison} from '../../src/algorithms/attribute-comparison.mjs'
import {nativeBatch} from '../native-stream.mjs'

const rows=[]
let previous
for(const constellation of [3,4,6]){
  const {character,weapon,skill,enemy}=fixture('Flins')
  character.constellation=constellation
  const input={character,weapon,enemy,artifacts:[],buffs:[]}
  const {atk}=api.CommonInterface.get_attribute(input)
  const damage=api.CalculatorInterface.get_damage_analysis({...input,skill},null)
  assert.deepEqual(damage.atk,atk)
  const raw=Object.values(atk).reduce((a,b)=>a+b,0)
  assert.equal(raw,constellation===3?537:537.2)
  assert.equal(atk['荒山嘶啭之夜'],constellation===3?undefined:0.2)
  const display=attributeComparison(atk,previous)
  assert.equal(display.current,'537')
  assert.equal(display.delta,'')
  previous=atk
  const row={constellation,old:raw,display:display.current,sources:atk}
  if(process.argv[2]){
    const [panel]=nativeBatch(process.argv[2],[{operation:'panel',input}])
    assert.equal(panel.atk,constellation===3?537:644.4)
    row.native=panel.atk
    row.mastery=panel.elemental_mastery
  }
  rows.push(row)
}
console.log(JSON.stringify(rows,null,2))
