# P1-12　冰元素角色、天赋和命座

Status: needs-triage

## 给核对代理的任务

负责25 个角色条目，46 条角色效果。只读核对并返回报告，代码和测试由 P0 统一处理。按下表每个 ID 查一遍，优先处理会改变当前伤害或最优配装排名的疑点。已确认项可按 ID 合并报告，缺口、冲突和待决项逐条写。

简化模式比较同一代表技能一次命中的期望伤害。目标以预设或当前五件为基准，指定套装只约束仓库搜索。队友有预设时换套保留五件词条，跳过预设时只指定套装。等级、命座、天赋、武器及精炼从角色资料读取。仅对确实需要且缺失的来源面板提问，手填值为最终值。常用场景无需玩家调参。不要用手动默认值证明触发，也不要把编队顺序视为施放顺序。

## 需要查清的事

- 优先核对申鹤点按长按、冰翎次数和前台，神里绫华冲刺，甘雨连续蓄力，凯亚和重云命中段，爱可菲与茜特菈莉队伍限制、双冰与冻结。空和荧的冰形态分别保留 ID。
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
分组 P1-12 ｜对象 ID ｜效果 ID 或命中索引 ｜结论状态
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
| `AetherCryo` | 空-冰 | 未开放 | `cold_glow_stacks, radiance_mode, c2_em_state` | `e_infusion` |
| `Aloy` | 埃洛伊 | 未开放 | — | `coil_count` |
| `Charlotte` | 夏洛蒂 | 未开放 | `talent2_fontaine_count, talent2_non_fontaine_count, c2_count, c2_rate` | — |
| `Chongyun` | 重云 | 10 灵刃·云开星落 / 技能伤害 | — | — |
| `Diona` | 迪奥娜 | 未开放 | `hp_below_50` | `hold` |
| `Escoffier` | 爱可菲 | 未开放 | `hydro_cryo_count, after_burst` | — |
| `Eula` | 优菈 | 未开放 | — | `lightfall_stack` |
| `Freminet` | 菲米尼 | 未开放 | `c4_stack, c6_stack` | `talent2_rate` |
| `Ganyu` | 甘雨 | 9 普通攻击·流天射术 / 霜华矢·霜华绽发伤害 | `talent2_rate` | `talent1_rate` |
| `Kaeya` | 凯亚 | 10 霜袭 / 技能伤害 | — | — |
| `KamisatoAyaka` | 神里绫华 | 12 神里流·霜灭 / 切割伤害 | `talent1_rate, talent2_rate` | `after_dash, use_c6` |
| `Layla` | 莱依拉 | 未开放 | `c4_enabled` | — |
| `Mika` | 米卡 | 未开放 | — | — |
| `Qiqi` | 七七 | 未开放 | `stellar_conduct_state` | — |
| `Rosaria` | 罗莎莉亚 | 未开放 | `e_from_behind` | — |
| `Shenhe` | 申鹤 · 可选队友 | 未开放 | — | — |
| `Skirk` | 丝柯克 | 未开放 | `death_crossing_stacks, team_has_hydro_cryo, c2_atk_bonus` | `cunning_stacks, seven_phase_mode, void_rift_count` |
| `Wriothesley` | 莱欧斯利 | 未开放 | `talent2_stack, stellar_conduct_state` | `under_chilling_penalty, c1_active` |
| `ManekinaCryo` | 奇偶·冰 | 未开放 | — | `e_infusion` |
| `Citlali` | 茜特菈莉 | 未开放 | `talent1_rate, c6_stack` | — |
| `Lohen` | 洛恩 | 未开放 | `talent_atk_buff_active, arcane_active, vie_count, c6_buff_active` | — |
| `Sandrone` | 桑多涅 | 未开放 | `stellar_base_active, em_conversion_active, c1_team_stellar, c6_elevate_active` | `c2_ray_stacks, prism_overcharge, burst_tactics_stacks` |
| `Odette` | 奥黛塔 | 未开放 | `radiance_mode, marvelous_splendor_stacks, snow_swan_dream, solo_dance_double` | — |
| `LumineCryo` | 荧-冰 | 未开放 | `cold_glow_stacks, radiance_mode, c2_em_state` | `e_infusion` |
| `Anastasya` | 安娜丝塔夏 | 未开放 | `protection, radiance, honors, burst_active` | — |

### 角色增益

