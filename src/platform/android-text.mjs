// Capacitor parses the complete message on Android's main thread. Bound each
// message before the bridge quotes the JSON a second time.
const chunkSize = 256 * 1024

async function sendText(plugin, method, input, fields) {
    const tokens = []
    const options = {}
    try {
        // Read the vault's lazy fields one by one. Spreading input here would
        // materialize the complete recovery database and backup simultaneously.
        for (const field of Object.keys(input)) {
            const text = input[field]
            if (!fields.includes(field) || text == null || text.length <= chunkSize) {
                options[field] = text
                continue
            }
            const { token } = await plugin.beginText({ length: text.length })
            tokens.push(token)
            for (let offset = 0; offset < text.length;) {
                let end = Math.min(offset + chunkSize, text.length)
                // Each part is encoded separately as UTF-8 in the native file.
                const last = text.charCodeAt(end - 1)
                if (end < text.length && last >= 0xd800 && last <= 0xdbff) end--
                await plugin.appendText({ token, offset, text: text.slice(offset, end) })
                offset = end
            }
            options[field + 'Token'] = token
        }
        return await plugin[method](options)
    } catch (error) {
        for (const token of tokens) {
            try { await plugin.discardText({ token }) }
            catch (cleanup) { console.error('Android text transfer cleanup', cleanup) }
        }
        throw error
    }
}

export function saveAndroidText(plugin, text, mimeType, filename) {
    return sendText(plugin, 'saveFile', { text, mimeType, filename }, ['text'])
}

export function androidAccountVault(plugin) {
    async function read(method) {
        const result = await plugin[method]()
        for (const field of ['backup', 'database']) {
            const token = result[field + 'Token']
            if (!token) continue
            const parts = []
            try {
                for (let offset = 0;;) {
                    const { text, done } = await plugin.readText({ token, offset })
                    parts.push(text)
                    if (done) break
                    offset += text.length
                }
                result[field] = parts.join('')
            } catch (error) {
                if (method === 'readRetained') throw error
                // Keep the other side exportable if just one file fails.
                result.error = [result.error, field + ': ' + error.message].filter(Boolean).join(' ')
            }
            delete result[field + 'Token']
        }
        return result
    }
    return {
        read: () => read('read'),
        readRetained: () => read('readRetained'),
        commit: options => sendText(plugin, 'commit', options, ['backup', 'database'])
    }
}
