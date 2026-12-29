# P1-11　火元素角色、天赋和命座

Status: needs-triage

## 给核对代理的任务

负责21 个角色条目，28 条角色效果。只读核对并返回报告，代码和测试由 P0 统一处理。按下表每个 ID 查一遍，优先处理会改变当前伤害或最优配装排名的疑点。已确认项可按 ID 合并报告，缺口、冲突和待决项逐条写。

简化模式比较同一代表技能一次命中的期望伤害。目标以预设或当前五件为基准，指定套装只约束仓库搜索。队友有预设时换套保留五件词条，跳过预设时只指定套装。等级、命座、天赋、武器及精炼从角色资料读取。仅对确实需要且缺失的来源面板提问，手填值为最终值。常用场景无需玩家调参。不要用手动默认值证明触发，也不要把编队顺序视为施放顺序。

## 需要查清的事

- 优先核对胡桃半血与战技，班尼特基础攻击、命座和领域，香菱辣椒拾取、旋火轮快照，玛薇卡战意，安柏蓄力、迪卢克爆发，夏沃蕾组队条件。
- 已有代表命中核对技能索引、伤害类型、反应、附魔、血线、层数、前后台与快照。其他角色只对有明确伤害用途的提出一条代表命中候选，注明依据和命中段。多种打法或没有合适命中时标待决，不自行指定。
- 逐项核对能给队友的技能、突破、命座与特殊身份。列出天赋等级来源、解锁门槛、触发行为、范围、受益人、持续和可取的来源面板。区分基础攻击与总攻击、前台与全队、直接伤害与独立反应。
- 已有武器或套装的触发规则交给对应组，只报与本角色相关的例外。目录没有列出的团队效果注明依据，不把零条目直接当成没有辅助能力。

**对照案例**　选择一个影响本元素常用配队的天赋或命座，给出刚好解锁前后、前后台切换或技能类型不符的对照。

## 可核对的依据

先看仓库的 `AGENTS.md`、`docs/dev/formula-scope.md`、`src/algorithms/simple-calculation.mjs`、`src/native/simple-calculation.mjs`。本组再查 src/algorithms/buff-groups/ownership.json、src/algorithms/buff-groups/index.mjs、beta-data/dsl-skill-names.json、kuutar_core/src/skills、kuutar_core/src/effects.json、kuutar_core/src/buffs/support.rs。目录原始字段在 `src/assets/_gen_*.js`，名称取自 `src/i18n/generated/zh-cn.json`。目录存在只说明有对应条目。不能访问仓库时明确写未核对源码，不虚构实现或引用。

## 交付格式

1. 先报覆盖数，按「已确认」「建议规则」「待拍板」「证据不足」「不适用」分组列出 ID。发现表外项单列。
2. 每个需要处理的条件复制以下格式。游戏机制事实与简化场景建议分开写。缺少依据的值留空，注明缺什么。对需要取舍的情形给选项和对结果的影响。
3. 给关键结论一个生效例和一个失效例，列出可独立复核的数值、表达式或预期生效名单。仅用合成输入。

```text
分组 P1-11 ｜对象 ID ｜效果 ID 或命中索引 ｜结论状态
触发者和触发动作 ｜受益者与前后台 ｜元素及伤害类型 ｜失效条件
所需字段及来源 ｜取值时点 ｜单位、层数与上限 ｜同类叠加或互斥
已有规则与证据（文件及定位或公开资料链接）
可自动推导的条件 ｜场景建议及理由 ｜仍需用户决定的具体问题
生效例和预期 ｜失效例和预期
```

## 逐项核对表

横线表示目录未列出配置字段。无字段的被动仍可能需要触发判断。

