import {rename} from 'node:fs/promises'
import {setTimeout as delay} from 'node:timers/promises'

// Windows can briefly hold newly written patch directories and replacement EXEs.
// Keep the atomic rename and propagate the filesystem error if the lock persists.
export async function renameUpdate(source, destination) {
    for (let attempt = 0; ; attempt++) {
        try {
            return await rename(source, destination)
        } catch (error) {
            if (process.platform !== 'win32' || !['EPERM', 'EBUSY'].includes(error.code) || attempt >= 5) throw error
            await delay(25 * 2 ** attempt)
        }
    }
}