| 效果 ID | 名称 | 来源 / 目录最低命座 | 配置字段 |
| --- | --- | --- | --- |
| `AloyTalent1` | 埃洛伊-「战斗覆盖」 | Aloy / 0 | — |
| `ChongyunTalent2` | 重云-「追冰剑诀」 | Chongyun / 0 | — |
| `DionaC6G50` | 迪奥娜-「猫尾打烊之时」 | Diona / 6 | — |
| `DionaC6StellarConduct` | 迪奥娜-「辉映·星烁」 | Diona / 6 | — |
| `QiqiTalent2StellarConduct` | 七七·七宝奉真（辉映·星烁） | Qiqi / 0 | — |
| `QiqiC6StellarConduct` | 七七六命·洞玄（直接星烁伤害） | Qiqi / 6 | `atk` |
| `EscoffierTalent3` | 爱可菲-「灵感浸入调味」 | Escoffier / 0 | `hydro_cryo_count` |
| `EscoffierC1` | 爱可菲-C1-「味蕾绽放的餐前旋舞」 | Escoffier / 1 | — |
| `EscoffierC2` | 爱可菲-C2-「鲜香味腴的炖煮艺术」 | Escoffier / 2 | `atk, rate` |
| `EulaE` | 优菈-「冰潮的涡旋」减抗 | Eula / 0 | `skill2` |
| `GanyuTalent2` | 甘雨-「天地交泰」 | Ganyu / 0 | — |
| `GanyuC1` | 甘雨-「饮露」 | Ganyu / 1 | — |
| `KamisatoAyakaC4` | 神里绫华-「盈缺流返」 | KamisatoAyaka / 4 | — |
| `RosariaTalent2` | 罗莎莉亚-「暗中支援的黯色」 | Rosaria / 0 | `crit` |
| `RosariaC6` | 罗莎莉亚-「代行裁判」 | Rosaria / 6 | — |
| `ShenheE` | 申鹤-「冰翎」 | Shenhe / 0 · 已接 | `atk, skill2` |
| `ShenheQ` | 申鹤-「神女遣灵真诀」减抗 | Shenhe / 0 · 已接 | `skill3` |
| `ShenheTalent1` | 申鹤-「大洞弥罗尊法」 | Shenhe / 0 · 已接 | `c2` |
| `ShenheTalent2` | 申鹤-「缚灵通真法印」 | Shenhe / 0 · 已接 | `t` |
| `AetherCryoTalent1` | 冰旅行者-「星耀祝礼·幻变冰镜」 | AetherCryo / 0 | `atk, radiance_mode` |
| `AetherCryoC2` | 冰旅行者-二命「嗡鸣的陨冰」 | AetherCryo / 2 | `stellar_triggered` |
| `AetherCryoC6` | 冰旅行者-六命「肃杀的熙冰」 | AetherCryo / 6 | `cold_glow_consumed, effect_active` |
| `Mika` | 米卡 -「灵风」 | Mika / 0 | `stack_talent2, rate_c6` |
| `LaylaC4` | 莱依拉-「星示昭明」 | Layla / 4 | `hp, rate` |
| `CitlaliTalent1` | 茜特菈莉-「五重天的寒雨」 | Citlali / 0 | `has_c2, rate` |
| `CitlaliC1` | 茜特菈莉-「四百星的芒刃」 | Citlali / 1 | `em` |
| `CitlaliC6` | 茜特菈莉-「原动天的密契」 | Citlali / 6 | `stack` |
| `LohenTalent2` | 洛恩-「戏言的杰作」 | Lohen / 0 | `rate` |
| `LohenC2` | 洛恩-「凡飞翔者，皆为靶标」 | Lohen / 2 | `rate` |
| `SandroneTalent1` | 桑多涅·星耀祝礼·唯理为光 | Sandrone / 0 | `atk` |
| `SandroneC1` | 桑多涅一命·鎏金未凋，夕暮已远 | Sandrone / 1 | — |
| `OdetteTalent1` | 奥黛塔-「星耀祝礼·银晓之舞」 | Odette / 0 | `atk, radiance_mode` |
| `OdetteMarvelousSplendor` | 奥黛塔-「华彩」 | Odette / 0 | `stacks` |
| `OdetteC2MarvelousSplendor` | 奥黛塔-「她想，我要见证雪鹄未见之梦」（华彩） | Odette / 2 | `stacks` |
| `OdetteC2SoloDance` | 奥黛塔-「她想，我要见证雪鹄未见之梦」（独舞倒影） | Odette / 2 | `radiance_mode` |
| `OdetteC4SnowSwanDream` | 奥黛塔-「向上，坠往恍惚、燃烧的蓝空」 | Odette / 4 | `burst_level` |
| `OdetteC6MarvelousSplendor` | 奥黛塔-「伸出手，触及苍穹永恒的面容」 | Odette / 6 | — |
| `LumineCryoTalent1` | 冰旅行者-「星耀祝礼·幻变冰镜」 | LumineCryo / 0 | `atk, radiance_mode` |
| `LumineCryoC2` | 冰旅行者-二命「嗡鸣的陨冰」 | LumineCryo / 2 | `stellar_triggered` |
| `LumineCryoC6` | 冰旅行者-六命「肃杀的熙冰」 | LumineCryo / 6 | `cold_glow_consumed, effect_active` |
| `AnastasyaBlessing` | 安娜丝塔夏－星耀祝礼·无染复临 | Anastasya / 0 | `atk` |
| `AnastasyaHonors` | 安娜丝塔夏－煌夜的明威（荣勋） | Anastasya / 0 | `honors, c1, c4` |
| `AnastasyaMercyBurst` | 安娜丝塔夏－致新世界 | Anastasya / 0 | `q_level` |
| `AnastasyaA4` | 安娜丝塔夏－未挽的悼亡 | Anastasya / 0 | — |
| `AnastasyaC2` | 安娜丝塔夏－致严冬，致同饮苦寒的人 | Anastasya / 2 | `protection` |
| `AnastasyaC6` | 安娜丝塔夏－仰望吧，无垢的黎明将升 | Anastasya / 6 | `protection` |

最低命座取自归属表。0 只表示未设命座门槛，突破、技能等级、命中和场上条件仍需核对。
