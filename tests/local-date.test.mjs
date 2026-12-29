import assert from 'node:assert/strict'
import test from 'node:test'
import { localDay, localDateTime } from '../src/utils/local-date.mjs'

test('备份日期和对比历史按设备本地时间显示，保留完整年月日', () => {
    const zone = process.env.TZ
    try {
        process.env.TZ = 'Asia/Shanghai'
        const exportedAt = '2026-12-27T17:07:45.000Z'
        assert.equal(localDay(new Date(exportedAt)), '2026-12-28')
        assert.equal(localDateTime(Date.parse(exportedAt)), '2026-12-28 01:07:45')
        process.env.TZ = 'America/Los_Angeles'
        assert.equal(localDay(new Date('2026-01-01T02:03:04.000Z')), '2025-12-31')
    } finally {
        if (zone === undefined) delete process.env.TZ
        else process.env.TZ = zone
    }
})
