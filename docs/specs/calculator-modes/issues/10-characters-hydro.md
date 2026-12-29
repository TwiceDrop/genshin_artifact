# P1-10　水元素角色、天赋和命座

Status: needs-triage

## 给核对代理的任务

负责20 个角色条目，27 条角色效果。只读核对并返回报告，代码和测试由 P0 统一处理。按下表每个 ID 查一遍，优先处理会改变当前伤害或最优配装排名的疑点。已确认项可按 ID 合并报告，缺口、冲突和待决项逐条写。

简化模式比较同一代表技能一次命中的期望伤害。目标以预设或当前五件为基准，指定套装只约束仓库搜索。队友有预设时换套保留五件词条，跳过预设时只指定套装。等级、命座、天赋、武器及精炼从角色资料读取。仅对确实需要且缺失的来源面板提问，手填值为最终值。常用场景无需玩家调参。不要用手动默认值证明触发，也不要把编队顺序视为施放顺序。

## 需要查清的事

- 优先核对那维莱特不同水反应、命座与生命变化，夜兰前台增伤时点和四命人数，行秋二命，达达利亚近战爆发，沃雅妮莎一破、治疗和星扩散，芙宁娜气氛值、莫娜星异。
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
分组 P1-10 ｜对象 ID ｜效果 ID 或命中索引 ｜结论状态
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
| `AetherHydro` | 空(水) | 未开放 | `suffusion, hp_consumed` | — |
| `Barbara` | 芭芭拉 | 未开放 | — | — |
| `Candace` | 坎蒂丝 | 未开放 | `c2_rate` | `crown` |
| `Furina` | 芙宁娜 | 未开放 | `c2_overflow, q_enable, q_fanfare` | `hp_above50_count, c6_after_e, c6_pneuma` |
| `KamisatoAyato` | 神里绫人 | 未开放 | — | `e_stack, in_q` |
| `Mona` | 莫娜 | 未开放 | — | `c6_charged_stack, c6_omen` |
| `Neuvillette` | 那维莱特 | 4 普通攻击·如水从平 / 重击·衡平推裁持续伤害 | `current_hp` | `talent1_stack` |
| `Nilou` | 妮露 | 未开放 | `golden_rate` | — |
| `SangonomiyaKokomi` | 珊瑚宫心海 | 未开放 | — | `after_q` |
| `Tartaglia` | 达达利亚 | 24 极恶技·尽灭闪 / 技能伤害·近战 | — | — |
| `ManekinaHydro` | 奇偶·水 | 未开放 | — | `e_infusion` |
| `Xingqiu` | 行秋 · 可选队友 | 17 古华剑·裁雨留虹 / 剑雨伤害 | — | `c4` |
| `Yelan` | 夜兰 · 可选队友 | 13 渊图玲珑骰 / 玄掷玲珑伤害 | `team_element_count` | — |
| `Sigewinne` | 希格雯 | 未开放 | `c6_rate` | — |
| `Mualani` | 玛拉妮 | 未开放 | `talent2_stack` | — |
| `Aino` | 爱诺 | 未开放 | `c6_enable, full_moon` | — |
| `Dahlia` | 塔利雅 | 未开放 | — | — |
| `Columbina` | 哥伦比娅 | 未开放 | `p1_max_hp_stack, p3_active, p2_stacks, lunar_domain_active, gravity_type, has_verdant_dew, c2_active, c4_active, c6_active` | — |
| `Vodyanitsa` | 沃雅妮莎 · 可选队友 | 未开放 | `e_active, song_active, ordinary_mode, c1_active, c2_active, c4_stacks, on_field` | `low_hp_heal` |
| `LumineHydro` | 荧-水 | 未开放 | `suffusion, hp_consumed` | — |

### 角色增益

| 效果 ID | 名称 | 来源 / 目录最低命座 | 配置字段 |
| --- | --- | --- | --- |
| `AinoC1` | 爱诺-C1「灰与力场的平衡理论」 | Aino / 1 | — |
| `AinoC6` | 爱诺-C6「天才之为构造之责任」 | Aino / 6 | `full_moon, recipient_on_field` |
| `ColumbinaP1` | 哥伦比娅-「月兆祝赐·借汝月光」 | Columbina / 0 | `hp` |
| `ColumbinaQ` | 哥伦比娅-「万古潮汐·月之领域」 | Columbina / 0 | `level, domain_active` |
| `ColumbinaC2` | 哥伦比娅-「为夜增辉，与君遥伴」 | Columbina / 2 | `hp, type_index, full_moon, recipient_on_field, lunar_brilliance_active` |
| `ColumbinaConstellation` | 哥伦比娅-「多重之月擢升」 | Columbina / 0 | `constellation` |
| `ColumbinaC6` | 哥伦比娅-「夜昏且暗，且随月光」 | Columbina / 6 | `elements, domain_active` |
| `MonaQ` | 莫娜-「星异」 | Mona / 0 | `skill3, c4, c4_magus` |
| `MonaC1` | 莫娜-「沉没的预言」 | Mona / 1 | `off_field` |
| `MonaC2` | 莫娜-「星月的连珠」 | Mona / 2 | — |
| `MonaMagusGlow` | 莫娜-「水星天的辉光」（魔导·秘仪） | Mona / 0 | `stack` |
| `XingqiuC2` | 行秋-「天青现虹」 | Xingqiu / 2 · 已接 | — |
| `YelanTalent2` | 夜兰-「妙转随心」 | Yelan / 0 · 已接 | `secs` |
| `YelanC4` | 夜兰-「诓惑者，接树移花」 | Yelan / 4 · 已接 | `count` |
| `KamisatoAyatoQ` | 神里绫人-「水囿」 | KamisatoAyato / 0 | `skill_level` |
| `FurinaQ` | 芙宁娜-「万众狂欢」 | Furina / 0 | `skill_level, fanfare_value` |
| `NilouTalent1` | 妮露-「折旋落英之庭」 | Nilou / 0 | — |
| `NilouTalent2` | 妮露-「翩舞永世之梦」 | Nilou / 0 | `hp` |
| `NilouC2` | 妮露-「星天的花雨」 | Nilou / 2 | `hydro, dendro` |
| `CandaceQ` | 坎蒂丝-「赤冕祝祷」 | Candace / 0 | — |
| `CandaceTalent2` | 坎蒂丝-「漫沙陨穹」 | Candace / 0 | `hp` |
| `VodyanitsaE` | 沃雅妮莎-「宣叙·晨声纷流」 | Vodyanitsa / 0 · 已接 | `e_level` |
| `VodyanitsaA4` | 沃雅妮莎-「十二弦的泪歌」 | Vodyanitsa / 0 · 已接 | `hp, on_field, ordinary_mode` |
| `VodyanitsaC1` | 沃雅妮莎-「聚光灯下的水华」 | Vodyanitsa / 1 · 已接 | `hp, constellation` |
| `VodyanitsaC2` | 沃雅妮莎-「穿彻风雪的余响」 | Vodyanitsa / 2 · 已接 | `constellation, on_field, ordinary_mode` |
| `VodyanitsaC6` | 沃雅妮莎-「永不落幕的盛歌」 | Vodyanitsa / 6 · 已接 | `constellation` |
| `VodyanitsaA1` | 沃雅妮莎-「最后的塑诗者」 | Vodyanitsa / 0 | — |

最低命座取自归属表。0 只表示未设命座门槛，突破、技能等级、命中和场上条件仍需核对。
