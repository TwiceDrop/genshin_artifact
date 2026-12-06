// Runs the online service on this machine with an in-memory database, to try the feedback and usage stats pages.
// Everything is lost on exit. Needs the dev dependencies (npm ci). Never deployed: pack.py does not include it.
//   node scripts/local-preview.mjs
import { database } from '../tests/helpers.mjs'
import { migrate } from '../src/migrate.mjs'
import { createApi } from '../src/http.mjs'
import { createMaintenance } from '../src/maintenance.mjs'

const port = Number(process.env.PORT || 18095)
const token = 'local-preview'
const db = await database()
await migrate(db.pool)
const options = { pool: db.pool, config: { allowedOrigins: [], trustProxy: false, usageStatsAdminToken: token } }
const maintenance = createMaintenance(options)
setInterval(() => maintenance.run(), 60000)
createApi(options).listen(port, '127.0.0.1', () => console.log(`http://127.0.0.1:${port}/admin/feedback  token: ${token}`))
