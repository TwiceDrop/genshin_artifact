# P1-13　雷元素角色、天赋和命座

Status: needs-triage

## 给核对代理的任务

负责25 个角色条目，37 条角色效果。只读核对并返回报告，代码和测试由 P0 统一处理。按下表每个 ID 查一遍，优先处理会改变当前伤害或最优配装排名的疑点。已确认项可按 ID 合并报告，缺口、冲突和待决项逐条写。

简化模式比较同一代表技能一次命中的期望伤害。目标以预设或当前五件为基准，指定套装只约束仓库搜索。队友有预设时换套保留五件词条，跳过预设时只指定套装。等级、命座、天赋、武器及精炼从角色资料读取。仅对确实需要且缺失的来源面板提问，手填值为最终值。常用场景无需玩家调参。不要用手动默认值证明触发，也不要把编队顺序视为施放顺序。

## 需要查清的事

- 优先核对雷电将军愿力与战技，刻晴爆发末段，菲谢尔奥兹和魔导，丽莎长按层数，九条裟罗基础攻击与暴伤，伊安珊与星超导队友。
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
分组 P1-13 ｜对象 ID ｜效果 ID 或命中索引 ｜结论状态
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
| `AetherElectro` | 空(雷) | 未开放 | `amulet_active, c2_active` | — |
| `Beidou` | 北斗 | 未开放 | — | — |
| `Cyno` | 赛诺 | 未开放 | `c2_stack, after_q, stellar_conduct_state, c2_stellar_stack` | `under_judication` |
| `Dori` | 多莉 | 未开放 | — | `c6` |
| `Fischl` | 菲谢尔 | 10 夜巡影翼 / 奥兹攻击伤害 | `magus, overload_rate, electro_charged_rate, coordinated_attack_rate` | — |
| `Keqing` | 刻晴 | 18 天街巡游 / 最后一击伤害 | `talent2_rate` | `after_e` |
| `KujouSara` | 九条裟罗 | 未开放 | — | — |
| `KukiShinobu` | 久岐忍 | 未开放 | `hp_le_50, use_c6` | — |
| `Lisa` | 丽莎 | 12 苍雷 / 三层引雷长按伤害 | — | — |
| `RaidenShogun` | 雷电将军 | 12 奥义•梦想真说 / 梦想一刀基础伤害 | — | `under_e, resolve_stack` |
| `Razor` | 雷泽 | 未开放 | `e_stack, talent2_ratio, magus, c1_rate, c2_rate, c4_rate, c6_buff` | — |
| `ManekinaElectro` | 奇偶·雷 | 未开放 | — | `e_infusion` |
| `YaeMiko` | 八重神子 | 未开放 | `stellar_conduct_state, sakura_level` | `c4_q_buff` |
| `Clorinde` | 克洛琳德 | 未开放 | `talent1_stack, talent2_stack, c6_rate` | `bond_of_life` |
| `Sethos` | 赛索斯 | 未开放 | `c2_stack` | — |
| `Ororon` | 欧洛伦 | 未开放 | `c2_extra_stacks` | `c1_nightming` |
| `Iansan` | 伊安珊 | 未开放 | `talent1_rate` | — |
| `Varesa` | 瓦雷莎 | 未开放 | `talent1_rate, talent2_stack, passion` | — |
| `Ineffa` | 伊涅芙 | 未开放 | `em_bonus_active, moonelectro_relay_active` | — |
| `Flins` | 菲林斯 | 未开放 | `talent1_active, full_moon` | — |
| `Alyosha` | 阿罗夏 | 未开放 | `hunter_precision_stacks, stellar_conduct_state` | — |
| `LumineElectro` | 荧-雷 | 未开放 | `amulet_active, c2_active` | — |
| `Mitya` | 米提亚 | 未开放 | `core_mode, beacons, crit_stacks, on_field, polestar, field_hits` | — |
| `Valeriy` | 瓦列里 | 未开放 | `radiance, directive, momentum, shield_overflow, c2_active, c6_active, on_field` | — |
| `Danica` | 达妮卡 | 未开放 | `form, radiance, ode, burst_active, cleaning_stacks, order` | — |

### 角色增益

