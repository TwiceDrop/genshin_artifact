export const slotLabels = { flower: '生之花', feather: '死之羽', sand: '时之沙', cup: '空之杯', head: '理之冠' }

// Card coordinates are fractions of the image width, relative to the star row.
// The character header is read after normalizing the image to 1080 px wide.
const miyoushe = {rows: [.072, .143, .212, .282, .351], cardHeight: .49, uidX: 244, fourthConstellationY: 633}
const hoyolab = {
    rows: [.091, .176, .251, .326, .401], cardHeight: .55,
    uidX: 256, fourthConstellationY: 636, percentGlyphWidth: 1.06,
}

export function locateArtifactShare(canvas) {
    const w = canvas.width, h = canvas.height
    const pixels = canvas.getContext('2d').getImageData(0, 0, w, h).data
    const cards = []
    // The header height varies. Anchor to the row of evenly spaced gold stars below each icon.
    for (const offset of [0, .454]) {
        let start = 0, stars = 0
        for (let y = Math.floor(h / 3); y < h; y++) {
            const runs = []
            let begin = 0
            for (let x = Math.floor(w * (.368 + offset)); x <= Math.ceil(w * (.465 + offset)); x++) {
                const i = 4 * (y*w+x), gold = pixels[i] > 200 && pixels[i+1] > 150 && pixels[i+2] < 125
                if (gold && !begin) begin = x
                if (!gold && begin) {
                    if (x-begin >= w*.0018 && x-begin <= w*.015) runs.push(begin)
                    begin = 0
                }
            }
            const row = runs.length >= 3 && runs.length <= 5 && runs.every((x,i) => !i || (x-runs[i-1] >= w*.012 && x-runs[i-1] <= w*.021))
            if (row) {
                if (!start) start = y
                stars = Math.max(stars, runs.length)
            } else if (start) {
                if (y-start >= w*.0045) cards.push({offset, y:(start+y-1)/2, stars})
                start = 0; stars = 0
            }
        }
    }
    cards.sort((a,b) => Math.abs(a.y-b.y) < w*.015 ? a.offset-b.offset : a.y-b.y)

    // HoYoLAB leaves more space below the stars. Locate the main stat's value
    // in both columns without relying on footer text or the screenshot language.
    const midpoint = (miyoushe.rows[0] + hoyolab.rows[0]) / 2
    let upper = 0, lower = 0
    for (const {offset, y} of cards) {
        const left = Math.floor((offset + .325) * w), right = Math.ceil((offset + .462) * w)
        for (let row = Math.floor(y + .045 * w); row < Math.min(h, y + .118 * w); row++) {
            for (let x = left; x < right; x++) {
                const i = 4 * (row * w + x)
                if (Math.max(pixels[i], pixels[i+1]) < 165) continue
                if (row < y + midpoint * w) upper++
                else lower++
            }
        }
    }
    return {cards, layout: lower > upper ? hoyolab : miyoushe}
}
