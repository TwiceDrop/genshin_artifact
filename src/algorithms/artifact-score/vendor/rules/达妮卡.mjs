import { usefulAttr } from '../weights.mjs'

export default function ({ cons, attr, def }) {
  const weights = { ...usefulAttr['达妮卡'] }
  const labels = []
  if (cons > 0) {
    weights.recharge -= 50
    labels.push('高配')
  }
  if (attr.cpct * 2 + attr.cdmg >= 240) {
    Object.assign(weights, { atk: 75, cpct: 100, cdmg: 100, mastery: 75 })
    labels.push('战斗')
  }
  return def(weights, labels)
}
