import { clean, displayValue, matchesOcrValue, slots, stats, summaryLabels } from './plan.js';

const labels = [...new Set(Object.values(stats))].sort((a, b) => b.length - a.length);
const summaryNames = [...summaryLabels].sort((a, b) => b.length - a.length);
const slotKeys = Object.fromEntries(Object.entries(slots).map(([key, name]) => [name, key]));
const escapeText = text => clean(text).replace(/[.*+?^{}$()|[\]\\]/g, '\\$&');
const punctuation = '[\\p{P}\\p{S}]*';
const characterWord = '\\p{L}[\\p{L}\\p{N}·_-]*';
const statLabel = new RegExp('^(' + labels.map(escapeText).join('|') + ')', 'u');
const summaryLabel = new RegExp('(' + summaryNames.map(escapeText).join('|') + ')' + punctuation + '$', 'u');
const slotLabel = ocrLabelPattern(Object.values(slots));
const actionLabel = ocrLabelPattern(['卸下', '装备', '替换']);
const headerLabel = new RegExp('^' + punctuation + '(?:火|水|冰|雷|风|岩|草)元素[/|丨·]?(' + characterWord + ')?' + punctuation + '$', 'u');
const characterLabel = new RegExp('^' + punctuation + '(' + characterWord + ')' + punctuation + '$', 'u');
const ownerLabel = new RegExp('^' + punctuation + '(' + characterWord + ')已装备' + punctuation + '$', 'u');
const pendingSuffix = /\(待激活\)$/;

export function ocrLabelPattern(names, allowPunctuation = true) {
    const padding = allowPunctuation ? punctuation : '';
    return new RegExp('^' + padding + '(' + names.map(escapeText).join('|') + ')' + padding + '$', 'u');
}

function setNameCharacters(name) {
    return [...clean(name)].map(character => {
        if (/[黄黃]/.test(character)) return '[黄黃]';
        if (character === '烬') return '[烬炽炊]';
        return escapeText(character);
    });
}

export function setFilterMatcher(name) {
    const characters = setNameCharacters(name);
    const length = characters.length;
    const exact = new RegExp('^' + characters.join('') + '(?:\\d+)?$');
    const minimum = Math.min(length, Math.max(2, length - 2));
    const appearances = new Map();
    for (const character of characters) {
        appearances.set(character, (appearances.get(character) ?? 0) + 1);
    }
    const patterns = [...appearances].map(([character, count]) => ({ count, pattern: new RegExp(character, 'gu') }));
    return text => {
        const value = clean(text);
        if (exact.test(value)) return length + 1;
        const matched = patterns.reduce((total, { count, pattern }) =>
            total + Math.min(count, value.match(pattern)?.length ?? 0), 0);
        return matched >= minimum ? matched : 0;
    };
}

export function rows(cells, x1, y1, x2, y2) {
    const lines = [];
    const selected = cells.filter(({ x, y }) => x >= x1 && x <= x2 && y >= y1 && y <= y2).sort((a, b) => a.y - b.y);
    for (const cell of selected) {
        const last = lines.at(-1);
        if (last && cell.y - last.y <= 9) last.cells.push(cell);
        else lines.push({ y: cell.y, cells: [cell] });
    }
    return lines.map(line => ({ y: line.y, text: line.cells.sort((a, b) => a.x - b.x).map(cell => cell.text).join('') }));
}

export function characterHeader(cells) {
    const text = rows(cells, 90, 8, 475, 86).map(row => clean(row.text)).join('');
    const match = headerLabel.exec(text);
    if (!match || (!match[1] && !/[/|丨·][\p{P}\p{S}]*$/u.test(text))) return null;
    return { name: match[1] ?? null, text };
}

export function characterAttributeName(cells) {
    const levels = rows(cells, 1450, 195, 1810, 251);
    if (!levels.some(({ text }) => /^[\p{P}\p{S}]*等级\d{1,3}[/|丨]\d{1,3}[\p{P}\p{S}]*$/u.test(clean(text)))) return null;
    const titles = rows(cells, 1450, 118, 1800, 175);
    const name = titles.length === 1 ? clean(titles[0].text) : '';
    return characterLabel.exec(name)?.[1] ?? null;
}