| 效果 ID | 名称 | 来源 / 目录最低命座 | 配置字段 |
| --- | --- | --- | --- |
| `BeidouC6` | 北斗-「北斗祓幽孽」 | Beidou / 6 | — |
| `BeidouC6StellarConduct` | 北斗-「辛映·星超导」 | Beidou / 6 | — |
| `FischlWitchEve` | 菲谢尔-「魔女的前夜礼·宵世幻奏」 | Fischl / 0 | `is_magical_secret_rite_active, overload_rate, electro_charged_rate, coordinated_attack_rate` |
| `CynoC1StellarConduct` | 赛诺-「立仪·俯览昼冥」偕日共升（辉映·星超导） | Cyno / 1 | — |
| `CynoC2StellarConduct` | 赛诺-「令仪·引谒归灵」（辉映·星超导） | Cyno / 2 | `stack, effect_active` |
| `IneffaMoonelectroRelay` | 伊涅芙-「月兆祝赐·象拟中继」 | Ineffa / 0 | `atk` |
| `IneffaTalent3` | 伊涅芙-「全相重构协议」 | Ineffa / 0 | `atk` |
| `IneffaC1` | 伊涅芙-「循环整流引擎」 | Ineffa / 1 | `atk` |
| `KujouSaraEOrQ` | 九条裟罗-「天狗咒雷」 | KujouSara / 0 | `base_atk, c6, skill2` |
| `FlinsTalent1` | 菲林斯-「月兆祝赐·旧世潜藏」 | Flins / 0 | `atk` |
| `FlinsC2` | 菲林斯-「渡越魍魉之墙」 | Flins / 2 | `full_moon` |
| `FlinsC6` | 菲林斯-「歌与亡者之舞」 | Flins / 6 | `full_moon` |
| `LisaTalent2` | 丽莎-「静电场力」 | Lisa / 0 | — |
| `RaidenShogunE` | 雷电将军-「雷罚恶曜之眼」 | RaidenShogun / 0 | `skill2, energy` |
| `RaidenShogunC4` | 雷电将军-「誓奉常道」 | RaidenShogun / 4 | — |
| `RazorC4` | 雷泽-「撕咬」 | Razor / 4 | — |
| `SethosC4` | 赛索斯-C4「真念鸵羽集」 | Sethos / 4 | — |
| `YaeMikoC1` | 八重神子-「野狐供真篇」 | YaeMiko / 1 | `effect_active, stellar_conduct` |
| `YaeMikoC2` | 八重神子-「望月吼哕声」 | YaeMiko / 2 | `sakura_level` |
| `YaeMikoC4` | 八重神子-「绯樱引雷章」 | YaeMiko / 4 | — |
| `DoriC4` | 多莉-「酌盈剂虚」 | Dori / 4 | `hp_below50, energy_below50` |
| `IansanTalent2` | 伊安珊-「动能标示」 | Iansan / 0 | `nightsoul, atk, skill_level, off_field_buff, training_buff` |
| `OroronC6` | 欧洛伦-C6「致深泉的颂赞」 | Ororon / 6 | `stack` |
| `AlyoshaHunterPrecision` | 阿罗夏-「猎者之准」 | Alyosha / 0 | `skill_level, stacks, stellar_conduct, c6, effect_active, recipient_on_field` |
| `ValeriyDirective` | 瓦列里·攻斥指令 | Valeriy / 0 | `atk, talent_level, ascended, momentum, radiance, recipient_on_field, active` |
| `ValeriyC2` | 瓦列里·伴随冲阵的队型 | Valeriy / 2 | `active` |
| `ValeriyC6` | 瓦列里·穿透敌阵的威能 | Valeriy / 6 | `active` |
| `MityaA1` | 米提亚·基准承压测验 | Mitya / 0 | `constellation, ascension, core_mode, beacons` |
| `MityaStellarBlessing` | 米提亚·星耀祝礼·极密协议 | Mitya / 0 | `em` |
| `MityaC1` | 米提亚·缺位寻踪的观察者 | Mitya / 1 | `constellation, core_mode, recipient_on_field` |
| `MityaC2` | 米提亚·惰性之外的沉寂物 | Mitya / 2 | `constellation, core_mode, polestar, recipient_on_field` |
| `MityaC6` | 米提亚·元素阶跃的理之门 | Mitya / 6 | `constellation` |
| `DanicaBlessing` | 达妮卡－星耀祝礼·纤毫不遗 | Danica / 0 | `atk` |
| `DanicaAnchor` | 达妮卡－古海浪的咏歌 | Danica / 0 | `radiance` |
| `DanicaGuardBurst` | 达妮卡－净世卫仪（御前护卫） | Danica / 0 | `atk, q_level, c1` |
| `DanicaOde` | 达妮卡－炽流砂的静心（祝歌） | Danica / 2 | `atk, ode` |
| `DanicaC6` | 达妮卡－醒于晨前之星 | Danica / 6 | `atk, anchor, form, recipient_on_field` |

最低命座取自归属表。0 只表示未设命座门槛，突破、技能等级、命中和场上条件仍需核对。
