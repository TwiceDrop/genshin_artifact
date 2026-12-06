// The one set of player feedback rules. The feedback page decides what it may send from it, online-service
// validates submissions against it, and the admin page shows its names.
// Category and status IDs are stored server side: rename a name freely, never an ID.
// No Vue, browser or Node-only API here: the browser, the Node tests and online-service all import this file.

export const FEEDBACK_CATEGORIES = Object.freeze([
    ['calc', '算出来的数不对'],
    ['optimize', '配装或搜索出错'],
    ['import', '导入出错'],
    ['ui', '界面显示或操作有问题'],
    ['other', '其他想法和建议'],
].map(([id, name]) => Object.freeze({ id, name })))

export const FEEDBACK_STATUSES = Object.freeze([
    ['new', '新的'],
    ['doing', '处理中'],
    ['done', '已解决'],
    ['ignored', '忽略'],
].map(([id, name]) => Object.freeze({ id, name })))

// Text lengths are counted in characters ([...text].length); file sizes are decoded bytes.
export const FEEDBACK_LIMITS = Object.freeze({
    descriptionMin: 5,
    descriptionMax: 2000,
    expectedMax: 200,
    contactMax: 60,
    noteMax: 2000,
    screenshots: 3,
    screenshotBytes: 5 * 1024 * 1024,
    debugBytes: 10 * 1024 * 1024,
    fileNameMax: 120,
    // Whole JSON request: every attachment at its limit, base64 encoded, plus the text fields.
    bodyBytes: 36 * 1024 * 1024,
})

export const FEEDBACK_SCREENSHOT_TYPES = Object.freeze(['image/png', 'image/jpeg', 'image/webp'])
