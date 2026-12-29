# P1-15　岩元素角色、天赋和命座

Status: needs-triage

## 给核对代理的任务

负责17 个角色条目，29 条角色效果。只读核对并返回报告，代码和测试由 P0 统一处理。按下表每个 ID 查一遍，优先处理会改变当前伤害或最优配装排名的疑点。已确认项可按 ID 合并报告，缺口、冲突和待决项逐条写。

简化模式比较同一代表技能一次命中的期望伤害。目标以预设或当前五件为基准，指定套装只约束仓库搜索。队友有预设时换套保留五件词条，跳过预设时只指定套装。等级、命座、天赋、武器及精炼从角色资料读取。仅对确实需要且缺失的来源面板提问，手填值为最终值。常用场景无需玩家调参。不要用手动默认值证明触发，也不要把编队顺序视为施放顺序。

## 需要查清的事

- 优先核对钟离盾与爆发，希诺宁采样及二命，五郎人数，云堇防御与普攻，结晶拾取及月结晶。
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
分组 P1-15 ｜对象 ID ｜效果 ID 或命中索引 ｜结论状态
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
| `AetherGeo` | 空(岩) | 未开放 | `c1_active` | — |
| `Albedo` | 阿贝多 | 未开放 | `magus, enemy_le_50, own_fumo, chalk_rate, isotoma_team_rate, fumo_team_rate, c1, fatal_count, c4_rate, c6_rate` | — |
| `AratakiItto` | 荒泷一斗 | 未开放 | — | `after_q` |
| `Gorou` | 五郎 | 未开放 | — | — |
| `Ningguang` | 凝光 | 未开放 | `talent2_rate` | — |
| `Noelle` | 诺艾尔 | 未开放 | — | `after_q` |
| `ManekinaGeo` | 奇偶·岩 | 未开放 | — | `e_infusion` |
| `Yunjin` | 云堇 | 未开放 | — | — |
| `Zhongli` | 钟离 · 可选队友 | 14 天星 / 技能伤害 | `talent1_stack` | — |
| `Navia` | 娜维娅 | 未开放 | `talent2_character_count` | `shard_count, strike11, after_e` |
| `Chiori` | 千织 | 未开放 | `talent2` | — |
| `Kachina` | 卡齐娜 | 未开放 | `talent1_rate` | — |
| `Xilonen` | 希诺宁 | 未开放 | `sampler_geo, sampler_cryo, sampler_pyro, sampler_hydro, sampler_electro, talent1_rate, talent2_rate` | `nightsoul` |
| `Zibai` | 兹白 | 未开放 | `interval_mode, talent1_enabled, other_geo, hydro, kick2_rate, c1_rate, c2_talent2_rate, c4_rate, c6_light_excess` | `c1_rate` |
| `Linnea` | 莉奈娅 | 未开放 | `talent1_enabled, talent2_mode, talent3_enabled, c1_record_mooncrystallize_rate, c1_record_mega_layers, c2_geo_hydro_crit_damage_rate, c2_mega_crit_damage_rate, c4_mode, c4_rate, c6_full_moon` | `c1_record_mooncrystallize_rate, c1_record_mega_layers` |
| `Illuga` | 叶洛亚 | 未开放 | `team_hydro_geo_count, q_buff_active, p2_buff_active, full_moon` | — |
| `LumineGeo` | 荧-岩 | 未开放 | `c1_active` | — |

### 角色增益

| 效果 ID | 名称 | 来源 / 目录最低命座 | 配置字段 |
| --- | --- | --- | --- |
| `AlbedoTalent2` | 阿贝多-「瓶中人的天慧」 | Albedo / 0 | — |
| `AlbedoC4` | 阿贝多-「神性之陨」 | Albedo / 4 | `rate_plunging, rate_impact` |
| `AlbedoC6` | 阿贝多-「无垢之土」 | Albedo / 6 | — |
| `AlbedoWitchEve` | 阿贝多-「魔女的前夜礼·白芒之书」 | Albedo / 0 | `isotoma_team_rate, fumo_team_rate, def` |
| `AratakiIttoC4` | 荒泷一斗-「奉行牢狱，茶饭之所」 | AratakiItto / 4 | — |
| `GorouE1` | 五郎-「大将旗指物」-1 | Gorou / 0 | `skill2` |
| `GorouE3` | 五郎-「大将旗指物」-3 | Gorou / 0 | — |
| `GorouTalent1` | 五郎-「不畏风雨」 | Gorou / 0 | — |
| `GorouC6` | 五郎-「犬勇•忠如山」 | Gorou / 6 | `level` |
| `NingguangTalent2` | 凝光-「储之千日，用之一刻」 | Ningguang / 0 | — |
| `YunjinQ` | 云堇-「飞云旗阵」 | Yunjin / 0 | `skill3, def, talent2, ele_count` |
| `YunjinC2` | 云堇-「诸般切末」 | Yunjin / 2 | — |
| `ZhongliShield` | 钟离-「玉璋护盾」 | Zhongli / 0 · 已接 | — |
| `KachinaC4` | 卡齐娜-「敌人越多，越要小心」 | Kachina / 4 | `character_count, rate` |
| `XilonenE` | 希诺宁-「音火锻淬」 | Xilonen / 0 | `elements, skill_level` |
| `XilonenC2` | 希诺宁-「献予灼原的五重奏」 | Xilonen / 2 | `elements` |
| `XilonenC4` | 希诺宁-「荣花之赐」 | Xilonen / 4 | `def` |
| `ZibaiTalent1` | 兹白-「月兆祝赐·浮明若流」 | Zibai / 0 | `def` |
| `ZibaiC2` | 兹白-「化于生而死于尸」 | Zibai / 2 | `lunar_phase_active` |
| `LinneaTalent1` | 莉奈娅-「栖地考察」 | Linnea / 0 | `def` |
| `LinneaTalent2` | 莉奈娅-「野外观察手记」 | Linnea / 0 | `mode` |
| `LinneaTalent3` | 莉奈娅-「万类博物图鉴」 | Linnea / 0 | `def` |
| `LinneaC1` | 莉奈娅-「历览编录」 | Linnea / 1 | `def, c6, stacks_available, hit_mode, nuke_stacks` |
| `LinneaC2` | 莉奈娅-「喜或悲的谕告」 | Linnea / 2 | `is_hydro_or_geo` |
| `LinneaC4` | 莉奈娅-「专家的直感觉」 | Linnea / 4 | `mode, recipient_on_field` |
| `LinneaC6` | 莉奈娅-「黄金猎犬之梦」 | Linnea / 6 | `full_moon` |
| `IllugaP2` | 叶洛亚-「铸灯者的盟约」 | Illuga / 0 | `is_c6, full_moon` |
| `IllugaQ` | 叶洛亚-「魇夜的莺歌」 | Illuga / 0 | `em, skill_level, team_hydro_geo_count, stacks_available, recipient_on_field` |
| `IllugaC4` | 叶洛亚-「逐日之狼」 | Illuga / 4 | — |

最低命座取自归属表。0 只表示未设命座门槛，突破、技能等级、命中和场上条件仍需核对。
