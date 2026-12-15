// Transport for local synthetic comparisons. Each entry is submitted to a
// native process. The CLI itself never loads the comparison runtime.
import {spawnSync} from 'node:child_process'
export function nativeBatch(executable, requests) {
  const rows = []
  for (let start = 0; start < requests.length; start += 256) {
    const batch = requests.slice(start, start + 256)
    const child = spawnSync(executable, ['--json-lines'], {
      input: batch.map(request => JSON.stringify(request)).join('\n') + '\n',
      encoding: 'utf8', windowsHide: true, maxBuffer: 16 * 1024 * 1024,
    })
    if (child.error) throw child.error
    if (child.status !== 0) throw Error(child.stderr)
    const results = child.stdout.trimEnd().split('\n').map(row => JSON.parse(row))
    if (results.length !== batch.length) throw Error('Native response count mismatch at ' + start)
    rows.push(...results)
  }
  return rows
}