| 角色 ID | 角色 | 现有代表命中索引及名称 | 角色参数 | 技能参数 |
| --- | --- | --- | --- | --- |
| `AetherPyro` | 空-火 | 未开放 | `nightsoul_state, after_q, foreign_starfire_active` | — |
| `Amber` | 安柏 | 6 普通攻击·神射手 / 满蓄力瞄准射击 | `c6_active` | `manual_detonation` |
| `Bennett` | 班尼特 · 可选队友 | 16 美妙旅程 / 技能伤害 | — | — |
| `Dehya` | 迪希雅 | 未开放 | — | `c2_rate, c6_stack` |
| `Diluc` | 迪卢克 | 12 黎明 / 斩击伤害 | — | `pyro` |
| `Durin` | 杜林 | 未开放 | `transmutation, magical_mystery, auspice_smelting, c1_ratio, c2_active, c4_active, c6_active` | — |
| `HuTao` | 胡桃 | 7 普通攻击·往生秘传枪法 / 重击伤害 | `le_50` | `after_e` |
| `Klee` | 可莉 | 未开放 | — | `magus_medal, c4_on_field` |
| `Lyney` | 林尼 | 未开放 | `c2_stack, c4_rate` | `prop_stack, under_pyro, pyro_count` |
| `Thoma` | 托马 | 未开放 | — | — |
| `ManekinaPyro` | 奇偶·火 | 未开放 | — | `e_infusion` |
| `Xiangling` | 香菱 · 可选队友 | 16 旋火轮 / 旋火轮伤害 | — | — |
| `Xinyan` | 辛焱 | 未开放 | — | `shield_rate` |
| `Yanfei` | 烟绯 | 未开放 | — | `after_q` |
| `Yoimiya` | 宵宫 | 未开放 | `talent1_level` | `after_e` |
| `Chevreuse` | 夏沃蕾 | 未开放 | `talent1_rate, talent2_rate, c6_stack` | — |
| `Gaming` | 嘉明 | 未开放 | `hp_above50, c2_rate` | `pyro` |
| `Arlecchino` | 阿蕾奇诺 | 未开放 | `c6_ratio` | `bond_of_life` |
| `Mavuika` | 玛薇卡 | 19 燔天之时 / 技能伤害 | `talent1_rate, talent2_rate, fighting_spirit, c1_rate, c2_rate, c2_def_minus_rate, c6_def_minus_rate` | `after_q` |
| `Nicole` | 尼可 | 未开放 | `divine_blessing_active, ascended_blessing_active, magus_arcane_active, c2_extra_atk_active, c2_res_minus_active, c4_atk_buff_ratio, c6_def_ignore_active` | `c4_atk_buff_ratio` |
| `LuminePyro` | 荧-火 | 未开放 | `nightsoul_state, after_q, foreign_starfire_active` | — |

### 角色增益

| 效果 ID | 名称 | 来源 / 目录最低命座 | 配置字段 |
| --- | --- | --- | --- |
| `AmberC6` | 安柏-「疾如野火」 | Amber / 6 | — |
| `BennettQ` | 班尼特-「美妙旅程」 | Bennett / 0 · 已接 | `base_atk, c1, skill3` |
| `BennettC6` | 班尼特-「烈火与勇气」 | Bennett / 6 · 已接 | — |
| `HuTaoTalent1` | 胡桃-「蝶隐之时」 | HuTao / 0 | — |
| `KleeC1` | 可莉-「连环轰隆」 | Klee / 1 | `effect_active, hexerei_secret_rite` |
| `KleeC2` | 可莉-「破破弹片」 | Klee / 2 | — |
| `KleeC6` | 可莉-「火力全开」 | Klee / 6 | `is_self` |
| `ThomaTalent1` | 托马-「甲衣交叠」 | Thoma / 0 | `stack` |
| `ThomaC6` | 托马-「炽烧的至心」 | Thoma / 6 | — |
| `XianglingTalent2` | 香菱-「绝云朝天椒」 | Xiangling / 0 | — |
| `XianglingC1` | 香菱-「外酥里嫩」 | Xiangling / 1 · 已接 | — |
| `XianglingC6` | 香菱-「大龙卷旋火轮」 | Xiangling / 6 · 已接 | — |
| `XinyanC4` | 辛焱-「节奏的传染」 | Xinyan / 4 | — |
| `XinyanTalent2` | 辛焱-「这才是摇滚!」 | Xinyan / 0 | — |
| `YoimiyaTalent2` | 宵宫-「炎昼风物诗」 | Yoimiya / 0 | `talent1_stack` |
| `ChevreuseTalent1` | 夏沃蕾-「尖兵协同战法」 | Chevreuse / 0 | — |
| `ChevreuseTalent2` | 夏沃蕾-「纵阵武力统筹」 | Chevreuse / 0 | `hp` |
| `ChevreuseC6` | 夏沃蕾-「终结罪恶的追缉」 | Chevreuse / 6 | `stack` |
| `MavuikaTalent2` | 玛薇卡-「基扬戈兹」 | Mavuika / 0 | `fighting_spirit, c4_enabled` |
| `MavuikaC2` | 玛薇卡-C2「灰烬的代价」·焚曜之环 | Mavuika / 2 | — |
| `DurinTalent2` | 杜林-「光灵遵神数显现」 | Durin / 0 | `hexerei_secret_rite, effect_active, white_flame, reaction_element` |
| `DurinC1` | 杜林-「红土之逆」 | Durin / 1 | `atk, ratio` |
| `DurinC2` | 杜林-「无底之想」 | Durin / 2 | `effect_active, reaction_element` |
| `DurinC6` | 杜林-「双重诞生」 | Durin / 6 | — |
| `NicoleE` | 尼可-「虚己之赐」 | Nicole / 0 | `nicole_atk, e_level, ascended, c2` |
| `NicoleC2` | 尼可-「我要教导你，指引你应走的路」 | Nicole / 2 | `elements` |
| `NicoleC4` | 尼可-「向左或向右，无论你行往何方」 | Nicole / 4 | `nicole_atk, rate` |
| `NicoleC6` | 尼可-「这便是正确的道路，莫要彷徨」 | Nicole / 6 | `rate` |

最低命座取自归属表。0 只表示未设命座门槛，突破、技能等级、命中和场上条件仍需核对。
