# P1-14　风元素角色、天赋和命座

Status: needs-triage

## 给核对代理的任务

负责22 个角色条目，28 条角色效果。只读核对并返回报告，代码和测试由 P0 统一处理。按下表每个 ID 查一遍，优先处理会改变当前伤害或最优配装排名的疑点。已确认项可按 ID 合并报告，缺口、冲突和待决项逐条写。

简化模式比较同一代表技能一次命中的期望伤害。目标以预设或当前五件为基准，指定套装只约束仓库搜索。队友有预设时换套保留五件词条，跳过预设时只指定套装。等级、命座、天赋、武器及精炼从角色资料读取。仅对确实需要且缺失的来源面板提问，手填值为最终值。常用场景无需玩家调参。不要用手动默认值证明触发，也不要把编队顺序视为施放顺序。

## 需要查清的事

- 优先核对万叶实际扩散和二命领域，砂糖两条魔导天赋、六命染色、精通传递，珐露珊、闲云、星扩散。区分元素转化和扩散。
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
分组 P1-14 ｜对象 ID ｜效果 ID 或命中索引 ｜结论状态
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
| `AetherAnemo` | 空-风 | 未开放 | — | — |
| `Faruzan` | 珐露珊 | 未开放 | `q_ratio` | `talent2_ratio` |
| `Ifa` | 伊法 | 未开放 | `p3_active, c4_active, rescue_essentials` | — |
| `Jahoda` | 雅珂达 | 未开放 | `p2_pyro, p2_hydro, p3_active, c6_active` | — |
| `Jean` | 琴 | 未开放 | — | — |
| `KaedeharaKazuha` | 枫原万叶 · 可选队友 | 未开放 | — | `after_e_or_q` |
| `Lynette` | 琳妮特 | 未开放 | `talent1_rate, talent1_count, talent2_rate` | — |
| `Sayu` | 早柚 | 未开放 | — | — |
| `ShikanoinHeizou` | 鹿野院平藏 | 未开放 | — | — |
| `Sucrose` | 砂糖 · 可选队友 | 未开放 | — | — |
| `Varka` | 法尔伽 | 未开放 | `swirl_stacks, p2_config, p2_rate, infused_element, c1_rate, c4_bonus` | — |
| `Venti` | 温迪 | 未开放 | `song_of_time_rate, c6_crit_dmg` | `wind_active` |
| `Wanderer` | 流浪者 | 未开放 | `e_pyro, e_cryo` | `e_enabled, e_hydro, sdpoints` |
| `ManekinaAnemo` | 奇偶·风 | 未开放 | — | `e_infusion` |
| `Xiao` | 魈 | 未开放 | — | `after_q, talent1_stack, talent2_stack` |
| `Xianyun` | 闲云 | 未开放 | `talent1_stack, talent2_rate, butianti_count` | — |
| `Chasca` | 恰斯卡 | 未开放 | `element_count, c6_rate` | `element_count, c6_rate` |
| `Lanyan` | 蓝砚 | 未开放 | — | — |
| `YumemizukiMizuki` | 梦见月瑞希 | 未开放 | `talent2_rate, enhanced_state, c1_reaction_active` | — |
| `Prune` | 布伦妮 | 未开放 | `arcane_atk_active, arcane_swirl_atk_active, a4_active, c2_hunt_active, c2_hit_stack, c6_buff_active` | — |
| `Vesna` | 薇斯纳 | 未开放 | `stance, radiance, disciplinary_stacks, anemo_cryo_count, other_count` | — |
| `LumineAnemo` | 荧-风 | 未开放 | — | — |

### 角色增益

| 效果 ID | 名称 | 来源 / 目录最低命座 | 配置字段 |
| --- | --- | --- | --- |
| `JeanC4` | 琴-「蒲公英的国土」 | Jean / 4 | — |
| `KaedeharaKazuhaTalent2` | 枫原万叶-「风物之诗咏」 | KaedeharaKazuha / 0 · 已接 | `element, em` |
| `KaedeharaKazuhaC2` | 枫原万叶-「山岚残芯」 | KaedeharaKazuha / 2 · 已接 | — |
| `SucroseTalent1` | 砂糖-「触媒置换术」 | Sucrose / 0 · 已接 | — |
| `SucroseTalent2` | 砂糖-「小小的慧风」 | Sucrose / 0 · 已接 | `em` |
| `SucroseTalentMagusE` | 砂糖-「魔导·秘仪」（小型风灵） | Sucrose / 0 | — |
| `SucroseTalentMagusQ` | 砂糖-「魔导·秘仪」（大型风灵） | Sucrose / 0 | — |
| `SucroseC6` | 砂糖-「混元熵增论」 | Sucrose / 6 · 已接 | `element, magus` |
| `VentiC2` | 温迪-「眷恋的泠风」 | Venti / 2 | — |
| `VentiC6` | 温迪-「抗争的暴风」 | Venti / 6 | `is_convert, element` |
| `VentiSongOfTime` | 温迪-「魔女的前夜礼·颂时风若」 | Venti / 0 | `rate` |
| `VentiTalentFreedom` | 温迪-「自由的凛风」（魔导·秘仪） | Venti / 0 | — |
| `ShikanoinHeizouTalent2` | 鹿野院平藏-因由勘破 | ShikanoinHeizou / 0 | — |
| `FaruzanQ` | 法露珊 - 「抟风秘道」 | Faruzan / 0 | `base_atk, q_level, rate_q1, rate_q2, rate_talent2, enable_c6` |
| `XianyunTalent1` | 闲云-「霜翎高逐祥风势」 | Xianyun / 0 | `stack` |
| `XianyunTalent2` | 闲云-「细想应是洞中仙」 | Xianyun / 0 | `rate, c2, atk` |
| `YumemizukiMizukiC1` | 梦见月瑞希-「宿雾若水遥」 | YumemizukiMizuki / 1 | `em` |
| `YumemizukiMizukiC2` | 梦见月瑞希-「缠忆君影梦相见」 | YumemizukiMizuki / 2 | `em` |
| `YumemizukiMizukiC6` | 梦见月瑞希-「慕念萦心间」 | YumemizukiMizuki / 6 | — |
| `YumemizukiMizukiE` | 梦见月瑞希-「秋沙歌枕巡礼」 | YumemizukiMizuki / 0 | `em, skill_level` |
| `YumemizukiMizukiEnhancedEM` | 梦见月瑞希-「廓然梦生」 | YumemizukiMizuki / 0 | `em` |
| `IfaTalent2` | 伊法-「救援要义」 | Ifa / 0 | `rescue_essentials, effect_active` |
| `JahodaTalent2` | 雅珂达-「蜜莓的嘉赏」 | Jahoda / 0 | — |
| `JahodaC6` | 雅珂达-「最渺小的幸运」 | Jahoda / 6 | — |
| `PruneTalent1` | 布伦妮-「魔女的前夜礼·寻魔之誓」 | Prune / 0 | `rate` |
| `PruneTalent2` | 布伦妮-「振铃同心」 | Prune / 0 | `prune_atk, rate` |
| `PruneC6` | 布伦妮-「故事结尾在这儿」 | Prune / 6 | `rate` |
| `VesnaTalent1` | 薇斯纳·突破被动·星扩散基础伤害 | Vesna / 0 | `atk, coverage` |

最低命座取自归属表。0 只表示未设命座门槛，突破、技能等级、命中和场上条件仍需核对。
