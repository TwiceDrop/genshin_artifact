import { artifactDifferences, clean, matchesArtifact, stats } from './plan.js';
import { characterAttributeName, characterHeader, ocrLabelPattern, readArtifact, readTotals, rows, selectionInfo, setFilterMatcher } from './ocr.js';

const header = [90, 8, 400, 80];
const attributeNamePanel = [1445, 118, 390, 142];
const selection = [1415, 145, 490, 915];
const artifactTab = [95, 214, 215, 185];
const filterFooter = [25, 975, 750, 100];
const filterButtons = [25, 963, 1855, 107];
const setList = [135, 105, 966, 850];
const summaryPanel = [180, 14, 1210, 1064];
const summaryTitle = ['圣遗物详情', '圣遗物属性详情', '圣遗物提供的属性'];
const slotX = { flower: 80, plume: 200, sands: 325, goblet: 425, circlet: 525 };

function locate(cells, labels) {
    const pattern = ocrLabelPattern(labels);
    return cells.find(({ text }) => pattern.test(clean(text)));
}

function selectionFilterState(cells) {
    const label = /^[\p{P}\p{S}]*(?:套装筛选(?:[.:·-]?(生效中))?|筛选)[\p{P}\p{S}]*$/u;
    const match = rows(cells, 140, 980, 520, 1040)
        .map(({ text }) => label.exec(clean(text))).find(Boolean);
    return match ? (match[1] ? 'active' : 'inactive') : null;
}

function sample(mat, x, y, sx, sy, pixelType) {
    const [column, row] = [Math.round(x * sx), Math.round(y * sy)];
    const pixel = mat.Get(pixelType, row, column);
    return [pixel.Item2, pixel.Item1, pixel.Item0];
}

function starCount(pixel) {
    const samples = [1479, 1512, 1545, 1578, 1611].map(x => ({ x, rgb: [-3, 0, 3].map(dx => pixel(x + dx, 280)) }));
    const stars = samples.map(({ rgb }) => rgb.some(([r, g, b]) => r > 155 && g > 105 && b < 105 && g > b + 35));
    const count = stars.filter(Boolean).length;
    return { count: stars.slice(0, count).every(Boolean) ? count : 0, samples };
}

function frame(rect, inspect, debug, purpose) {
    const start = Date.now();
    const image = captureGameRegion();
    try {
        const mat = image.srcMat;
        const sx = mat.width / 1920;
        const sy = mat.height / 1080;
        if (purpose === 'initial-frame') debug.event('capture-size', { width: mat.width, height: mat.height });
        if (Math.abs(sx / sy - 1) > 0.015 || mat.height < 720) throw new Error('游戏画面须为 16∶9 且至少 720p');
        const cells = [];
        if (rect) {
            const [x, y, w, h] = rect;
            const results = image.findMulti(RecognitionObject.Ocr(Math.round(x * sx), Math.round(y * sy), Math.round(w * sx), Math.round(h * sy)));
            for (let i = 0; i < results.count; i++) {
                const result = results[i];
                if (result.text) cells.push({ text: result.text, x: (result.x + result.width / 2) / sx, y: (result.y + result.height / 2) / sy });
            }
            debug.event('ocr', { purpose, rect, ms: Date.now() - start, cells });
        }
        const cv = OpenCvSharp.OpenCvSharp;
        const pixelType = mat.Channels() === 4 ? cv.Vec4b : cv.Vec3b;
        return inspect(cells, (x, y) => sample(mat, x, y, sx, sy, pixelType));
    } finally {
        image.dispose();
    }
}

function hasObservedMatch(current, target) {
    return current.action && matchesArtifact(current.artifact, target);
}

function selectionKey({ artifact, action, owner }) {
    if (!artifact || !action) return null;
    const { slot, level, rarity, setName, mainStat, subStats } = artifact;
    return JSON.stringify([slot, level, rarity, setName, mainStat, subStats, action.kind, owner]);
}

