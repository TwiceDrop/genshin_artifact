const legalUrl = 'https://mona.twicedrop.cn/v1/legal'
const cacheKey = 'mona.legal-documents.v1'
const cacheLifetime = 3 * 24 * 60 * 60 * 1000

function hasDocuments(value) {
    return typeof value?.terms === 'string' && typeof value?.privacy === 'string'
}

export function createLegalDocumentsLoader({ storage = globalThis.localStorage, fetchImpl = globalThis.fetch, now = Date.now } = {}) {
    let cache, pending
    function fresh(entry) {
        const age = now() - entry?.loadedAt
        return age >= 0 && age < cacheLifetime && hasDocuments(entry?.documents)
    }

    return async function loadLegalDocuments() {
        if (fresh(cache)) return cache.documents
        try {
            const stored = JSON.parse(storage.getItem(cacheKey))
            if (fresh(stored)) {
                cache = stored
                return cache.documents
            }
        } catch (error) {
            console.warn('读取协议缓存失败', error)
        }
        if (!pending) {
            pending = (async () => {
                const response = await fetchImpl(legalUrl, { method: 'GET', credentials: 'omit', cache: 'no-store' })
                if (!response.ok) throw new Error(`在线服务 HTTP ${response.status}`)
                const documents = await response.json()
                if (!hasDocuments(documents)) throw new Error('在线服务响应格式不正确')
                cache = { loadedAt: now(), documents }
                try { storage.setItem(cacheKey, JSON.stringify(cache)) }
                catch (error) { console.warn('保存协议缓存失败', error) }
                return documents
            })().finally(() => { pending = undefined })
        }
        return pending
    }
}

export const loadLegalDocuments = createLegalDocumentsLoader()