function readStat(text, expected, sub = false) {
    const circled = /[①②③④⑤]/.exec(text)?.[0];
    let data = clean(text.replace(/[①②③④⑤]/g, '')).replace(/^[•·●・:]+/, '');
    let hits = circled ? '①②③④⑤'.indexOf(circled) + 1 : undefined;
    if (sub) {
        const count = /^([1-5])(?=\p{L})|\(([0-5])\)$/u.exec(data);
        if (count) {
            hits = Number(count[1] ?? count[2]);
            data = data.replace(count[0], '');
        }
    }
    const pending = pendingSuffix.test(data);
    if (pending) data = data.replace(pendingSuffix, '');
    const label = statLabel.exec(data)?.[1];
    if (!label) return null;
    const rawValue = data.slice(label.length);
    const matches = expected.filter(stat => stats[stat.key] === label && matchesOcrValue(rawValue, stat.value));
    if (matches.length === 1) {
        const { key, value } = matches[0];
        return { key, value, ...(sub && { pending, hits }) };
    }
    const value = displayValue(rawValue);
    if (!value || !matchesOcrValue(rawValue, value)) return null;
    const key = Object.keys(stats).find(id => stats[id] === label && /%$/.test(value) === /_$/.test(id));
    return key ? { key, value, ...(sub && { pending, hits }) } : null;
}

export function readArtifact(cells, rarity, target) {
    const setName = clean(target.setName);
    const setLine = new RegExp('^' + punctuation + setNameCharacters(setName).join('') + '(?::\\(\\d\\))?' + punctuation + '$', 'u');
    const slotName = rows(cells, 1430, 145, 1730, 206).map(({ text }) => slotLabel.exec(clean(text))?.[1]).find(Boolean);
    const slot = slotKeys[slotName];
    const mainStat = readStat(rows(cells, 1425, 207, 1905, 271).map(row => row.text).join(''), [target.mainStat]);
    const levelLine = rows(cells, 1425, 300, 1580, 346).find(row => /\d/.test(clean(row.text)));
    const body = rows(cells, 1420, 346, 1850, 545);
    const setIndex = body.findIndex(({ text }) => setLine.test(clean(text)));
    const level = levelLine
        ? (matchesOcrValue(levelLine.text, target.level) ? target.level : Number(/\d+/.exec(clean(levelLine.text))[0]))
        : null;
    const subStats = setIndex < 0 ? [] : body.slice(0, setIndex).map(row => readStat(row.text, target.subStats, true));
    const detail = { slot: slot ?? null, setName: setIndex < 0 ? null : setName, expectedSet: setName, mainStat, level, subStats, rarity, body };
    const validSubs = subStats.every(Boolean) && new Set(subStats.map(stat => stat?.key)).size === subStats.length;
    return { artifact: slot && mainStat && level !== null && setIndex >= 0 && rarity && validSubs ? detail : null, detail };
}

export function selectionInfo(cells) {
    let action;
    for (const cell of cells) {
        const { text, x, y } = cell;
        if (x < 1460 || x > 1700 || y < 980 || y > 1060) continue;
        const kind = actionLabel.exec(clean(text))?.[1];
        if (kind) {
            action = { ...cell, kind };
            break;
        }
    }
    const owner = rows(cells, 1480, 888, 1850, 967)
        .map(({ text }) => ownerLabel.exec(clean(text))?.[1]).find(Boolean);
    return { action, owner: owner ?? null };
}

export function readTotals(cells) {
    const result = {};
    const values = rows(cells, 1160, 50, 1390, 1072);
    for (const { text, y } of rows(cells, 245, 50, 620, 1072)) {
        const name = summaryLabel.exec(clean(text))?.[1];
        if (!name) continue;
        const valueRow = values.find(row => Math.abs(row.y - y) <= 9);
        const rawValue = clean(valueRow?.text ?? '');
        if (!/\d/.test(rawValue) || Object.hasOwn(result, name)) throw new Error(`无法完整辨认圣遗物详情行 ${name}`);
        const value = displayValue(rawValue);
        result[name] = value && matchesOcrValue(rawValue, value) ? value : rawValue;
    }
    return result;
}