function candidatePage() {
    return frame(null, (_, pixel) => {
        const data = [];
        for (let row = 0; row < 5; row++) {
            for (let col = 0; col < 4; col++) {
                const x = 89 + col * 141;
                const y = 130 + row * 167;
                for (const [dx, dy] of [[-26, -29], [0, 0], [23, 18], [-19, 52], [5, 52]]) {
                    data.push(pixel(x + dx, y + dy).map(value => Math.floor(value / 24)).join(','));
                }
            }
        }
        return data.join('|');
    });
}

function setClickTarget(cells, match) {
    let best = null;
    let bestScore = 0;
    // The two set columns share row heights. Keep OCR fragments within their own column.
    const columns = [[140, 560], [725, 1100]];
    for (const [left, right] of columns) {
        const column = cells.filter(cell => cell.x >= left && cell.x <= right);
        for (const line of rows(column, left, 105, right, 950)) {
            const score = match(line.text);
            if (score <= bestScore) continue;
            bestScore = score;
            best = column.find(cell => Math.abs(cell.y - line.y) <= 9 && match(cell.text) === score)
                ?? { x: left + 135, y: line.y, text: line.text };
        }
    }
    return best;
}

export function createGame(debug, checkActive) {
    let activeSet = null;
    const ocr = (rect, purpose) => frame(rect, cells => cells, debug, purpose);
    const readFilterState = purpose => selectionFilterState(ocr(filterFooter, purpose));
    const press = key => {
        debug.event('key', { key });
        checkActive();
        keyPress(key);
    };
    const clickCell = ({ x, y, text }, purpose) => {
        debug.event('click', { purpose, x: Math.round(x), y: Math.round(y), text: text ?? null });
        checkActive();
        click(Math.round(x), Math.round(y));
    };

    async function waitFor(purpose, probe, timeout = 2800, initialDelay = 90) {
        const start = Date.now();
        let attempts = 0;
        debug.event('wait-start', { purpose, timeout, initialDelay });
        await sleep(initialDelay);
        do {
            attempts++;
            checkActive();
            const value = probe();
            if (value) {
                debug.event('wait-done', { purpose, attempts, ms: Date.now() - start });
                return value;
            }
            await sleep(120);
        } while (Date.now() - start < timeout);
        debug.event('wait-timeout', { purpose, attempts, ms: Date.now() - start });
        return null;
    }

    function readCharacter() {
        const observed = characterHeader(ocr(header, 'character-header'));
        if (observed?.name) return observed;
        const name = characterAttributeName(ocr(attributeNamePanel, 'character-attribute-name'));
        if (!name) return observed;
        debug.event('character-name-from-attributes', { observed: name, header: observed?.text ?? null });
        return { name, text: observed?.text ?? null };
    }

    async function waitForCharacter(purpose, previous, timeout, initialDelay) {
        const previousName = previous ? ocrLabelPattern([previous], false) : null;
        let incomplete = null;
        const found = await waitFor(purpose, () => {
            const observed = readCharacter();
            incomplete = observed && !observed.name ? observed : null;
            return observed?.name && !previousName?.test(observed.name) ? observed : null;
        }, timeout, initialDelay);
        return found ?? incomplete;
    }

    async function scrollAt(x, y, direction, ticks, purpose) {
        debug.event('scroll', { purpose, x, y, direction, ticks });
        checkActive();
        moveMouseTo(x, y);
        for (let i = 0; i < ticks; i++) {
            if (i % 5 === 0) checkActive();
            verticalScroll(direction);
            if (i % 5 === 4) await sleep(20);
        }
        await sleep(360);
    }

    function currentSelection(target, purpose) {
        return frame(selection, (cells, pixel) => {
            const stars = starCount(pixel);
            const { artifact, detail } = readArtifact(cells, stars.count, target);
            const info = selectionInfo(cells);
            debug.event('artifact-read', { purpose, ...info, detail, stars, differences: artifactDifferences(artifact, target) });
            return { ...info, artifact };
        }, debug, purpose);
    }

    async function applySort(target) {
        const footer = ocr(filterFooter, 'sort-entry');
        const entry = locate(footer, ['属性排序规则', '词条排序规则', '属性排序', '词条排序']);
        const keys = [target.mainStat.key, ...target.subStats.filter(s => !s.pending).map(s => s.key)].slice(0, 3);
        if (!entry) {
            debug.event('sort-unavailable', { keys });
            return;
        }
        clickCell(entry, 'open-stat-sort');
        const panel = await waitFor('stat-sort-panel', () => {
            const cells = ocr([20, 320, 1205, 745], 'stat-sort-panel');
            const reset = locate(cells, ['重置', '清空条件']);
            const confirm = locate(cells, ['确认排序', '确认', '确定']);
            return reset && confirm ? { cells, reset, confirm } : null;
        });
        if (!panel) throw new Error('未识别到词条排序面板的重置与确认按钮');
        clickCell(panel.reset, 'reset-stat-sort');
        await sleep(160);
        for (const key of keys) {
            const label = stats[key];
            const isPercentPrimary = ['hp_', 'atk_', 'def_'].includes(key);
            const names = isPercentPrimary ? [`${label}%`, `百分比${label}`] : [label];
            const pattern = ocrLabelPattern(names);
            const options = panel.cells.filter(({ text }) => pattern.test(clean(text)));
            if (options.length === 1) clickCell(options[0], `sort-by-${key}`);
            else debug.event('sort-option-unavailable', { key, matches: options });
        }
        clickCell(panel.confirm, 'confirm-stat-sort');
        await sleep(320);
    }

    return {
        async start() {
            setGameMetrics(1920, 1080);
            frame(null, () => true, debug, 'initial-frame');
            debug.event('action', { purpose: 'return-main-ui' });
            checkActive();
            await genshin.returnMainUi();
            press('C');
            if (!await waitFor('character-screen', readCharacter, 5000, 400)) throw new Error('未识别到角色界面标题');
        },

        async openCharacter(role) {
            const expected = clean(role.name);
            const targetName = ocrLabelPattern([expected], false);
            let current = await waitForCharacter('current-character', null);
            debug.event('character-read', { expected, observed: current?.name ?? null });
            const seen = new Set();
            let unreadable = 0;
            for (let step = 0; current && !targetName.test(current.name ?? '') && step < 180; step++) {
                if (current.name) {
                    if (seen.has(current.name)) break;
                    seen.add(current.name);
                    unreadable = 0;
                } else {
                    unreadable++;
                    if (unreadable > 3) break;
                    debug.event('character-header-unreadable', { expected, header: current.text, consecutive: unreadable });
                }
                clickCell({ x: 1850, y: 530 }, 'next-character');
                current = await waitForCharacter('character-changed', current.name, 2200, 150);
                debug.event('character-read', { expected, observed: current?.name ?? null });
            }
            if (!targetName.test(current?.name ?? '')) throw new Error(`未定位到角色 ${role.name}，最后读到 ${current?.name ?? current?.text ?? '空标题'}`);
            const tab = await waitFor('artifact-tab', () => ocr(artifactTab, 'artifact-tab').find(({ text }) =>
                /圣遗物/.test(clean(text))));
            if (!tab) throw new Error('未识别到角色的圣遗物页签');
            clickCell(tab, 'open-artifacts');
            await sleep(320);
            const replace = await waitFor('selection-entry', () => locate(ocr([1410, 975, 485, 100], 'selection-entry'), ['替换', '装备']));
            if (!replace) throw new Error('未识别到圣遗物页的替换入口');
            clickCell(replace, 'open-selection');
            if (!await waitFor('selection-footer', () => readFilterState('selection-footer'), 4000, 260)) {
                throw new Error('未识别到圣遗物选择页的套装筛选栏');
            }
            activeSet = null;
        },

        async openSlot(target) {
            if (!readFilterState('selection-footer')) throw new Error('已离开圣遗物选择页');
            clickCell({ x: slotX[target.slot], y: 28 }, 'select-slot');
            await sleep(270);
            return currentSelection(target, 'equipped-check');
        },

        async applyFilters(target) {
            const setName = clean(target.setName);
            const filterState = await waitFor('set-filter-entry', () => readFilterState('set-filter-entry'));
            if (!filterState) throw new Error('未找到套装筛选入口');
            if (filterState === 'active' && setName === activeSet) {
                debug.event('set-filter-reused', { setName });
                await applySort(target);
                return;
            }
            // The set filter opens from the funnel beside the label.
            clickCell({ x: 309, y: 1008 }, 'open-set-filter');
            const clear = await waitFor('set-filter-panel', () => locate(ocr(filterButtons, 'set-filter-controls'), ['清空条件']));
            if (!clear) throw new Error('套装筛选面板未打开');
            clickCell(clear, 'clear-set-filter');
            await sleep(120);
            const match = setFilterMatcher(setName);
            let set = setClickTarget(ocr(setList, 'set-list-visible'), match);
            if (!set) {
                let oldRows = '';
                await scrollAt(300, 500, 1, 100, 'set-list-top');
                for (let page = 0; page < 32; page++) {
                    debug.event('set-list-page', { page: page + 1, setName });
                    const cells = ocr(setList, 'set-list');
                    set = setClickTarget(cells, match);
                    if (set) break;
                    const visible = cells.map(cell => clean(cell.text)).sort().join('|');
                    if (visible && visible === oldRows) break;
                    oldRows = visible;
                    await scrollAt(300, 500, -1, 38, 'next-set-list-page');
                }
            }
            if (!set) throw new Error(`套装筛选中找不到 ${target.setName}`);
            clickCell(set, 'select-set');
            const confirm = await waitFor('set-filter-confirm', () => locate(ocr(filterButtons, 'set-filter-controls'), ['确认筛选']));
            if (!confirm) throw new Error('未识别到套装筛选确认按钮');
            clickCell(confirm, 'confirm-set-filter');
            if (!await waitFor('set-filter-applied', () => readFilterState('selection-footer') === 'active', 4000, 300)) throw new Error('套装筛选未应用');
            activeSet = setName;
            await applySort(target);
        },

        async find(target, canUse) {
            await scrollAt(312, 465, 1, 100, 'candidate-grid-top');
            let lastSelection = selectionKey(currentSelection(target, 'candidate-grid-initial'));
            for (let page = 0; page < 50; page++) {
                debug.event('candidate-page', { page: page + 1 });
                for (let row = 0; row < 5; row++) {
                    for (let col = 0; col < 4; col++) {
                        const pick = { x: 89 + col * 141, y: 194 + row * 167 };
                        const position = { page: page + 1, row: row + 1, column: col + 1 };
                        debug.event('candidate-cell', position);
                        clickCell(pick, 'select-candidate');
                        await sleep(150);
                        let current = currentSelection(target, 'candidate');
                        const firstRead = selectionKey(current);
                        if (!firstRead || firstRead === lastSelection) {
                            debug.event('candidate-recheck', { ...position, reason: firstRead ? 'same-detail' : 'unreadable-detail' });
                            await sleep(170);
                            current = currentSelection(target, 'candidate-recheck');
                        }
                        lastSelection = selectionKey(current);
                        if (!hasObservedMatch(current, target)) continue;
                        const usable = canUse(current);
                        debug.event('candidate-match', { usable, owner: current.owner });
                        if (usable) return current;
                    }
                }
                // Keep selection and cursor states consistent on both sides of the scroll.
                checkActive();
                moveMouseTo(312, 465);
                await sleep(60);
                const before = candidatePage();
                let moved = false;
                for (let attempt = 1; attempt <= 2 && !moved; attempt++) {
                    await scrollAt(312, 465, -1, 40, 'next-candidate-page');
                    moved = candidatePage() !== before;
                    debug.event('candidate-scroll-result', { page: page + 1, attempt, moved });
                }
                if (!moved) {
                    debug.event('candidate-search-end', { page: page + 1, reason: 'grid-unchanged' });
                    return null;
                }
            }
            debug.event('candidate-search-end', { page: 50, reason: 'page-limit' });
            return null;
        },

        async equip(target, canUse) {
            const current = await waitFor('verify-before-equip', () => {
                const selection = currentSelection(target, 'before-equip');
                return hasObservedMatch(selection, target) && canUse(selection) ? selection : null;
            }, 1100, 0);
            if (!current) throw new Error('操作前复核候选属性或装备归属失败');
            if (current.action.kind === '卸下') return false;
            clickCell(current.action, 'equip-candidate');
            const state = await waitFor('equip-or-exchange', () => {
                const current = currentSelection(target, 'after-equip');
                if (hasObservedMatch(current, target) && current.action.kind === '卸下') return { equipped: true };
                const dialog = ocr([430, 330, 1060, 470], 'exchange-dialog');
                const prompt = rows(dialog, 540, 400, 1380, 655).map(({ text }) => clean(text)).join('');
                const buttons = dialog.filter(({ y }) => y >= 710 && y <= 790);
                const confirm = locate(buttons.filter(({ x }) => x >= 970 && x <= 1360), ['确认', '确定']);
                const cancel = locate(buttons.filter(({ x }) => x >= 555 && x <= 950), ['取消']);
                const owner = /已被([^,。!?]+?)装备/.exec(prompt)?.[1] ?? null;
                if (confirm && cancel && /更换|交换|替换/.test(prompt) && (owner || /已装备|圣遗物/.test(prompt))) {
                    return { confirm, owner };
                }
                return null;
            }, 4000, 265);
            if (!state) throw new Error('替换后未识别到已装备状态或装备交换弹窗');
            if (state.equipped) return true;
            if (!canUse({ ...current, owner: state.owner ?? current.owner, action: { kind: '替换' } })) throw new Error('交换对象的归属无法核对');
            clickCell(state.confirm, 'confirm-exchange');
            if (!await waitFor('verify-exchange', () => {
                const current = currentSelection(target, 'after-exchange');
                return hasObservedMatch(current, target) && current.action.kind === '卸下';
            }, 4500, 265)) throw new Error('交换确认后未识别到目标圣遗物已装备');
            return true;
        },

        async readSummary(role) {
            press('ESCAPE');
            const targetName = ocrLabelPattern([role.name], false);
            if (!await waitFor('return-artifact-overview', () => targetName.test(readCharacter()?.name ?? ''), 3500, 240)) throw new Error('退出替换页后角色标题不符');
            const open = await waitFor('summary-entry', () => locate(ocr([1100, 75, 800, 673], 'summary-entry'), summaryTitle));
            if (!open) throw new Error('未识别到圣遗物详情入口');
            clickCell(open, 'open-summary');
            const cells = await waitFor('summary-panel', () => {
                const frame = ocr(summaryPanel, 'summary-panel');
                const sections = rows(frame, 185, 18, 420, 440);
                return locate(sections, ['基础属性']) && locate(sections, ['进阶属性']) ? frame : null;
            }, 4000, 240);
            if (!cells) throw new Error('未识别到已打开的圣遗物详情面板');
            const totals = readTotals(cells);
            const expectedLabels = Object.keys(role.artifactTotals);
            let unchanged = 0;
            for (let page = 0; page < 10 && expectedLabels.some(name => !Object.hasOwn(totals, name)); page++) {
                await scrollAt(1100, 680, -1, 8, 'summary-next-page');
                const additional = readTotals(ocr(summaryPanel, 'summary-panel-page'));
                const newEntries = Object.entries(additional).filter(([name]) => !Object.hasOwn(totals, name));
                Object.assign(totals, Object.fromEntries(newEntries));
                unchanged = newEntries.length ? 0 : unchanged + 1;
                if (unchanged >= 2) break;
            }
            return totals;
        },

        async closeSummary(role) {
            press('ESCAPE');
            const targetName = ocrLabelPattern([role.name], false);
            if (!await waitFor('close-summary', () => targetName.test(readCharacter()?.name ?? ''), 3000, 180)) {
                throw new Error('退出详情后角色标题不符');
            }
        },

        saveFailureImage() {
            const image = captureGameRegion();
            try {
                const mat = image.srcMat;
                const crop = image.deriveCrop(0, 0, mat.width, Math.floor(mat.height * 0.965));
                try {
                    if (!file.writeImageSync('debug-failure.png', crop.srcMat)) throw new Error('无法保存失败截图');
                } finally {
                    crop.dispose();
                }
            } finally {
                image.dispose();
            }
        },
    };
}
