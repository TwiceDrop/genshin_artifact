export const slots = {
    flower: '生之花', plume: '死之羽', sands: '时之沙', goblet: '空之杯', circlet: '理之冠',
};

// Keys follow GOOD's stat names. Values are the strings shown in the game.
export const stats = {
    hp: '生命值', hp_: '生命值', atk: '攻击力', atk_: '攻击力', def: '防御力', def_: '防御力',
    eleMas: '元素精通', enerRech_: '元素充能效率', critRate_: '暴击率', critDMG_: '暴击伤害',
    heal_: '治疗加成', physical_dmg_: '物理伤害加成', anemo_dmg_: '风元素伤害加成',
    geo_dmg_: '岩元素伤害加成', electro_dmg_: '雷元素伤害加成', dendro_dmg_: '草元素伤害加成',
    hydro_dmg_: '水元素伤害加成', pyro_dmg_: '火元素伤害加成', cryo_dmg_: '冰元素伤害加成',
};

export const summaryLabels = new Set([
    ...Object.values(stats), '生命值上限', '受治疗加成', '护盾强效', ...['火', '水', '冰', '雷', '风', '岩', '草', '物理'].map(element =>
        element === '物理' ? '物理抗性' : `${element}元素抗性`),
]);

export function clean(text) {
    return text.normalize('NFKC').replace(/\s+/g, '');
}

export function displayValue(text) {
    const value = clean(text).replace(/^[+＋]/, '').replace(/(?<=\d),(?=\d{3}(?:\D|$))/g, '');
    if (/^(0|[1-9]\d*)$/.test(value)) return value;
    if (/^(0|[1-9]\d*)(?:\.\d)?%$/.test(value)) return /\./.test(value) ? value : value.replace('%', '.0%');
    return null;
}

export function matchesOcrValue(text, expected) {
    const number = String(expected).replace(/%$/, '').replace('.', '\\.?');
    return new RegExp(number).test(clean(text).replace(/,/g, ''));
}

function requireValue(condition, path, message) {
    if (!condition) throw new Error(`${path} ${message}`);
}

const named = value => typeof value === 'string' && clean(value).length > 0;
const integer = (value, min, max) => Number.isInteger(value) && min <= value && value <= max;
const subKeys = new Set(['hp', 'hp_', 'atk', 'atk_', 'def', 'def_', 'eleMas', 'enerRech_', 'critRate_', 'critDMG_']);
const mainKeys = {
    flower: ['hp'], plume: ['atk'], sands: ['hp_', 'atk_', 'def_', 'eleMas', 'enerRech_'],
    goblet: ['hp_', 'atk_', 'def_', 'eleMas', ...Object.keys(stats).filter(key => key.endsWith('_dmg_'))],
    circlet: ['hp_', 'atk_', 'def_', 'eleMas', 'critRate_', 'critDMG_', 'heal_'],
};

function checkStat(stat, keys, path, isSub = false) {
    requireValue(stat && keys.includes(stat.key), path, '词条类型无效');
    const value = stat.value;
    requireValue(typeof value === 'string' && displayValue(value) === value && value.endsWith('%') === stat.key.endsWith('_'),
        path, '需使用整数或保留一位小数的百分比字符串');
    if (isSub && Object.hasOwn(stat, 'hits')) requireValue(integer(stat.hits, 0, 5), path, '强化命中次数须为 0 至 5');
    if (isSub && Object.hasOwn(stat, 'pending')) requireValue(typeof stat.pending === 'boolean', path, '待激活须为布尔值');
}

