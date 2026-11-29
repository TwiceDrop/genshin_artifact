import assert from 'node:assert/strict'
import test from 'node:test'
import {locateArtifactShare} from '../src/import/artifact-screenshot.mjs'

function shareImage(mainStatOffset) {
    const width = 500, height = 1600, starY = 850
    const data = new Uint8ClampedArray(width * height * 4)
    function rect(left, top, w, h, color) {
        for (let y = top; y < top + h; y++) {
            for (let x = left; x < left + w; x++) data.set(color, 4 * (y * width + x))
        }
    }
    for (const [offset, stars] of [[0, 5], [227, 4]]) {
        for (let i = 0; i < stars; i++) rect(offset + 190 + 8 * i, starY, 5, 5, [245, 209, 84, 255])
        rect(offset + 196, starY + mainStatOffset - 5, 28, 13, [190, 202, 209, 255])
    }
    return {width, height, getContext: () => ({getImageData: () => ({data})})}
}

test('MiYoushe artwork keeps the original stat and header crops', () => {
    const {cards, layout} = locateArtifactShare(shareImage(36))
    assert.deepEqual(cards.map(card => card.stars), [5, 4])
    assert.deepEqual(layout.rows, [.072, .143, .212, .282, .351])
    assert.equal(layout.uidX, 244)
    assert.equal(layout.fourthConstellationY, 633)
})

test('HoYoLAB artwork uses the taller stat rows in both columns', () => {
    const {cards, layout} = locateArtifactShare(shareImage(46))
    assert.deepEqual(cards.map(card => [card.offset, card.stars]), [[0, 5], [.454, 4]])
    assert.deepEqual(layout.rows, [.091, .176, .251, .326, .401])
    assert.equal(layout.uidX, 256)
    assert.equal(layout.fourthConstellationY, 636)
})