export function parsePlan(text) {
    requireValue(named(text), 'plan.json', '不存在或内容为空');
    let plan;
    try {
        plan = JSON.parse(text.replace(/^\uFEFF/, ''));
    } catch (error) {
        throw new Error(`plan.json JSON 语法错误：${error.message}`);
    }
    requireValue(plan?.format === 'artifact-loadout' && plan.version === 1, 'plan.json', '需要 artifact-loadout version 1');
    requireValue(Array.isArray(plan.characters) && plan.characters.length, 'characters', '至少需要一个角色');
    const ids = new Set();
    const names = new Set();
    for (const [index, role] of plan.characters.entries()) {
        const path = `characters[${index}]`;
        requireValue(named(role?.id) && named(role.name), path, '需要角色 ID 和游戏界面显示名');
        requireValue(!ids.has(role.id) && !names.has(clean(role.name)), path, '角色 ID 和显示名须分别唯一');
        ids.add(role.id);
        names.add(clean(role.name));
        requireValue(Array.isArray(role.artifacts) && role.artifacts.length === 5, path, '需要五件圣遗物');
        const seen = new Set();
        for (const [i, item] of role.artifacts.entries()) {
            const location = `${path}.artifacts[${i}]`;
            requireValue(Object.hasOwn(slots, item?.slot) && !seen.has(item.slot), location, '部位无效或重复');
            seen.add(item.slot);
            requireValue(named(item.setName), location, '需要游戏内套装名称');
            requireValue(integer(item.rarity, 1, 5), location, '星级须为 1 至 5');
            requireValue(integer(item.level, 0, [0, 4, 4, 12, 16, 20][item.rarity]), location, '强化等级无效');
            checkStat(item.mainStat, mainKeys[item.slot], `${location}.mainStat`);
            requireValue(Array.isArray(item.subStats) && item.subStats.length <= 4, location, '副词条数量无效');
            const keys = new Set([item.mainStat.key]);
            for (const [j, stat] of item.subStats.entries()) {
                checkStat(stat, [...subKeys], `${location}.subStats[${j}]`, true);
                requireValue(!keys.has(stat.key), location, '主副词条类型重复');
                keys.add(stat.key);
            }
        }
        const totals = role.artifactTotals;
        requireValue(totals && typeof totals === 'object' && !Array.isArray(totals) && Object.keys(totals).length,
            path, '需要圣遗物详情面板的可见属性汇总');
        for (const [label, value] of Object.entries(totals)) {
            requireValue(summaryLabels.has(label) && typeof value === 'string' && displayValue(value) === value,
                `${path}.artifactTotals.${label}`, '面板名称或显示值无效');
        }
    }
    return plan;
}

export function artifactDifferences(observed, target) {
    if (!observed) return [{ field: 'artifact', expected: 'complete', observed: null }];
    const differences = [];
    const check = (field, expected, observed) => {
        if (expected !== observed) differences.push({ field, expected, observed: observed ?? null });
    };
    for (const field of ['rarity', 'level', 'slot']) check(field, target[field], observed[field]);
    check('setName', clean(target.setName), clean(observed.setName));
    check('mainStat.key', target.mainStat.key, observed.mainStat.key);
    check('mainStat.value', target.mainStat.value, observed.mainStat.value);
    check('subStats.length', target.subStats.length, observed.subStats.length);
    for (const stat of target.subStats) {
        const other = observed.subStats.find(sub => sub.key === stat.key);
        const field = `subStats.${stat.key}`;
        check(`${field}.value`, stat.value, other?.value);
        check(`${field}.pending`, Boolean(stat.pending), Boolean(other?.pending));
        if (Object.hasOwn(stat, 'hits')) check(`${field}.hits`, stat.hits, other?.hits);
    }
    return differences;
}

export const matchesArtifact = (observed, target) => artifactDifferences(observed, target).length === 0;

function summaryDifference(text, expected) {
    const percent = expected.endsWith('%');
    const units = percent ? 10 : 1;
    const target = Math.round(Number.parseFloat(expected) * units);
    // Generate the allowed display values in whole points or tenths of a percentage point.
    for (const difference of [0, -1, 1, -2, 2]) {
        const candidate = target + difference;
        if (candidate < 0) continue;
        const shown = percent ? `${(candidate / units).toFixed(1)}%` : String(candidate);
        if (matchesOcrValue(text, shown)) return difference;
    }
    return null;
}

export function assertTotals(observed, expected) {
    const tolerated = [];
    for (const [name, value] of Object.entries(expected)) {
        const actual = observed[name];
        const difference = summaryDifference(actual ?? '', value);
        if (difference === null) throw new Error(`属性汇总 ${name} 预期 ${value}，识别到 ${actual ?? '缺失'}`);
        if (difference !== 0) {
            const percent = value.endsWith('%');
            tolerated.push({ name, expected: value, observed: actual, difference: percent ? difference / 10 : difference, unit: percent ? '百分点' : '点' });
        }
    }
    for (const [name, value] of Object.entries(observed)) {
        if (!Object.hasOwn(expected, name) && /[1-9]/.test(value)) throw new Error(`属性汇总出现计划之外的属性 ${name} ${value}`);
    }
    return tolerated;
}
